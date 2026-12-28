//! Typed entity and explicit aggregate documents with versioned envelopes.

use crate::{
    ActionCall, Bounds, DataError, EventGraph, OverrideValue, PackageId, PackageRequirement,
    Transform, VarDecl,
};
use crpg_core::{Fx16_16, Ulid};
use schemars::JsonSchema;
use semver::{Version, VersionReq};
use serde::{de, Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Campaign manifest and explicit entry placement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Campaign {
    /// Stable authored-object identity.
    #[schemars(with = "crate::schema::UlidText")]
    pub id: Ulid,
    /// Renameable human-facing slug.
    pub slug: String,
    /// Locale key for the display name.
    #[schemars(extend("x-locale-key" = true))]
    pub name: String,
    /// Preserved author annotation.
    #[serde(rename = "_note", default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Immutable publication coordinate.
    pub package: PackageId,
    /// Published semantic version.
    #[schemars(with = "crate::schema::VersionText")]
    pub version: Version,
    /// Compatible engine version range.
    #[schemars(with = "crate::schema::RequirementText")]
    pub engine: VersionReq,
    /// Flat dependency requirements, retaining authored order.
    pub requires: Vec<PackageRequirement>,
    /// Starting world, area and placement.
    pub entry: EntryPoint,
    /// Player slots and the creature placements each controls (ADR-0039
    /// A3.5); absent means the implicit seat plan.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub players: Option<Vec<PlayerSlot>>,
}

/// One slot of the authored seat plan (ADR-0039 A3.5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlayerSlot {
    /// Slot name: 1–32 bytes of `[a-z0-9]+(-[a-z0-9]+)*`, unique in the list.
    pub slot: String,
    /// Creature placements this slot controls, in authored order; 0..=1024,
    /// and no placement in two slots.
    #[schemars(with = "Vec<crate::schema::UlidText>")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_PLACEMENT)))]
    pub controls: Vec<Ulid>,
}

/// Most slots in `Campaign.players`.
pub const MAX_PLAYER_SLOTS: usize = 64;
/// Most placements one slot controls.
pub const MAX_SLOT_PLACEMENTS: usize = 1024;
/// Most bytes of a slot name.
pub const MAX_SLOT_ID_BYTES: usize = 32;

/// Authored-object references defining the campaign entry point.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EntryPoint {
    /// Starting world identity.
    #[schemars(with = "crate::schema::UlidText")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_WORLD)))]
    pub world: Ulid,
    /// Starting area identity.
    #[schemars(with = "crate::schema::UlidText")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_AREA)))]
    pub area: Ulid,
    /// Placement identity whose transform supplies the spawn point.
    #[schemars(with = "crate::schema::UlidText")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_PLACEMENT)))]
    pub spawn: Ulid,
}

/// Authored world and its area references.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct World {
    /// Stable authored-object identity.
    #[schemars(with = "crate::schema::UlidText")]
    pub id: Ulid,
    /// Renameable human-facing slug.
    pub slug: String,
    /// Locale key for the display name.
    #[schemars(extend("x-locale-key" = true))]
    pub name: String,
    /// Preserved author annotation.
    #[serde(rename = "_note", default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Area identities in authored order.
    #[schemars(with = "Vec<crate::schema::UlidText>")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_AREA)))]
    pub areas: Vec<Ulid>,
    /// World variable declarations.
    pub variables: Vec<VarDecl>,
}

/// Authored area metadata, separate from placements and triggers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Area {
    /// Stable authored-object identity.
    #[schemars(with = "crate::schema::UlidText")]
    pub id: Ulid,
    /// Renameable human-facing slug.
    pub slug: String,
    /// Locale key for the display name.
    #[schemars(extend("x-locale-key" = true))]
    pub name: String,
    /// Preserved author annotation.
    #[serde(rename = "_note", default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Authored fixed-point bounds.
    pub bounds: Bounds,
    /// Adjacent area identities in authored order.
    #[schemars(with = "Vec<crate::schema::UlidText>")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_AREA)))]
    pub neighbours: Vec<Ulid>,
    /// Optional asset key; explicit null is required when absent.
    #[serde(deserialize_with = "crate::types::required_nullable")]
    #[schemars(required, schema_with = "crate::schema::nullable_text")]
    #[schemars(extend("x-asset" = true))]
    pub ambience: Option<String>,
}

/// Authored creature prefab with symbolic stats and tags.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Creature {
    /// Stable authored-object identity.
    #[schemars(with = "crate::schema::UlidText")]
    pub id: Ulid,
    /// Renameable human-facing slug.
    pub slug: String,
    /// Locale key for the display name.
    #[schemars(extend("x-locale-key" = true))]
    pub name: String,
    /// Preserved author annotation.
    #[serde(rename = "_note", default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Symbolic stat keys mapped to raw fixed-point values.
    #[schemars(with = "BTreeMap<String, i32>")]
    #[schemars(extend("x-fixed-point" = true))]
    pub stats: BTreeMap<String, Fx16_16>,
    /// Symbolic tags in authored order.
    pub tags: Vec<String>,
    /// Faction reference; explicit null is required when absent.
    #[serde(deserialize_with = "crate::types::required_nullable")]
    #[schemars(required, schema_with = "crate::schema::nullable_ulid")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_FACTION)))]
    pub faction: Option<Ulid>,
    /// Item identities in authored order.
    #[schemars(with = "Vec<crate::schema::UlidText>")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_ITEM)))]
    pub inventory: Vec<Ulid>,
    /// `assets.lock` key of the model; absent means none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-asset" = true))]
    pub model: Option<String>,
    /// Items that start equipped, a multiset inside `inventory`; absent means none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<Vec<crate::schema::UlidText>>")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_ITEM)))]
    pub equipped: Option<Vec<Ulid>>,
}

/// Authored item prefab.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Item {
    /// Stable authored-object identity.
    #[schemars(with = "crate::schema::UlidText")]
    pub id: Ulid,
    /// Renameable human-facing slug.
    pub slug: String,
    /// Locale key for the display name.
    #[schemars(extend("x-locale-key" = true))]
    pub name: String,
    /// Preserved author annotation.
    #[serde(rename = "_note", default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Symbolic stat keys mapped to raw fixed-point values.
    #[schemars(with = "BTreeMap<String, i32>")]
    #[schemars(extend("x-fixed-point" = true))]
    pub stats: BTreeMap<String, Fx16_16>,
    /// Symbolic tags in authored order.
    pub tags: Vec<String>,
    /// `assets.lock` key of the model; absent means none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-asset" = true))]
    pub model: Option<String>,
    /// How the item is equipped; absent means it cannot be.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equip: Option<crate::ItemEquipWire>,
}

/// Authored placeable scenery prefab with tags and an optional model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Prop {
    /// Stable authored-object identity.
    #[schemars(with = "crate::schema::UlidText")]
    pub id: Ulid,
    /// Renameable human-facing slug.
    pub slug: String,
    /// Locale key for the display name.
    #[schemars(extend("x-locale-key" = true))]
    pub name: String,
    /// Preserved author annotation.
    #[serde(rename = "_note", default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Symbolic tags in authored order.
    pub tags: Vec<String>,
    /// `assets.lock` key of the model; absent means none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-asset" = true))]
    pub model: Option<String>,
}

/// Authored dialogue and identified nodes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Dialogue {
    /// Stable authored-object identity.
    #[schemars(with = "crate::schema::UlidText")]
    pub id: Ulid,
    /// Renameable human-facing slug.
    pub slug: String,
    /// Locale key for the display name.
    #[schemars(extend("x-locale-key" = true))]
    pub name: String,
    /// Preserved author annotation.
    #[serde(rename = "_note", default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Initial dialogue node identity.
    #[schemars(with = "crate::schema::UlidText")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_DIALOGUE_NODE)))]
    pub entry: Ulid,
    /// Identified nodes in authored order.
    pub nodes: Vec<DialogueNode>,
}

/// Identified dialogue entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DialogueNode {
    /// Stable node identity.
    #[schemars(with = "crate::schema::UlidText")]
    pub id: Ulid,
    /// Dialogue operation.
    pub body: DialogueBody,
}

/// Dialogue operation, without presentation or execution semantics.
///
/// Deserialization rejects unknown fields for every variant, including the unit
/// `End` shape, because serde's derived `deny_unknown_fields` ignores trailing
/// fields on internally tagged unit variants.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum DialogueBody {
    /// NPC speech.
    NpcLine {
        /// Speaker object identity.
        #[schemars(with = "crate::schema::UlidText")]
        #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_CREATURE_PLACEMENT)))]
        speaker: Ulid,
        /// Locale key for speech text.
        #[schemars(extend("x-locale-key" = true))]
        text_key: String,
        /// Opaque conditions in authored order.
        conditions: Vec<String>,
        /// Entry actions in authored order.
        on_enter: Vec<ActionCall>,
        /// Optional continuation; explicit null is required when absent.
        #[serde(deserialize_with = "crate::types::required_nullable")]
        #[schemars(required, schema_with = "crate::schema::nullable_ulid")]
        #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_DIALOGUE_NODE)))]
        next: Option<Ulid>,
    },
    /// Player-selectable response.
    PlayerChoice {
        /// Locale key for choice text.
        #[schemars(extend("x-locale-key" = true))]
        text_key: String,
        /// Opaque conditions in authored order.
        conditions: Vec<String>,
        /// Selection actions in authored order.
        on_select: Vec<ActionCall>,
        /// Continuation identity.
        #[schemars(with = "crate::schema::UlidText")]
        #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_DIALOGUE_NODE)))]
        next: Ulid,
    },
    /// Jump to a dialogue node.
    Jump {
        /// Target identity.
        #[schemars(with = "crate::schema::UlidText")]
        #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_DIALOGUE_NODE)))]
        target: Ulid,
    },
    /// Link to another dialogue object.
    Link {
        /// Target identity.
        #[schemars(with = "crate::schema::UlidText")]
        #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_DIALOGUE)))]
        target: Ulid,
    },
    /// End the dialogue.
    End,
}

/// Authored quest state machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Quest {
    /// Stable authored-object identity.
    #[schemars(with = "crate::schema::UlidText")]
    pub id: Ulid,
    /// Renameable human-facing slug.
    pub slug: String,
    /// Locale key for the display name.
    #[schemars(extend("x-locale-key" = true))]
    pub name: String,
    /// Preserved author annotation.
    #[serde(rename = "_note", default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Initial state identity.
    #[schemars(with = "crate::schema::UlidText")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_QUEST_STATE)))]
    pub entry: Ulid,
    /// Identified states in authored order.
    pub states: Vec<QuestState>,
}

/// Identified quest state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct QuestState {
    /// Stable state identity.
    #[schemars(with = "crate::schema::UlidText")]
    pub id: Ulid,
    /// Locale key for the display name.
    #[schemars(extend("x-locale-key" = true))]
    pub name: String,
    /// Whether this is a terminal state.
    pub terminal: bool,
    /// Entry actions in authored order.
    pub on_enter: Vec<ActionCall>,
    /// Transitions in authored order.
    pub transitions: Vec<QuestTransition>,
}

/// Authored allowed move between quest states.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct QuestTransition {
    /// Destination state identity.
    #[schemars(with = "crate::schema::UlidText")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_QUEST_STATE)))]
    pub target: Ulid,
    /// Preserved author annotation.
    #[serde(rename = "_note", default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl Quest {
    /// Whether R4's allowed moves include `from` → `to`; `None` is "not started".
    ///
    /// A move is allowed only when `to` is the id of one of this quest's
    /// states and either `from` is `None` and `to` is the entry state, or
    /// `from` is the id of one of the states and that state has a transition
    /// targeting `to`. There are no implicit self-moves.
    pub fn allows_move(&self, from: Option<Ulid>, to: Ulid) -> bool {
        if !self.states.iter().any(|state| state.id == to) {
            return false;
        }
        match from {
            None => to == self.entry,
            Some(from) => self
                .states
                .iter()
                .any(|state| state.id == from && state.transitions.iter().any(|t| t.target == to)),
        }
    }
}

/// Authored faction relations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Faction {
    /// Stable authored-object identity.
    #[schemars(with = "crate::schema::UlidText")]
    pub id: Ulid,
    /// Renameable human-facing slug.
    pub slug: String,
    /// Locale key for the display name.
    #[schemars(extend("x-locale-key" = true))]
    pub name: String,
    /// Preserved author annotation.
    #[serde(rename = "_note", default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Relations in authored order.
    pub relations: Vec<FactionRelation>,
}

/// Authored relation to another faction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FactionRelation {
    /// Target faction identity.
    #[schemars(with = "crate::schema::UlidText")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_FACTION)))]
    pub faction: Ulid,
    /// Rules-interpreted integer disposition.
    pub disposition: i32,
}

/// Identified placed prefab instance, stored only inside an aggregate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Placement {
    /// Stable authored-object identity.
    #[schemars(with = "crate::schema::UlidText")]
    pub id: Ulid,
    /// Renameable human-facing slug.
    pub slug: String,
    /// Locale key for the display name.
    #[schemars(extend("x-locale-key" = true))]
    pub name: String,
    /// Preserved author annotation.
    #[serde(rename = "_note", default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Prefab object identity.
    #[schemars(with = "crate::schema::UlidText")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_PREFAB)))]
    pub prefab: Ulid,
    /// Authored fixed-point transform.
    pub transform: Transform,
    /// Overrides keyed by object-relative JSON Pointer into the prefab's shape.
    pub overrides: BTreeMap<String, OverrideValue>,
    /// Author-defined tags in authored order; absent means none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
}

impl Placement {
    /// R6 tags: this placement's own plus its prefab's, ascending, without duplicates.
    pub fn effective_tags(&self, prefab_tags: &[String]) -> Vec<String> {
        let mut tags: Vec<String> = self.tags.iter().chain(prefab_tags).cloned().collect();
        tags.sort();
        tags.dedup();
        tags
    }
}

/// Explicit area-owned placement aggregate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlacementsDocument {
    /// Owning area identity.
    #[schemars(with = "crate::schema::UlidText")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_AREA)))]
    pub area: Ulid,
    /// Instances in authored order.
    pub placements: Vec<Placement>,
    /// Preserved author annotation.
    #[serde(rename = "_note", default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Explicit area-owned trigger graph aggregate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TriggersDocument {
    /// Owning area identity.
    #[schemars(with = "crate::schema::UlidText")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_AREA)))]
    pub area: Ulid,
    /// Graphs in authored order.
    pub graphs: Vec<EventGraph>,
    /// Preserved author annotation.
    #[serde(rename = "_note", default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Explicit campaign-owned localized string table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LocaleDocument {
    /// Owning campaign identity.
    #[schemars(with = "crate::schema::UlidText")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_CAMPAIGN)))]
    pub campaign: Ulid,
    /// Locale matching the file stem.
    pub locale: String,
    /// Locale keys mapped to display text.
    pub strings: BTreeMap<String, String>,
    /// Preserved author annotation.
    #[serde(rename = "_note", default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Explicit campaign-owned variable declaration aggregate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VariablesDocument {
    /// Owning campaign identity.
    #[schemars(with = "crate::schema::UlidText")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_CAMPAIGN)))]
    pub campaign: Ulid,
    /// Declarations in authored order.
    pub variables: Vec<VarDecl>,
    /// Preserved author annotation.
    #[serde(rename = "_note", default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Complete persistence envelope; fields share the schema-tag object.
///
/// Ruleset and ability families are current at version 2 behind their
/// registered `1 -> 2` edges; the item family is current at `crpg.item/2`;
/// every other family remains at version 1, with `crpg.effect/1` entering
/// with no edges.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "schema", deny_unknown_fields)]
pub enum Document {
    /// Campaign manifest.
    #[serde(rename = "crpg.campaign/1")]
    Campaign(Campaign),
    /// World entity.
    #[serde(rename = "crpg.world/1")]
    World(World),
    /// Area entity.
    #[serde(rename = "crpg.area/1")]
    Area(Area),
    /// Creature prefab.
    #[serde(rename = "crpg.creature/1")]
    Creature(Creature),
    /// Item prefab.
    #[serde(rename = "crpg.item/2")]
    Item(Item),
    /// Prop prefab.
    #[serde(rename = "crpg.prop/1")]
    Prop(Prop),
    /// Dialogue entity.
    #[serde(rename = "crpg.dialogue/1")]
    Dialogue(Dialogue),
    /// Quest entity.
    #[serde(rename = "crpg.quest/2")]
    Quest(Quest),
    /// Faction entity.
    #[serde(rename = "crpg.faction/1")]
    Faction(Faction),
    /// Independently stored event graph.
    #[serde(rename = "crpg.graph/1")]
    Graph(EventGraph),
    /// Authored ruleset: stat declarations, health, pools, abilities.
    #[serde(rename = "crpg.ruleset/2")]
    Ruleset(Box<crate::Ruleset>),
    /// Authored attack ability.
    #[serde(rename = "crpg.ability/2")]
    Ability(crate::Ability),
    /// Authored margin-band outcome table.
    #[serde(rename = "crpg.outcome-table/1")]
    OutcomeTable(crate::OutcomeTable),
    /// Authored encounter: ruleset plus participants.
    #[serde(rename = "crpg.encounter/1")]
    Encounter(crate::Encounter),
    /// Authored lifetime-bearing effect.
    #[serde(rename = "crpg.effect/1")]
    Effect(crate::Effect),
    /// Area placement aggregate.
    #[serde(rename = "crpg.placements/2")]
    Placements(PlacementsDocument),
    /// Area trigger aggregate.
    #[serde(rename = "crpg.triggers/1")]
    Triggers(TriggersDocument),
    /// Campaign locale table.
    #[serde(rename = "crpg.locale/1")]
    Locale(LocaleDocument),
    /// Campaign variable declarations.
    #[serde(rename = "crpg.variables/1")]
    Variables(VariablesDocument),
    /// Package resolution and assets-lock digest authority.
    #[serde(rename = "crpg.campaign-lock/1")]
    CampaignLock(crate::CampaignLock),
    /// Source-asset hash and import-settings authority.
    #[serde(rename = "crpg.assets-lock/1")]
    AssetsLock(crate::AssetsLock),
    /// Ruleset-described player UI (presentation only).
    #[serde(rename = "crpg.ui/1")]
    Ui(crate::UiDocument),
    /// One package's declared actions, checks, operations and triggers.
    #[serde(rename = "crpg.actions/1")]
    Actions(crate::ActionsDocument),
}

/// Decodes one current-tagged value with strict typed rules and lock checks.
///
/// Shared by the byte reader and the migration driver so historical values
/// are validated through one helper rather than recursing through
/// [`read_document`]. Missing or unknown fields fail as malformed; lock-local
/// failures retain their existing lock errors.
pub(crate) fn decode_current(value: Value) -> Result<Document, DataError> {
    let document: Document = serde_json::from_value(value).map_err(crate::error::malformed)?;
    validate_local(&document)?;
    Ok(document)
}

/// Reads syntax, envelope, current or migrated schema, typed fields, then local invariants.
///
/// Phase 1 parses duplicate-rejecting integer-only JSON, phase 2 requires an
/// object with a string schema, phase 3 selects a supported current tag or a
/// complete registered historical chain and applies it in memory, phase 4
/// decodes the resulting current document with unchanged strict typed rules,
/// and phase 5 enforces lock-local invariants. Syntax still wins over an
/// unsupported schema, which still wins over typed-field errors.
pub fn read_document(bytes: &[u8]) -> Result<Document, DataError> {
    let mut value = crate::canonical::parse(bytes)?;
    crate::migrations::migrate_to_current(&mut value)?;
    decode_current(value)
}

/// Checks local invariants and writes a complete canonical schema envelope.
pub fn write_document(document: &Document) -> Result<Vec<u8>, DataError> {
    validate_local(document)?;
    crate::canonical_json(document)
}

pub(crate) fn validate_local(document: &Document) -> Result<(), DataError> {
    match document {
        Document::CampaignLock(lock) => crate::package::validate_campaign_lock(lock),
        Document::AssetsLock(lock) => crate::package::validate_assets_lock(lock),
        Document::Ruleset(_)
        | Document::Ability(_)
        | Document::OutcomeTable(_)
        | Document::Encounter(_)
        | Document::Effect(_) => crate::combat::validate_combat_local(document),
        Document::Ui(ui) => crate::ui::validate_ui_local(ui),
        Document::Actions(actions) => crate::actions::validate_actions_local(actions),
        Document::Campaign(campaign) => validate_campaign_local(campaign),
        Document::Item(item) => crate::equipment::validate_item_local(item),
        Document::Creature(creature) => crate::equipment::validate_creature_local(creature),
        _ => Ok(()),
    }
}

/// Whether `slot` is 1..=`MAX_SLOT_ID_BYTES` bytes of `[a-z0-9]+(-[a-z0-9]+)*`.
fn slot_name_ok(slot: &str) -> bool {
    !slot.is_empty()
        && slot.len() <= MAX_SLOT_ID_BYTES
        && slot.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}

/// Single-document seat-plan rules (T186 B-3): first failure wins, per slot in order.
fn validate_campaign_local(campaign: &Campaign) -> Result<(), DataError> {
    let Some(players) = &campaign.players else {
        return Ok(());
    };
    let bad = |message: String| -> Result<(), DataError> { Err(crate::error::malformed(message)) };
    if players.is_empty() {
        return bad("campaign players must list at least one slot".into());
    }
    if players.len() > MAX_PLAYER_SLOTS {
        return bad(format!(
            "campaign players lists more than {MAX_PLAYER_SLOTS} slots"
        ));
    }
    let mut names: BTreeSet<&str> = BTreeSet::new();
    let mut owners: BTreeMap<Ulid, &str> = BTreeMap::new();
    for player in players {
        let slot = player.slot.as_str();
        if !slot_name_ok(slot) {
            return bad(format!(
                "player slot {slot:?} must be 1-32 bytes of a-z and 0-9 joined by single hyphens"
            ));
        }
        if !names.insert(slot) {
            return bad(format!("player slot {slot:?} appears twice"));
        }
        if player.controls.len() > MAX_SLOT_PLACEMENTS {
            return bad(format!(
                "player slot {slot:?} controls more than {MAX_SLOT_PLACEMENTS} placements"
            ));
        }
        for placement in &player.controls {
            if let Some(first) = owners.insert(*placement, slot) {
                return bad(format!(
                    "placement {placement} is controlled by player slots {first:?} and {slot:?}"
                ));
            }
        }
    }
    Ok(())
}

fn exact_body_keys<'de, D: serde::Deserializer<'de>>(
    map: &BTreeMap<String, Value>,
    allowed: &'static [&'static str],
) -> Result<(), D::Error> {
    let expected: BTreeSet<&str> = allowed.iter().copied().collect();
    let actual: BTreeSet<&str> = map.keys().map(String::as_str).collect();
    if actual == expected {
        return Ok(());
    }
    for key in &actual {
        if !expected.contains(key) {
            return Err(de::Error::unknown_field(key, allowed));
        }
    }
    for key in &expected {
        if !actual.contains(key) {
            return Err(de::Error::missing_field(key));
        }
    }
    Ok(())
}

fn body_field<'de, D: serde::Deserializer<'de>, T: serde::de::DeserializeOwned>(
    map: &BTreeMap<String, Value>,
    name: &'static str,
) -> Result<T, D::Error> {
    map.get(name)
        .cloned()
        .ok_or_else(|| de::Error::missing_field(name))
        .and_then(|value| serde_json::from_value(value).map_err(de::Error::custom))
}

impl<'de> Deserialize<'de> for DialogueBody {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let map = BTreeMap::<String, Value>::deserialize(deserializer)?;
        let kind = map
            .get("kind")
            .and_then(Value::as_str)
            .ok_or_else(|| de::Error::missing_field("kind"))?;
        match kind {
            "npc_line" => {
                exact_body_keys::<D>(
                    &map,
                    &[
                        "kind",
                        "speaker",
                        "text_key",
                        "conditions",
                        "on_enter",
                        "next",
                    ],
                )?;
                let conditions = body_field::<D, Vec<String>>(&map, "conditions")?;
                let next = body_field::<D, Option<Ulid>>(&map, "next")?;
                let on_enter = body_field::<D, Vec<ActionCall>>(&map, "on_enter")?;
                let speaker = body_field::<D, Ulid>(&map, "speaker")?;
                let text_key = body_field::<D, String>(&map, "text_key")?;
                Ok(Self::NpcLine {
                    speaker,
                    text_key,
                    conditions,
                    on_enter,
                    next,
                })
            }
            "player_choice" => {
                exact_body_keys::<D>(
                    &map,
                    &["kind", "text_key", "conditions", "on_select", "next"],
                )?;
                let conditions = body_field::<D, Vec<String>>(&map, "conditions")?;
                let next = body_field::<D, Ulid>(&map, "next")?;
                let on_select = body_field::<D, Vec<ActionCall>>(&map, "on_select")?;
                let text_key = body_field::<D, String>(&map, "text_key")?;
                Ok(Self::PlayerChoice {
                    text_key,
                    conditions,
                    on_select,
                    next,
                })
            }
            "jump" => {
                exact_body_keys::<D>(&map, &["kind", "target"])?;
                Ok(Self::Jump {
                    target: body_field::<D, Ulid>(&map, "target")?,
                })
            }
            "link" => {
                exact_body_keys::<D>(&map, &["kind", "target"])?;
                Ok(Self::Link {
                    target: body_field::<D, Ulid>(&map, "target")?,
                })
            }
            "end" => {
                exact_body_keys::<D>(&map, &["kind"])?;
                Ok(Self::End)
            }
            other => Err(de::Error::unknown_variant(
                other,
                &["npc_line", "player_choice", "jump", "link", "end"],
            )),
        }
    }
}
