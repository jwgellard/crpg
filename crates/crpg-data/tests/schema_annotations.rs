//! T167a: the D1 authoring keywords on the generated schemas (ADR-0038 D1).
//!
//! The walk is closed: every candidate site of every generated file is
//! compared with the checked-in [`EXPECTED`] table, so a new int32, string or
//! id field fails here until somebody classifies it. The table spells the kind
//! words itself; it never reads the crate's inventory.

use crpg_data::generated_schemas;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

/// `(file, pointer) -> x- members`; plain candidates map to `{}`.
type Table = BTreeMap<(String, String), Map<String, Value>>;
type Schemas = BTreeMap<String, Value>;

/// Every kind word, in `ALL_KINDS` order (the `object_ref` payload's list).
const ALL_WORDS: [&str; 19] = [
    "campaign",
    "world",
    "area",
    "creature",
    "item",
    "dialogue",
    "quest",
    "faction",
    "placement",
    "graph",
    "node",
    "dialogue_node",
    "quest_state",
    "ruleset",
    "ability",
    "outcome_table",
    "encounter",
    "effect",
    "prop",
];

/// Shorthand per row: "" (plain), "fixed", "locale", "asset", "ref:a,b" or "ref:ALL".
#[rustfmt::skip]
const EXPECTED: &[(&str, &str, &str)] = &[
    ("ability.schema.json", "/$defs/AbilityCost/properties/pool", "ref:pool"),
    ("ability.schema.json", "/$defs/ConditionWire/oneOf/0/properties/value", ""),
    ("ability.schema.json", "/$defs/ConditionWire/oneOf/1/properties/value/properties/stat", ""),
    ("ability.schema.json", "/$defs/ConditionWire/oneOf/1/properties/value/properties/value", ""),
    ("ability.schema.json", "/$defs/DamageEntry/properties/dice", ""),
    ("ability.schema.json", "/$defs/DamageEntry/properties/route", ""),
    ("ability.schema.json", "/$defs/DefenseWire/oneOf/1/properties/value/properties/stat", ""),
    ("ability.schema.json", "/$defs/DefenseWire/oneOf/2/properties/value", ""),
    ("ability.schema.json", "/$defs/DefenseWire/oneOf/3/properties/value/properties/stat", ""),
    ("ability.schema.json", "/$defs/DefenseWire/oneOf/4/properties/value/properties/bonus_stats", ""),
    ("ability.schema.json", "/$defs/DefenseWire/oneOf/4/properties/value/properties/dice", ""),
    ("ability.schema.json", "/$defs/ItemCostWire/properties/charge", ""),
    ("ability.schema.json", "/$defs/ItemSelectWire/oneOf/0/properties/value", "ref:item"),
    ("ability.schema.json", "/$defs/ItemSelectWire/oneOf/1/properties/value", ""),
    ("ability.schema.json", "/$defs/ReactionTriggerWire/oneOf/0/properties/value/properties/reach", "fixed"),
    ("ability.schema.json", "/oneOf/0/properties/attribute", ""),
    ("ability.schema.json", "/oneOf/0/properties/bonus_stats", ""),
    ("ability.schema.json", "/oneOf/0/properties/dice", ""),
    ("ability.schema.json", "/oneOf/0/properties/effect", "ref:effect"),
    ("ability.schema.json", "/oneOf/0/properties/name", "locale"),
    ("ability.schema.json", "/oneOf/0/properties/outcome_table", "ref:outcome_table"),
    ("ability.schema.json", "/oneOf/0/properties/range", "fixed"),
    ("ability.schema.json", "/oneOf/0/properties/target_bonus_stats", ""),
    ("action-signature.schema.json", "/$defs/ActionParameter/properties/name", ""),
    ("action-signature.schema.json", "/properties/action_id", ""),
    ("actions.schema.json", "/$defs/ActionParameter/properties/name", ""),
    ("actions.schema.json", "/$defs/ActionSignature/properties/action_id", ""),
    ("actions.schema.json", "/$defs/OperationSignature/properties/action_id", ""),
    ("actions.schema.json", "/$defs/TriggerDeclaration/properties/trigger_id", ""),
    ("actions.schema.json", "/oneOf/0/properties/namespace", ""),
    ("area.schema.json", "/$defs/Bounds/properties/max", "fixed"),
    ("area.schema.json", "/$defs/Bounds/properties/min", "fixed"),
    ("area.schema.json", "/oneOf/0/properties/ambience", "asset"),
    ("area.schema.json", "/oneOf/0/properties/name", "locale"),
    ("area.schema.json", "/oneOf/0/properties/neighbours", "ref:area"),
    ("assets-lock.schema.json", "/$defs/DataValue/oneOf/3/properties/value", "fixed"),
    ("assets-lock.schema.json", "/$defs/DataValue/oneOf/4/properties/value", ""),
    ("assets-lock.schema.json", "/$defs/DataValue/oneOf/5/properties/value", "ref:ALL"),
    ("campaign.schema.json", "/$defs/EntryPoint/properties/area", "ref:area"),
    ("campaign.schema.json", "/$defs/EntryPoint/properties/spawn", "ref:placement"),
    ("campaign.schema.json", "/$defs/EntryPoint/properties/world", "ref:world"),
    ("campaign.schema.json", "/$defs/PlayerSlot/properties/controls", "ref:placement"),
    ("campaign.schema.json", "/$defs/PlayerSlot/properties/slot", ""),
    ("campaign.schema.json", "/oneOf/0/properties/name", "locale"),
    ("creature.schema.json", "/oneOf/0/properties/equipped", "ref:item"),
    ("creature.schema.json", "/oneOf/0/properties/faction", "ref:faction"),
    ("creature.schema.json", "/oneOf/0/properties/inventory", "ref:item"),
    ("creature.schema.json", "/oneOf/0/properties/model", "asset"),
    ("creature.schema.json", "/oneOf/0/properties/name", "locale"),
    ("creature.schema.json", "/oneOf/0/properties/stats", "fixed"),
    ("creature.schema.json", "/oneOf/0/properties/tags", ""),
    ("dialogue.schema.json", "/$defs/ActionCall/properties/action_id", ""),
    ("dialogue.schema.json", "/$defs/DataValue/oneOf/3/properties/value", "fixed"),
    ("dialogue.schema.json", "/$defs/DataValue/oneOf/4/properties/value", ""),
    ("dialogue.schema.json", "/$defs/DataValue/oneOf/5/properties/value", "ref:ALL"),
    ("dialogue.schema.json", "/$defs/DialogueBody/oneOf/0/properties/conditions", ""),
    ("dialogue.schema.json", "/$defs/DialogueBody/oneOf/0/properties/next", "ref:dialogue_node"),
    ("dialogue.schema.json", "/$defs/DialogueBody/oneOf/0/properties/speaker", "ref:creature,placement"),
    ("dialogue.schema.json", "/$defs/DialogueBody/oneOf/0/properties/text_key", "locale"),
    ("dialogue.schema.json", "/$defs/DialogueBody/oneOf/1/properties/conditions", ""),
    ("dialogue.schema.json", "/$defs/DialogueBody/oneOf/1/properties/next", "ref:dialogue_node"),
    ("dialogue.schema.json", "/$defs/DialogueBody/oneOf/1/properties/text_key", "locale"),
    ("dialogue.schema.json", "/$defs/DialogueBody/oneOf/2/properties/target", "ref:dialogue_node"),
    ("dialogue.schema.json", "/$defs/DialogueBody/oneOf/3/properties/target", "ref:dialogue"),
    ("dialogue.schema.json", "/oneOf/0/properties/entry", "ref:dialogue_node"),
    ("dialogue.schema.json", "/oneOf/0/properties/name", "locale"),
    ("effect.schema.json", "/$defs/ConditionWire/oneOf/0/properties/value", ""),
    ("effect.schema.json", "/$defs/ConditionWire/oneOf/1/properties/value/properties/stat", ""),
    ("effect.schema.json", "/$defs/ConditionWire/oneOf/1/properties/value/properties/value", ""),
    ("effect.schema.json", "/$defs/EffectModifierWire/properties/name", ""),
    ("effect.schema.json", "/$defs/EffectModifierWire/properties/value", ""),
    ("effect.schema.json", "/$defs/EffectTargetWire/oneOf/2/properties/value/properties/stat", ""),
    ("effect.schema.json", "/oneOf/0/properties/grants", ""),
    ("effect.schema.json", "/oneOf/0/properties/mod_type", ""),
    ("effect.schema.json", "/oneOf/0/properties/name", "locale"),
    ("encounter.schema.json", "/$defs/EncounterParticipant/properties/initiative", ""),
    ("encounter.schema.json", "/$defs/EncounterParticipant/properties/placement", "ref:placement"),
    ("encounter.schema.json", "/$defs/EngageTriggerWire/oneOf/0/properties/value/properties/distance", "fixed"),
    ("encounter.schema.json", "/oneOf/0/properties/name", "locale"),
    ("encounter.schema.json", "/oneOf/0/properties/ruleset", "ref:ruleset"),
    ("faction.schema.json", "/$defs/FactionRelation/properties/disposition", ""),
    ("faction.schema.json", "/$defs/FactionRelation/properties/faction", "ref:faction"),
    ("faction.schema.json", "/oneOf/0/properties/name", "locale"),
    ("graph.schema.json", "/$defs/ActionCall/properties/action_id", ""),
    ("graph.schema.json", "/$defs/DataValue/oneOf/3/properties/value", "fixed"),
    ("graph.schema.json", "/$defs/DataValue/oneOf/4/properties/value", ""),
    ("graph.schema.json", "/$defs/DataValue/oneOf/5/properties/value", "ref:ALL"),
    ("graph.schema.json", "/$defs/Edge/properties/from", "ref:node"),
    ("graph.schema.json", "/$defs/Edge/properties/to", "ref:node"),
    ("graph.schema.json", "/$defs/NodeBody/oneOf/0/properties/expr", ""),
    ("graph.schema.json", "/$defs/NodeBody/oneOf/2/properties/expr", ""),
    ("graph.schema.json", "/$defs/NodeBody/oneOf/3/properties/nodes", "ref:node"),
    ("graph.schema.json", "/$defs/NodeBody/oneOf/5/properties/script_id", ""),
    ("graph.schema.json", "/$defs/NodeBody/oneOf/6/properties/graph_id", "ref:graph"),
    ("graph.schema.json", "/$defs/Subject/oneOf/0/properties/target", "ref:placement"),
    ("graph.schema.json", "/$defs/Subject/oneOf/1/properties/target", "ref:creature,item,prop"),
    ("graph.schema.json", "/$defs/Subject/oneOf/2/properties/tag", ""),
    ("graph.schema.json", "/$defs/Trigger/oneOf/4/properties/quest", "ref:quest"),
    ("graph.schema.json", "/$defs/Trigger/oneOf/4/properties/state", "ref:quest_state"),
    ("graph.schema.json", "/$defs/VarDecl/properties/name", ""),
    ("graph.schema.json", "/oneOf/0/properties/name", "locale"),
    ("graph.schema.json", "/oneOf/0/properties/start", "ref:node"),
    ("item.schema.json", "/$defs/ConditionWire/oneOf/0/properties/value", ""),
    ("item.schema.json", "/$defs/ConditionWire/oneOf/1/properties/value/properties/stat", ""),
    ("item.schema.json", "/$defs/ConditionWire/oneOf/1/properties/value/properties/value", ""),
    ("item.schema.json", "/$defs/ItemEquipWire/properties/abilities", "ref:ability"),
    ("item.schema.json", "/$defs/ItemEquipWire/properties/effects", "ref:effect"),
    ("item.schema.json", "/$defs/ItemEquipWire/properties/fits", ""),
    ("item.schema.json", "/$defs/ItemEquipWire/properties/takes", ""),
    ("item.schema.json", "/oneOf/0/properties/model", "asset"),
    ("item.schema.json", "/oneOf/0/properties/name", "locale"),
    ("item.schema.json", "/oneOf/0/properties/stats", "fixed"),
    ("item.schema.json", "/oneOf/0/properties/tags", ""),
    ("locale.schema.json", "/oneOf/0/properties/campaign", "ref:campaign"),
    ("locale.schema.json", "/oneOf/0/properties/locale", ""),
    ("locale.schema.json", "/oneOf/0/properties/strings", ""),
    ("outcome-table.schema.json", "/oneOf/0/properties/name", "locale"),
    ("placement.schema.json", "/$defs/Transform/properties/position", "fixed"),
    ("placement.schema.json", "/$defs/Transform/properties/rotation", "fixed"),
    ("placement.schema.json", "/$defs/Transform/properties/scale", "fixed"),
    ("placement.schema.json", "/properties/name", "locale"),
    ("placement.schema.json", "/properties/prefab", "ref:creature,item,prop"),
    ("placement.schema.json", "/properties/tags", ""),
    ("placements.schema.json", "/$defs/Placement/properties/name", "locale"),
    ("placements.schema.json", "/$defs/Placement/properties/prefab", "ref:creature,item,prop"),
    ("placements.schema.json", "/$defs/Placement/properties/tags", ""),
    ("placements.schema.json", "/$defs/Transform/properties/position", "fixed"),
    ("placements.schema.json", "/$defs/Transform/properties/rotation", "fixed"),
    ("placements.schema.json", "/$defs/Transform/properties/scale", "fixed"),
    ("placements.schema.json", "/oneOf/0/properties/area", "ref:area"),
    ("prop.schema.json", "/oneOf/0/properties/model", "asset"),
    ("prop.schema.json", "/oneOf/0/properties/name", "locale"),
    ("prop.schema.json", "/oneOf/0/properties/tags", ""),
    ("quest.schema.json", "/$defs/ActionCall/properties/action_id", ""),
    ("quest.schema.json", "/$defs/DataValue/oneOf/3/properties/value", "fixed"),
    ("quest.schema.json", "/$defs/DataValue/oneOf/4/properties/value", ""),
    ("quest.schema.json", "/$defs/DataValue/oneOf/5/properties/value", "ref:ALL"),
    ("quest.schema.json", "/$defs/QuestState/properties/name", "locale"),
    ("quest.schema.json", "/$defs/QuestTransition/properties/target", "ref:quest_state"),
    ("quest.schema.json", "/oneOf/0/properties/entry", "ref:quest_state"),
    ("quest.schema.json", "/oneOf/0/properties/name", "locale"),
    ("ruleset.schema.json", "/$defs/AbilityCost/properties/pool", "ref:pool"),
    ("ruleset.schema.json", "/$defs/AnswerWire/oneOf/0/properties/value", ""),
    ("ruleset.schema.json", "/$defs/ChoiceWire/properties/name", "locale"),
    ("ruleset.schema.json", "/$defs/CreationStepWire/oneOf/0/properties/value", ""),
    ("ruleset.schema.json", "/$defs/DamageRouteWire/properties/route", ""),
    ("ruleset.schema.json", "/$defs/DamageTargetWire/oneOf/0/properties/value", "ref:pool"),
    ("ruleset.schema.json", "/$defs/DamageTargetWire/oneOf/1/properties/value", ""),
    ("ruleset.schema.json", "/$defs/PremadeWire/properties/creature", "ref:creature"),
    ("ruleset.schema.json", "/$defs/ConditionWire/oneOf/0/properties/value", ""),
    ("ruleset.schema.json", "/$defs/ConditionWire/oneOf/1/properties/value/properties/stat", ""),
    ("ruleset.schema.json", "/$defs/ConditionWire/oneOf/1/properties/value/properties/value", ""),
    ("ruleset.schema.json", "/$defs/ExprWire/oneOf/1/properties/value", ""),
    ("ruleset.schema.json", "/$defs/GrantWire/oneOf/1/properties/value", ""),
    ("ruleset.schema.json", "/$defs/GrantWire/oneOf/2/properties/value", "ref:ability"),
    ("ruleset.schema.json", "/$defs/GrantWire/oneOf/3/properties/value", "ref:effect"),
    ("ruleset.schema.json", "/$defs/GrantWire/oneOf/6/properties/value", ""),
    ("ruleset.schema.json", "/$defs/GrantWire/oneOf/7/properties/value", ""),
    ("ruleset.schema.json", "/$defs/InitiativeWire/properties/bonus_stats", ""),
    ("ruleset.schema.json", "/$defs/InitiativeWire/properties/dice", ""),
    ("ruleset.schema.json", "/$defs/ItemCostWire/properties/charge", ""),
    ("ruleset.schema.json", "/$defs/ItemSelectWire/oneOf/0/properties/value", "ref:item"),
    ("ruleset.schema.json", "/$defs/ItemSelectWire/oneOf/1/properties/value", ""),
    ("ruleset.schema.json", "/$defs/ItemTotalWire/properties/item_stat", ""),
    ("ruleset.schema.json", "/$defs/ItemTotalWire/properties/stat", ""),
    ("ruleset.schema.json", "/$defs/ItemsGrantWire/properties/equipped", "ref:item"),
    ("ruleset.schema.json", "/$defs/ItemsGrantWire/properties/inventory", "ref:item"),
    ("ruleset.schema.json", "/$defs/LengthWire/oneOf/0/properties/value", "fixed"),
    ("ruleset.schema.json", "/$defs/LengthWire/oneOf/1/properties/value", ""),
    ("ruleset.schema.json", "/$defs/OptionWire/properties/name", "locale"),
    ("ruleset.schema.json", "/$defs/OptionWire/properties/tags", ""),
    ("ruleset.schema.json", "/$defs/OptionSourceWire/oneOf/0/properties/value", ""),
    ("ruleset.schema.json", "/$defs/OptionSourceWire/oneOf/1/properties/value", ""),
    ("ruleset.schema.json", "/$defs/PoolGrantWire/properties/pool", "ref:pool"),
    ("ruleset.schema.json", "/$defs/PointStatWire/properties/stat", ""),
    ("ruleset.schema.json", "/$defs/ProgressionWire/properties/name", "locale"),
    ("ruleset.schema.json", "/$defs/ProgressionWire/properties/xp_stat", ""),
    ("ruleset.schema.json", "/$defs/LevelWire/properties/threshold", ""),
    ("ruleset.schema.json", "/$defs/RecoveryAmountWire/oneOf/0/properties/value", ""),
    ("ruleset.schema.json", "/$defs/RecoveryAmountWire/oneOf/1/properties/value", ""),
    ("ruleset.schema.json", "/$defs/RecoveryTargetWire/oneOf/0/properties/value", "ref:pool"),
    ("ruleset.schema.json", "/$defs/RecoveryTargetWire/oneOf/1/properties/value", ""),
    ("ruleset.schema.json", "/$defs/RestKindWire/properties/grants", "ref:effect"),
    ("ruleset.schema.json", "/$defs/RestKindWire/properties/name", "locale"),
    ("ruleset.schema.json", "/$defs/RestKindWire/properties/removes", "ref:effect"),
    ("ruleset.schema.json", "/$defs/SlotWire/properties/slot", ""),
    ("ruleset.schema.json", "/$defs/StatDecl/properties/name", ""),
    ("ruleset.schema.json", "/$defs/StatGrantWire/properties/stat", ""),
    ("ruleset.schema.json", "/$defs/StatGrantWire/properties/value", ""),
    ("ruleset.schema.json", "/$defs/StatKindWire/oneOf/3/properties/enum/properties/enum_id", ""),
    ("ruleset.schema.json", "/$defs/StatKindWire/oneOf/3/properties/enum/properties/variants", ""),
    ("ruleset.schema.json", "/$defs/StatValueWire/oneOf/0/properties/value", ""),
    ("ruleset.schema.json", "/$defs/StatValueWire/oneOf/1/properties/value", "fixed"),
    ("ruleset.schema.json", "/$defs/StatValueWire/oneOf/3/properties/value/properties/enum_id", ""),
    ("ruleset.schema.json", "/$defs/StatValueWire/oneOf/3/properties/value/properties/variant", ""),
    ("ruleset.schema.json", "/$defs/StatValueWire/oneOf/4/properties/value", ""),
    ("ruleset.schema.json", "/$defs/StatValueWire/oneOf/5/properties/value", ""),
    ("ruleset.schema.json", "/$defs/TurnMovementWire/properties/pool", "ref:pool"),
    ("ruleset.schema.json", "/oneOf/0/properties/abilities", "ref:ability"),
    ("ruleset.schema.json", "/oneOf/0/properties/attributes", ""),
    ("ruleset.schema.json", "/oneOf/0/properties/health_stat", ""),
    ("ruleset.schema.json", "/oneOf/0/properties/name", "locale"),
    ("triggers.schema.json", "/$defs/ActionCall/properties/action_id", ""),
    ("triggers.schema.json", "/$defs/DataValue/oneOf/3/properties/value", "fixed"),
    ("triggers.schema.json", "/$defs/DataValue/oneOf/4/properties/value", ""),
    ("triggers.schema.json", "/$defs/DataValue/oneOf/5/properties/value", "ref:ALL"),
    ("triggers.schema.json", "/$defs/Edge/properties/from", "ref:node"),
    ("triggers.schema.json", "/$defs/Edge/properties/to", "ref:node"),
    ("triggers.schema.json", "/$defs/EventGraph/properties/name", "locale"),
    ("triggers.schema.json", "/$defs/EventGraph/properties/start", "ref:node"),
    ("triggers.schema.json", "/$defs/NodeBody/oneOf/0/properties/expr", ""),
    ("triggers.schema.json", "/$defs/NodeBody/oneOf/2/properties/expr", ""),
    ("triggers.schema.json", "/$defs/NodeBody/oneOf/3/properties/nodes", "ref:node"),
    ("triggers.schema.json", "/$defs/NodeBody/oneOf/5/properties/script_id", ""),
    ("triggers.schema.json", "/$defs/NodeBody/oneOf/6/properties/graph_id", "ref:graph"),
    ("triggers.schema.json", "/$defs/Subject/oneOf/0/properties/target", "ref:placement"),
    ("triggers.schema.json", "/$defs/Subject/oneOf/1/properties/target", "ref:creature,item,prop"),
    ("triggers.schema.json", "/$defs/Subject/oneOf/2/properties/tag", ""),
    ("triggers.schema.json", "/$defs/Trigger/oneOf/4/properties/quest", "ref:quest"),
    ("triggers.schema.json", "/$defs/Trigger/oneOf/4/properties/state", "ref:quest_state"),
    ("triggers.schema.json", "/$defs/VarDecl/properties/name", ""),
    ("triggers.schema.json", "/oneOf/0/properties/area", "ref:area"),
    ("ui.schema.json", "/$defs/UiAbility/properties/ability", "ref:ability"),
    ("ui.schema.json", "/$defs/UiAbility/properties/category_tags", ""),
    ("ui.schema.json", "/$defs/UiAbility/properties/description", "locale"),
    ("ui.schema.json", "/$defs/UiAbility/properties/icon", "asset"),
    ("ui.schema.json", "/$defs/UiAbility/properties/label", "locale"),
    ("ui.schema.json", "/$defs/UiAbilitySelect/oneOf/1/properties/value", "ref:ability"),
    ("ui.schema.json", "/$defs/UiAbilitySelect/oneOf/2/properties/value", ""),
    ("ui.schema.json", "/$defs/UiEffect/properties/effect", "ref:effect"),
    ("ui.schema.json", "/$defs/UiEffect/properties/icon", "asset"),
    ("ui.schema.json", "/$defs/UiEffect/properties/label", "locale"),
    ("ui.schema.json", "/$defs/UiEnumLabel/properties/label", "locale"),
    ("ui.schema.json", "/$defs/UiEnumLabel/properties/variant", ""),
    ("ui.schema.json", "/$defs/UiItemSelect/oneOf/1/properties/value", ""),
    ("ui.schema.json", "/$defs/UiMeter/oneOf/0/properties/value", ""),
    ("ui.schema.json", "/$defs/UiMeter/oneOf/1/properties/value", "ref:pool"),
    ("ui.schema.json", "/$defs/UiOutcome/properties/label", "locale"),
    ("ui.schema.json", "/$defs/UiOutcome/properties/outcome", ""),
    ("ui.schema.json", "/$defs/UiPool/properties/icon", "asset"),
    ("ui.schema.json", "/$defs/UiPool/properties/label", "locale"),
    ("ui.schema.json", "/$defs/UiPool/properties/pool", "ref:pool"),
    ("ui.schema.json", "/$defs/UiPoolSelect/oneOf/1/properties/value", "ref:pool"),
    ("ui.schema.json", "/$defs/UiStat/properties/description", "locale"),
    ("ui.schema.json", "/$defs/UiStat/properties/group", "locale"),
    ("ui.schema.json", "/$defs/UiStat/properties/label", "locale"),
    ("ui.schema.json", "/$defs/UiStat/properties/short_label", "locale"),
    ("ui.schema.json", "/$defs/UiStat/properties/stat", ""),
    ("ui.schema.json", "/$defs/UiStatSelect/oneOf/1/properties/value", ""),
    ("ui.schema.json", "/$defs/UiStatSelect/oneOf/2/properties/value", ""),
    ("ui.schema.json", "/oneOf/0/properties/ruleset", "ref:ruleset"),
    ("variables.schema.json", "/$defs/DataValue/oneOf/3/properties/value", "fixed"),
    ("variables.schema.json", "/$defs/DataValue/oneOf/4/properties/value", ""),
    ("variables.schema.json", "/$defs/DataValue/oneOf/5/properties/value", "ref:ALL"),
    ("variables.schema.json", "/$defs/VarDecl/properties/name", ""),
    ("variables.schema.json", "/oneOf/0/properties/campaign", "ref:campaign"),
    ("world.schema.json", "/$defs/DataValue/oneOf/3/properties/value", "fixed"),
    ("world.schema.json", "/$defs/DataValue/oneOf/4/properties/value", ""),
    ("world.schema.json", "/$defs/DataValue/oneOf/5/properties/value", "ref:ALL"),
    ("world.schema.json", "/$defs/VarDecl/properties/name", ""),
    ("world.schema.json", "/oneOf/0/properties/areas", "ref:area"),
    ("world.schema.json", "/oneOf/0/properties/name", "locale"),
];

fn schemas() -> Schemas {
    generated_schemas()
        .expect("schemas generate")
        .into_iter()
        .map(|(name, bytes)| (name, serde_json::from_slice(&bytes).expect("schema parses")))
        .collect()
}

fn members(shorthand: &str) -> Map<String, Value> {
    let mut map = Map::new();
    match shorthand {
        "" => {}
        "fixed" => {
            map.insert("x-fixed-point".into(), json!(true));
        }
        "locale" => {
            map.insert("x-locale-key".into(), json!(true));
        }
        "asset" => {
            map.insert("x-asset".into(), json!(true));
        }
        other => {
            let list = other.strip_prefix("ref:").expect("known shorthand");
            let words: Vec<&str> = if list == "ALL" {
                ALL_WORDS.to_vec()
            } else {
                list.split(',').collect()
            };
            map.insert("x-ref-kinds".into(), json!(words));
        }
    }
    map
}

fn expected() -> Table {
    let mut table = Table::new();
    for (file, pointer, shorthand) in EXPECTED {
        let key = (file.to_string(), pointer.to_string());
        assert!(
            table.insert(key, members(shorthand)).is_none(),
            "duplicate EXPECTED row {file} {pointer}"
        );
    }
    table
}

fn escape(segment: &str) -> String {
    segment.replace('~', "~0").replace('/', "~1")
}

/// A1: every member of a `properties` object, as `(pointer, name, schema)`.
fn collect_sites<'a>(node: &'a Value, ptr: &str, out: &mut Vec<(String, String, &'a Value)>) {
    let Some(object) = node.as_object() else {
        return;
    };
    for (key, value) in object {
        match key.as_str() {
            "properties" => {
                if let Some(properties) = value.as_object() {
                    for (name, schema) in properties {
                        let pointer = format!("{ptr}/properties/{}", escape(name));
                        out.push((pointer.clone(), name.clone(), schema));
                        collect_sites(schema, &pointer, out);
                    }
                }
            }
            "$defs" => {
                if let Some(defs) = value.as_object() {
                    for (name, schema) in defs {
                        collect_sites(schema, &format!("{ptr}/$defs/{}", escape(name)), out);
                    }
                }
            }
            "items" | "additionalProperties" | "not" | "if" | "then" | "else" | "contains" => {
                collect_sites(value, &format!("{ptr}/{key}"), out);
            }
            "anyOf" | "oneOf" | "allOf" | "prefixItems" => {
                if let Some(branches) = value.as_array() {
                    for (index, schema) in branches.iter().enumerate() {
                        collect_sites(schema, &format!("{ptr}/{key}/{index}"), out);
                    }
                }
            }
            _ => {}
        }
    }
}

/// A1: the site itself, or one step into `items`, an object
/// `additionalProperties`, or the first `anyOf` branch that is not null.
fn leaves(site: &Value) -> Vec<&Value> {
    let mut out = vec![site];
    if let Some(items) = site.get("items").filter(|v| v.is_object()) {
        out.push(items);
    }
    if let Some(extra) = site.get("additionalProperties").filter(|v| v.is_object()) {
        out.push(extra);
    }
    if let Some(branches) = site.get("anyOf").and_then(Value::as_array) {
        if let Some(branch) = branches.iter().find(|b| **b != json!({"type": "null"})) {
            out.push(branch);
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Leaf {
    Int32,
    Text,
    Reference,
}

fn leaf_kind(leaf: &Value) -> Option<Leaf> {
    if leaf.get("format") == Some(&json!("int32")) {
        return Some(Leaf::Int32);
    }
    let text = match leaf.get("type") {
        Some(Value::String(t)) => t == "string",
        Some(Value::Array(types)) => {
            let set: BTreeSet<&str> = types.iter().filter_map(Value::as_str).collect();
            types.len() == 2 && set == BTreeSet::from(["string", "null"])
        }
        _ => false,
    };
    if text && leaf.get("const").is_none() && leaf.get("enum").is_none() {
        return Some(Leaf::Text);
    }
    if leaf.get("$ref") == Some(&json!("#/$defs/UlidText")) {
        return Some(Leaf::Reference);
    }
    None
}

fn site_kinds(site: &Value) -> BTreeSet<&'static str> {
    leaves(site)
        .into_iter()
        .filter_map(leaf_kind)
        .map(|kind| match kind {
            Leaf::Int32 => "int32",
            Leaf::Text => "text",
            Leaf::Reference => "reference",
        })
        .collect()
}

fn x_members(node: &Value) -> Map<String, Value> {
    node.as_object()
        .map(|o| {
            o.iter()
                .filter(|(k, _)| k.starts_with("x-"))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect()
        })
        .unwrap_or_default()
}

/// The candidate sites of every file with the `x-` members each carries.
fn candidates(schemas: &Schemas) -> Table {
    let mut table = Table::new();
    for (file, schema) in schemas {
        let mut sites = Vec::new();
        collect_sites(schema, "", &mut sites);
        for (pointer, name, site) in sites {
            if matches!(name.as_str(), "id" | "slug" | "_note" | "schema") {
                continue;
            }
            if site_kinds(site).is_empty() {
                continue;
            }
            table.insert((file.clone(), pointer), x_members(site));
        }
    }
    table
}

/// Every JSON object anywhere in `node` that has an `x-` member, by pointer.
fn x_nodes(node: &Value, ptr: &str, out: &mut BTreeSet<String>) {
    match node {
        Value::Object(object) => {
            if object.keys().any(|k| k.starts_with("x-")) {
                out.insert(ptr.to_string());
            }
            for (key, value) in object {
                x_nodes(value, &format!("{ptr}/{}", escape(key)), out);
            }
        }
        Value::Array(items) => {
            for (index, value) in items.iter().enumerate() {
                x_nodes(value, &format!("{ptr}/{index}"), out);
            }
        }
        _ => {}
    }
}

/// A2: the closed walk. Returns the first difference as text.
fn check_classified(schemas: &Schemas, expected: &Table) -> Result<(), String> {
    let actual = candidates(schemas);
    for (key, want) in expected {
        match actual.get(key) {
            None => return Err(format!("expected site is missing: {key:?}")),
            Some(got) if got != want => {
                return Err(format!("{key:?}: expected {want:?}, got {got:?}"));
            }
            Some(_) => {}
        }
    }
    for key in actual.keys() {
        if !expected.contains_key(key) {
            return Err(format!("unclassified candidate site: {key:?}"));
        }
    }
    // No node other than a candidate site carries an `x-` member.
    for (file, schema) in schemas {
        let mut nodes = BTreeSet::new();
        x_nodes(schema, "", &mut nodes);
        for pointer in nodes {
            let key = (file.clone(), pointer);
            if actual.get(&key).is_none_or(|m| m.is_empty()) {
                return Err(format!("x- member on a non-candidate node: {key:?}"));
            }
        }
    }
    Ok(())
}

#[test]
fn every_candidate_site_is_classified() {
    let schemas = schemas();
    let table = expected();
    assert_eq!(
        check_classified(&schemas, &table),
        Ok(()),
        "the closed walk and EXPECTED disagree"
    );
    assert!(
        table.values().any(|m| !m.is_empty()),
        "EXPECTED must not be all plain rows"
    );

    // Control 1: an EXPECTED clone missing one row fails.
    let mut missing = table.clone();
    let key = (
        "creature.schema.json".to_string(),
        "/oneOf/0/properties/stats".to_string(),
    );
    assert!(missing.remove(&key).is_some());
    assert!(check_classified(&schemas, &missing).is_err());

    // Control 2: a new string property on creature fails until classified.
    let mut extended = schemas.clone();
    extended
        .get_mut("creature.schema.json")
        .and_then(|s| s.pointer_mut("/oneOf/0/properties"))
        .and_then(Value::as_object_mut)
        .expect("creature properties")
        .insert("zz".into(), json!({"type": "string"}));
    assert!(check_classified(&extended, &table).is_err());

    // Control 3: a keyword missing from the generated side fails.
    let mut stripped = schemas.clone();
    stripped
        .get_mut("creature.schema.json")
        .and_then(|s| s.pointer_mut("/oneOf/0/properties/stats"))
        .and_then(Value::as_object_mut)
        .expect("stats")
        .remove("x-fixed-point");
    assert!(check_classified(&stripped, &table).is_err());

    // Control 4: a keyword on a non-candidate node fails.
    let mut stray = schemas.clone();
    stray
        .get_mut("creature.schema.json")
        .and_then(|s| s.pointer_mut("/oneOf/0"))
        .and_then(Value::as_object_mut)
        .expect("creature branch")
        .insert("x-asset".into(), json!(true));
    assert!(check_classified(&stray, &table).is_err());
}

fn site_members(schemas: &Schemas, file: &str, pointer: &str) -> Value {
    let node = schemas
        .get(file)
        .unwrap_or_else(|| panic!("no schema {file}"))
        .pointer(pointer)
        .unwrap_or_else(|| panic!("no node {file}{pointer}"));
    Value::Object(x_members(node))
}

/// The `properties.value` pointer of the adjacent-tagged branch of `def` whose
/// `type` is `tag`.
fn tagged_value_pointer(schemas: &Schemas, file: &str, def: &str, tag: &str) -> String {
    let branches = schemas[file]
        .pointer(&format!("/$defs/{def}/oneOf"))
        .and_then(Value::as_array)
        .unwrap_or_else(|| panic!("no oneOf in {file} {def}"));
    let index = branches
        .iter()
        .position(|b| b.pointer("/properties/type/const") == Some(&json!(tag)))
        .unwrap_or_else(|| panic!("no branch {tag} in {file} {def}"));
    format!("/$defs/{def}/oneOf/{index}/properties/value")
}

#[test]
fn pinned_sites() {
    let s = schemas();
    let pin = |file: &str, pointer: &str, want: Value| {
        assert_eq!(site_members(&s, file, pointer), want, "{file}{pointer}");
    };
    pin(
        "creature.schema.json",
        "/oneOf/0/properties/stats",
        json!({"x-fixed-point": true}),
    );
    pin(
        "creature.schema.json",
        "/oneOf/0/properties/name",
        json!({"x-locale-key": true}),
    );
    pin(
        "creature.schema.json",
        "/oneOf/0/properties/faction",
        json!({"x-ref-kinds": ["faction"]}),
    );
    pin(
        "creature.schema.json",
        "/oneOf/0/properties/inventory",
        json!({"x-ref-kinds": ["item"]}),
    );
    pin(
        "placement.schema.json",
        "/properties/prefab",
        json!({"x-ref-kinds": ["creature", "item", "prop"]}),
    );
    pin(
        "area.schema.json",
        "/oneOf/0/properties/ambience",
        json!({"x-asset": true}),
    );
    pin(
        "faction.schema.json",
        "/$defs/FactionRelation/properties/disposition",
        json!({}),
    );
    let int = tagged_value_pointer(&s, "ruleset.schema.json", "StatValueWire", "int");
    let fixed = tagged_value_pointer(&s, "ruleset.schema.json", "StatValueWire", "fixed");
    pin("ruleset.schema.json", &int, json!({}));
    pin(
        "ruleset.schema.json",
        &fixed,
        json!({"x-fixed-point": true}),
    );
    let object_ref = tagged_value_pointer(&s, "variables.schema.json", "DataValue", "object_ref");
    pin(
        "variables.schema.json",
        &object_ref,
        json!({"x-ref-kinds": ALL_WORDS}),
    );
    assert_eq!(ALL_WORDS.len(), 19);
    pin(
        "ability.schema.json",
        "/$defs/AbilityCost/properties/pool",
        json!({"x-ref-kinds": ["pool"]}),
    );
}

/// A3 for one site: the shape of every keyword it carries.
fn check_shapes(schemas: &Schemas) -> Result<(), String> {
    const KEYWORDS: [&str; 4] = ["x-fixed-point", "x-locale-key", "x-asset", "x-ref-kinds"];
    for (file, schema) in schemas {
        let mut sites = Vec::new();
        collect_sites(schema, "", &mut sites);
        for (pointer, _name, site) in sites {
            let kinds = site_kinds(site);
            for (keyword, value) in x_members(site) {
                let at = format!("{file}{pointer} {keyword}");
                if !KEYWORDS.contains(&keyword.as_str()) {
                    return Err(format!("{at}: unknown keyword"));
                }
                let (needs, ok) = match keyword.as_str() {
                    "x-fixed-point" => ("int32", kinds.contains("int32")),
                    "x-locale-key" | "x-asset" => ("text", kinds.contains("text")),
                    _ => ("reference", kinds.contains("reference")),
                };
                if !ok {
                    return Err(format!(
                        "{at}: only allowed on a {needs} leaf, found {kinds:?}"
                    ));
                }
                if keyword != "x-ref-kinds" {
                    if value != json!(true) {
                        return Err(format!("{at}: value must be true"));
                    }
                    continue;
                }
                let words: Vec<&str> = value
                    .as_array()
                    .ok_or_else(|| format!("{at}: not an array"))?
                    .iter()
                    .map(|w| w.as_str().ok_or_else(|| format!("{at}: non-string word")))
                    .collect::<Result<_, _>>()?;
                let distinct: BTreeSet<&str> = words.iter().copied().collect();
                if words.is_empty() || distinct.len() != words.len() {
                    return Err(format!("{at}: words must be non-empty and distinct"));
                }
                if words == ["pool"] {
                    continue;
                }
                if let Some(bad) = words.iter().find(|w| !ALL_WORDS.contains(w)) {
                    return Err(format!("{at}: {bad:?} is not a kind word"));
                }
            }
        }
    }
    Ok(())
}

#[test]
fn keyword_shapes() {
    let s = schemas();
    assert_eq!(check_shapes(&s), Ok(()));

    // Control: a fixed-point keyword moved onto a string site fails.
    let mut moved = s.clone();
    let name = moved
        .get_mut("creature.schema.json")
        .and_then(|v| v.pointer_mut("/oneOf/0/properties/name"))
        .and_then(Value::as_object_mut)
        .expect("name");
    name.remove("x-locale-key");
    name.insert("x-fixed-point".into(), json!(true));
    assert!(check_shapes(&moved).is_err());

    // Controls: a reference list with a repeat, an empty list, a word that is
    // no kind, `pool` mixed with a kind, and a non-true flag all fail.
    for bad in [
        json!(["item", "item"]),
        json!([]),
        json!(["thing"]),
        json!(["pool", "item"]),
        json!("item"),
    ] {
        let mut broken = s.clone();
        broken
            .get_mut("creature.schema.json")
            .and_then(|v| v.pointer_mut("/oneOf/0/properties/inventory"))
            .and_then(Value::as_object_mut)
            .expect("inventory")
            .insert("x-ref-kinds".into(), bad);
        assert!(check_shapes(&broken).is_err());
    }
    let mut flag = s.clone();
    flag.get_mut("creature.schema.json")
        .and_then(|v| v.pointer_mut("/oneOf/0/properties/stats"))
        .and_then(Value::as_object_mut)
        .expect("stats")
        .insert("x-fixed-point".into(), json!(false));
    assert!(check_shapes(&flag).is_err());
}

#[test]
fn unannotated_files_have_no_keywords() {
    let s = schemas();
    let nodes_in = |file: &str| {
        let mut nodes = BTreeSet::new();
        x_nodes(&s[file], "", &mut nodes);
        nodes
    };
    for file in [
        "action-signature.schema.json",
        "actions.schema.json",
        "campaign-lock.schema.json",
    ] {
        assert_eq!(
            nodes_in(file),
            BTreeSet::new(),
            "{file} must hold no x- member"
        );
    }
    // Control: the same walk finds keywords where they belong.
    assert!(!nodes_in("creature.schema.json").is_empty());
    assert_eq!(s.len(), 25);
}

#[test]
fn owner_sites_are_annotated() {
    let s = schemas();
    for file in ["placements.schema.json", "triggers.schema.json"] {
        assert_eq!(
            site_members(&s, file, "/oneOf/0/properties/area"),
            json!({"x-ref-kinds": ["area"]}),
            "{file}"
        );
    }
    for file in ["locale.schema.json", "variables.schema.json"] {
        assert_eq!(
            site_members(&s, file, "/oneOf/0/properties/campaign"),
            json!({"x-ref-kinds": ["campaign"]}),
            "{file}"
        );
    }
}
