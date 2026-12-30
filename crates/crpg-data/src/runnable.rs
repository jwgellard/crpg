//! Whether this engine build can run a loaded campaign (ADR-0039 A3.5).
//!
//! [`validate`](crate::validate) answers "is the content well formed"; this
//! module answers "can the engine start it". The seat findings live here, not
//! in `validate`, because several callers refuse on *any* `validate` finding,
//! warnings included, and `implicit_seat_plan` fires on every shipped
//! campaign. One public helper, [`seat_plan`], names where the seats come
//! from so every caller applies the same rule.

use crate::inventory::{escape_segment, object_occurrences};
use crate::validation::{push, push_warning};
use crate::{
    id_namespace, is_engine_namespace, ActionsDocument, Campaign, Diagnostic, DiagnosticCode,
    Document, Encounter, LoadedCampaign, NodeBody, ObjectKind, PlayerSlot, SourcePath, Trigger,
    EXECUTABLE_SET,
};
use crpg_core::Ulid;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Where a campaign's seat plan comes from (ADR-0039 A3.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeatPlan<'a> {
    /// `Campaign.players` is present.
    Authored(&'a [PlayerSlot]),
    /// No `players`: one slot controls `encounter`'s first participant's side.
    Implicit {
        /// The seat encounter (Reading 8).
        encounter: Ulid,
    },
    /// No `players` and no entry-area encounter.
    Missing,
}

/// When a `not_executed` row matches a value (ADR-0039 A3.8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Condition {
    /// The pointer exists.
    Present,
    /// An array or object with a member, or a non-empty string.
    NonEmpty,
    /// Its compact JSON text (`serde_json::to_string`) is one of these.
    In(&'static [&'static str]),
    /// Its compact JSON text is none of these.
    NotIn(&'static [&'static str]),
    /// A ULID string naming (first occurrence) an object of one of these kinds.
    RefersTo(&'static [ObjectKind]),
    /// The document is not the first of its family in key order (pattern "").
    AfterFirst,
    /// The matched pointer is at or under `/placements/<i>` in a placements
    /// document and that placement's `prefab` ULID names (first occurrence)
    /// an object whose kind is in `kinds`.
    PlacementPrefabIn(&'static [ObjectKind]),
}

/// One row of the `not_executed` table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotExecutedRow {
    /// Schema type without version, e.g. `crpg.placements`.
    pub family: &'static str,
    /// RFC 6901 pattern; a token `*` matches any member or index; a token
    /// ending in `*` matches object members whose escaped key starts with
    /// the text before it; `""` is the document root.
    pub pattern: &'static str,
    /// When a matched value counts.
    pub condition: Condition,
    /// Why it is not executed, in plain words.
    pub status: &'static str,
    /// The ADR-0039 row (or plan id) that wires it, or `none`.
    pub owner: &'static str,
}

/// The table (Behaviour B-8).
pub const NOT_EXECUTED: &[NotExecutedRow] = &[
    NotExecutedRow {
        family: "crpg.placements",
        pattern: "/placements/*/overrides/~1stats~1*",
        condition: Condition::PlacementPrefabIn(&[ObjectKind::Item]),
        status: "no run time applies a placement's stat override",
        owner: "F0j-1",
    },
    NotExecutedRow {
        family: "crpg.placements",
        pattern: "/placements/*/overrides/~1inventory",
        condition: Condition::Present,
        status: "no run time reads a placement's inventory override",
        owner: "F3",
    },
    NotExecutedRow {
        family: "crpg.placements",
        pattern: "/placements/*/overrides/~1model",
        condition: Condition::Present,
        status: "no client loads a placement's model override",
        owner: "none",
    },
    NotExecutedRow {
        family: "crpg.placements",
        pattern: "/placements/*/prefab",
        condition: Condition::RefersTo(&[ObjectKind::Item]),
        status: "a placed item creates no entity",
        owner: "F3",
    },
    NotExecutedRow {
        family: "crpg.placements",
        pattern: "/placements/*/prefab",
        condition: Condition::RefersTo(&[ObjectKind::Prop]),
        status: "a placed prop creates no entity",
        owner: "none",
    },
    NotExecutedRow {
        family: "crpg.placements",
        pattern: "/placements/*/transform/rotation",
        condition: Condition::NotIn(&["[0,0,0]"]),
        status: "no run time reads a placement's rotation",
        owner: "none",
    },
    NotExecutedRow {
        family: "crpg.placements",
        pattern: "/placements/*/transform/scale",
        condition: Condition::NotIn(&["[65536,65536,65536]"]),
        status: "no run time reads a placement's scale",
        owner: "none",
    },
    NotExecutedRow {
        family: "crpg.dialogue",
        pattern: "",
        condition: Condition::Present,
        status: "no engine plays dialogue",
        owner: "F8",
    },
    NotExecutedRow {
        family: "crpg.world",
        pattern: "/variables/*/scope",
        condition: Condition::In(&["\"world\"", "\"graph\""]),
        status: "world and graph variables have no store",
        owner: "none",
    },
    NotExecutedRow {
        family: "crpg.variables",
        pattern: "/variables/*/scope",
        condition: Condition::In(&["\"world\"", "\"graph\""]),
        status: "world and graph variables have no store",
        owner: "none",
    },
    NotExecutedRow {
        family: "crpg.triggers",
        pattern: "/graphs/*/locals/*/scope",
        condition: Condition::In(&["\"world\"", "\"graph\""]),
        status: "world and graph variables have no store",
        owner: "none",
    },
    NotExecutedRow {
        family: "crpg.world",
        pattern: "/variables/*/scope",
        condition: Condition::In(&["\"campaign\""]),
        status: "campaign variables are not read or written until var.set",
        owner: "F4",
    },
    NotExecutedRow {
        family: "crpg.variables",
        pattern: "/variables/*/scope",
        condition: Condition::In(&["\"campaign\""]),
        status: "campaign variables are not read or written until var.set",
        owner: "F4",
    },
    NotExecutedRow {
        family: "crpg.triggers",
        pattern: "/graphs/*/locals/*/scope",
        condition: Condition::In(&["\"campaign\""]),
        status: "campaign variables are not read or written until var.set",
        owner: "F4",
    },
    NotExecutedRow {
        family: "crpg.world",
        pattern: "/variables/*/scope",
        condition: Condition::In(&["\"area\""]),
        status: "area variables have no store yet",
        owner: "F4",
    },
    NotExecutedRow {
        family: "crpg.variables",
        pattern: "/variables/*/scope",
        condition: Condition::In(&["\"area\""]),
        status: "area variables have no store yet",
        owner: "F4",
    },
    NotExecutedRow {
        family: "crpg.triggers",
        pattern: "/graphs/*/locals/*/scope",
        condition: Condition::In(&["\"area\""]),
        status: "area variables have no store yet",
        owner: "F4",
    },
    NotExecutedRow {
        family: "crpg.ruleset",
        pattern: "/stats/*/kind",
        condition: Condition::NotIn(&["\"int\""]),
        status: "no rule reads a stat that is not int",
        owner: "F3",
    },
    NotExecutedRow {
        family: "crpg.ruleset",
        pattern: "/pools/*/refresh/type",
        condition: Condition::In(&["\"on_rest\""]),
        status: "no rest refreshes this pool yet",
        owner: "F0i",
    },
    NotExecutedRow {
        family: "crpg.ruleset",
        pattern: "/preview",
        condition: Condition::Present,
        status: "no host answers an odds preview yet",
        owner: "F0h",
    },
    NotExecutedRow {
        family: "crpg.effect",
        pattern: "/grants",
        condition: Condition::Present,
        status: "no rule reads the tags an effect grants",
        owner: "F3",
    },
    NotExecutedRow {
        family: "crpg.creature",
        pattern: "/inventory",
        condition: Condition::NonEmpty,
        status: "no run time reads a creature's inventory",
        owner: "F3",
    },
    NotExecutedRow {
        family: "crpg.item",
        pattern: "/stats",
        condition: Condition::NonEmpty,
        status: "no run time reads an item's stats",
        owner: "F3",
    },
    NotExecutedRow {
        family: "crpg.creature",
        pattern: "/model",
        condition: Condition::Present,
        status: "no client loads this model",
        owner: "none",
    },
    NotExecutedRow {
        family: "crpg.item",
        pattern: "/model",
        condition: Condition::Present,
        status: "no client loads this model",
        owner: "none",
    },
    NotExecutedRow {
        family: "crpg.prop",
        pattern: "/model",
        condition: Condition::Present,
        status: "no client loads this model",
        owner: "none",
    },
    NotExecutedRow {
        family: "crpg.area",
        pattern: "/ambience",
        condition: Condition::NotIn(&["null"]),
        status: "no client plays ambience",
        owner: "none",
    },
    NotExecutedRow {
        family: "crpg.area",
        pattern: "/neighbours",
        condition: Condition::NonEmpty,
        status: "no run time travels to a neighbour",
        owner: "F11",
    },
    NotExecutedRow {
        family: "crpg.graph",
        pattern: "",
        condition: Condition::Present,
        status: "a standalone graph never runs; pages run only from an area's triggers",
        owner: "F15",
    },
    NotExecutedRow {
        family: "crpg.quest",
        pattern: "/states/*/on_enter",
        condition: Condition::NonEmpty,
        status: "no run time runs a quest state's on_enter calls",
        owner: "F8",
    },
    NotExecutedRow {
        family: "crpg.quest",
        pattern: "/states/*/terminal",
        condition: Condition::In(&["true"]),
        status: "no run time reads terminal; only validation does",
        owner: "T057",
    },
    NotExecutedRow {
        family: "crpg.locale",
        pattern: "",
        condition: Condition::AfterFirst,
        status: "only one locale is read",
        owner: "none",
    },
    NotExecutedRow {
        family: "crpg.faction",
        pattern: "/relations",
        condition: Condition::NonEmpty,
        status: "no run time reads faction relations yet",
        owner: "F0l",
    },
    NotExecutedRow {
        family: "crpg.ui",
        pattern: "",
        condition: Condition::Present,
        status: "no client draws the ruleset UI document yet",
        owner: "F9",
    },
    NotExecutedRow {
        family: "crpg.effect",
        pattern: "/lifetime",
        condition: Condition::Present,
        status: "no run time applies a permanent, while-equipped or until-rest lifetime",
        owner: "F3",
    },
    NotExecutedRow {
        family: "crpg.effect",
        pattern: "/modifiers/*/condition",
        condition: Condition::Present,
        status: "no rule reads a modifier's condition",
        owner: "F3",
    },
    NotExecutedRow {
        family: "crpg.item",
        pattern: "/equip",
        condition: Condition::Present,
        status: "no run time equips an item",
        owner: "F3",
    },
    NotExecutedRow {
        family: "crpg.creature",
        pattern: "/equipped",
        condition: Condition::Present,
        status: "no run time equips a creature's starting items",
        owner: "F3",
    },
    NotExecutedRow {
        family: "crpg.placements",
        pattern: "/placements/*/overrides/~1equipped",
        condition: Condition::Present,
        status: "no run time reads a placement's equipped override",
        owner: "F3",
    },
    NotExecutedRow {
        family: "crpg.ruleset",
        pattern: "/slots",
        condition: Condition::Present,
        status: "no run time uses equipment slots",
        owner: "F3",
    },
    NotExecutedRow {
        family: "crpg.ruleset",
        pattern: "/item_totals",
        condition: Condition::Present,
        status: "no run time sums item stats into a stat",
        owner: "F3",
    },
    NotExecutedRow {
        family: "crpg.ability",
        pattern: "/item_costs",
        condition: Condition::Present,
        status: "no run time pays an ability's item cost",
        owner: "F3",
    },
    NotExecutedRow {
        family: "crpg.ruleset",
        pattern: "/rests",
        condition: Condition::Present,
        status: "no run time reads a declared rest kind",
        owner: "F3",
    },
    NotExecutedRow {
        family: "crpg.ruleset",
        pattern: "/options",
        condition: Condition::Present,
        status: "no run time applies a ruleset option's grants",
        owner: "F3",
    },
    NotExecutedRow {
        family: "crpg.ruleset",
        pattern: "/choices",
        condition: Condition::Present,
        status: "no run time asks a ruleset choice",
        owner: "F3",
    },
    NotExecutedRow {
        family: "crpg.ruleset",
        pattern: "/progressions",
        condition: Condition::Present,
        status: "no run time advances a progression",
        owner: "F3",
    },
    NotExecutedRow {
        family: "crpg.ruleset",
        pattern: "/creation",
        condition: Condition::Present,
        status: "no run time runs character creation",
        owner: "F3",
    },
    NotExecutedRow {
        family: "crpg.ability",
        pattern: "/target_bonus_stats",
        condition: Condition::Present,
        status: "no rule adds a target's stat to a roll",
        owner: "F3",
    },
    NotExecutedRow {
        family: "crpg.ruleset",
        pattern: "/damage_routes",
        condition: Condition::Present,
        status: "no run time routes damage through a declared route",
        owner: "F3",
    },
    NotExecutedRow {
        family: "crpg.ability",
        pattern: "/damage/*/route",
        condition: Condition::Present,
        status: "no run time reads a damage entry's route",
        owner: "F3",
    },
    NotExecutedRow {
        family: "crpg.ability",
        pattern: "/reaction",
        condition: Condition::Present,
        status: "no run time offers or takes a reaction",
        owner: "F3",
    },
];

/// The manifest: the first `Document::Campaign` in key order, with its path.
fn manifest(campaign: &LoadedCampaign) -> Option<(&SourcePath, &Campaign)> {
    campaign
        .documents
        .iter()
        .find_map(|(path, document)| match document {
            Document::Campaign(manifest) => Some((path, manifest)),
            _ => None,
        })
}

/// The area of `placement` (Reading 8), or `None`.
///
/// It is the `area` of the first placements document, in key order, that
/// lists the placement.
pub fn placement_area(campaign: &LoadedCampaign, placement: Ulid) -> Option<Ulid> {
    campaign
        .documents
        .values()
        .find_map(|document| match document {
            Document::Placements(listed) if listed.placements.iter().any(|p| p.id == placement) => {
                Some(listed.area)
            }
            _ => None,
        })
}

/// The area of an encounter: the area of its first participant's placement.
fn encounter_area(campaign: &LoadedCampaign, encounter: &Encounter) -> Option<Ulid> {
    let first = encounter.participants.first()?;
    placement_area(campaign, first.placement)
}

/// The encounters whose area is the manifest's `entry.area`, in document key order.
pub fn entry_area_encounters(campaign: &LoadedCampaign) -> Vec<&Encounter> {
    let Some((_, manifest)) = manifest(campaign) else {
        return Vec::new();
    };
    let entry = manifest.entry.area;
    campaign
        .documents
        .values()
        .filter_map(|document| match document {
            Document::Encounter(encounter)
                if encounter_area(campaign, encounter) == Some(entry) =>
            {
                Some(encounter)
            }
            _ => None,
        })
        .collect()
}

/// The first of [`entry_area_encounters`] whose `engage` is `None`.
///
/// `Some([])` means "never" and is not a start encounter.
pub fn start_encounter(campaign: &LoadedCampaign) -> Option<&Encounter> {
    entry_area_encounters(campaign)
        .into_iter()
        .find(|encounter| encounter.engage.is_none())
}

/// The seat source; `None` when `documents` holds no `Document::Campaign`.
///
/// Without `players` the seat encounter is the start encounter, else the
/// first entry-area encounter.
pub fn seat_plan(campaign: &LoadedCampaign) -> Option<SeatPlan<'_>> {
    let (_, manifest) = manifest(campaign)?;
    if let Some(players) = &manifest.players {
        return Some(SeatPlan::Authored(players));
    }
    let candidates = entry_area_encounters(campaign);
    let seat = candidates
        .iter()
        .find(|encounter| encounter.engage.is_none())
        .or_else(|| candidates.first());
    Some(match seat {
        Some(encounter) => SeatPlan::Implicit {
            encounter: encounter.id,
        },
        None => SeatPlan::Missing,
    })
}

/// `not_executed` warnings for `rows`, sorted as `validate` sorts.
pub fn not_executed_findings(
    campaign: &LoadedCampaign,
    rows: &[NotExecutedRow],
) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    if rows.is_empty() {
        return out;
    }
    let mut first_occurrences: BTreeMap<Ulid, ObjectKind> = BTreeMap::new();
    for occurrence in object_occurrences(&campaign.documents) {
        first_occurrences
            .entry(occurrence.id)
            .or_insert(occurrence.kind);
    }
    let serialized: Vec<(&SourcePath, Value, String)> = campaign
        .documents
        .iter()
        .filter_map(|(path, document)| {
            let value = serde_json::to_value(document).ok()?;
            let family = schema_family(&value)?.to_string();
            Some((path, value, family))
        })
        .collect();
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    for (path, value, family) in &serialized {
        let is_first = seen.insert(family.as_str());
        for row in rows {
            if row.family != family.as_str() {
                continue;
            }
            let tokens = pattern_tokens(row.pattern);
            Walk {
                row,
                is_first,
                first_occurrences: &first_occurrences,
                document: value,
                path,
                out: &mut out,
            }
            .walk(value, &tokens, "");
        }
    }
    sort_findings(&mut out);
    out
}

/// Findings about whether this engine build can run the campaign.
///
/// Never part of [`validate`](crate::validate)'s output; pure and sorted as
/// `validate` sorts (file, pointer, code, severity, message, fix).
pub fn validate_runnable(campaign: &LoadedCampaign) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    if let Some((path, manifest)) = manifest(campaign) {
        match seat_plan(campaign) {
            Some(SeatPlan::Implicit { encounter }) => push_warning(
                &mut out,
                path,
                "/players".into(),
                DiagnosticCode::ImplicitSeatPlan,
                format!(
                    "no players: one slot controls the side of encounter {encounter}'s first participant"
                ),
                Some("set players to choose what each player controls"),
            ),
            Some(SeatPlan::Missing) => push(
                &mut out,
                path,
                "/players".into(),
                DiagnosticCode::MissingSeatPlan,
                format!(
                    "no players, and entry area {} has no encounter to take the party from",
                    manifest.entry.area
                ),
                Some("set players: the slots and the creature placements each controls"),
            ),
            Some(SeatPlan::Authored(_)) | None => {}
        }
    }

    // T189 B-4: per namespace, the first actions document in key order.
    let mut packages: BTreeMap<&str, &ActionsDocument> = BTreeMap::new();
    for document in campaign.documents.values() {
        if let Document::Actions(actions) = document {
            packages
                .entry(actions.namespace.as_str())
                .or_insert(actions);
        }
    }

    // B-3: pages are `crpg.triggers/1` graphs.
    for (path, document) in &campaign.documents {
        let Document::Triggers(triggers) = document else {
            continue;
        };
        for (g, graph) in triggers.graphs.iter().enumerate() {
            let gb = format!("/graphs/{g}");
            let gid = graph.id;
            let kind = graph.entry.kind_word();
            if !EXECUTABLE_SET.triggers.contains(&kind) {
                push(
                    &mut out,
                    path,
                    format!("{gb}/entry/kind"),
                    DiagnosticCode::UnsupportedTrigger,
                    format!(
                        "page {gid} has a {kind} trigger; this engine runs only death and quest_state_change pages"
                    ),
                    Some("set the trigger to death or quest_state_change, or remove the page"),
                );
            }
            match &graph.entry {
                Trigger::Death { subject: None } => push(
                    &mut out,
                    path,
                    format!("{gb}/entry/subject"),
                    DiagnosticCode::MissingSubject,
                    format!("page {gid} has a death trigger with no subject"),
                    Some("set what the page is about"),
                ),
                Trigger::QuestStateChange { quest, state } => {
                    if quest.is_none() {
                        push(
                            &mut out,
                            path,
                            format!("{gb}/entry/quest"),
                            DiagnosticCode::MissingSubject,
                            format!("page {gid} has a quest_state_change trigger with no quest"),
                            Some("set what the page is about"),
                        );
                    }
                    if state.is_none() {
                        push(
                            &mut out,
                            path,
                            format!("{gb}/entry/state"),
                            DiagnosticCode::MissingSubject,
                            format!("page {gid} has a quest_state_change trigger with no state"),
                            Some("set what the page is about"),
                        );
                    }
                }
                _ => {}
            }
            for (j, node) in graph.nodes.iter().enumerate() {
                let nb = format!("{gb}/nodes/{j}/body");
                let kind = node.body.kind_word();
                if !EXECUTABLE_SET.nodes.contains(&kind) {
                    push(
                        &mut out,
                        path,
                        format!("{nb}/kind"),
                        DiagnosticCode::UnsupportedNode,
                        format!(
                            "page {gid} node {} is a {kind} step; this engine runs only action, check and wait steps",
                            node.id
                        ),
                        Some("remove the step, or replace it with an action, check or wait"),
                    );
                }
                let declared = match &node.body {
                    NodeBody::Action { call } => Some((&call.action_id, EXECUTABLE_SET.actions)),
                    NodeBody::Check { call } => Some((&call.action_id, EXECUTABLE_SET.checks)),
                    _ => None,
                };
                if let Some((id, declared)) = declared {
                    let namespace = id_namespace(id);
                    // A package's namespace is known id by id; its kind is
                    // the compiler's to check.
                    let known = match namespace.and_then(|namespace| packages.get(namespace)) {
                        Some(package) => package.declares(id),
                        None => {
                            declared.contains(&id.as_str())
                                || namespace.is_some_and(is_engine_namespace)
                        }
                    };
                    if !known {
                        push(
                            &mut out,
                            path,
                            format!("{nb}/call/action_id"),
                            DiagnosticCode::UnknownAction,
                            format!(
                                "page {gid} node {} calls {id:?}, which no engine namespace or declared package provides",
                                node.id
                            ),
                            Some(
                                "call an engine action such as quest.set, or a declared package's",
                            ),
                        );
                    }
                }
            }
        }
    }

    // B-4: encounters whose participants span more than one area.
    for (path, document) in &campaign.documents {
        let Document::Encounter(encounter) = document else {
            continue;
        };
        let Some(first) = encounter.participants.first() else {
            continue;
        };
        let Some(first_area) = placement_area(campaign, first.placement) else {
            continue;
        };
        for (i, participant) in encounter.participants.iter().enumerate().skip(1) {
            let Some(area) = placement_area(campaign, participant.placement) else {
                continue;
            };
            if area != first_area {
                push(
                    &mut out,
                    path,
                    format!("/participants/{i}/placement"),
                    DiagnosticCode::MixedAreaEncounter,
                    format!(
                        "encounter {} participant {} is in area {area}, but its first participant is in area {first_area}",
                        encounter.id, participant.placement
                    ),
                    Some("move the participants into one area, or split the encounter"),
                );
            }
        }
    }

    // B-5: every entry-area start encounter after the first.
    let starts: Vec<&Encounter> = entry_area_encounters(campaign)
        .into_iter()
        .filter(|encounter| encounter.engage.is_none())
        .collect();
    if let Some((first, rest)) = starts.split_first() {
        for encounter in rest {
            let path = campaign
                .documents
                .iter()
                .find_map(|(path, document)| match document {
                    Document::Encounter(candidate) if candidate.id == encounter.id => Some(path),
                    _ => None,
                });
            if let Some(path) = path {
                push_warning(
                    &mut out,
                    path,
                    "/engage".into(),
                    DiagnosticCode::SeveralStartEncounters,
                    format!(
                        "encounter {} would also start at the campaign start; only {} starts",
                        encounter.id, first.id
                    ),
                    Some("set engage on this encounter, or move it out of the entry area"),
                );
            }
        }
    }

    out.extend(not_executed_findings(campaign, NOT_EXECUTED));
    sort_findings(&mut out);
    out
}

/// Sorts findings as `validate` sorts: file, pointer, code, severity, message, fix.
fn sort_findings(out: &mut [Diagnostic]) {
    out.sort_by(|a, b| {
        (
            &a.file,
            &a.pointer,
            a.code.as_str(),
            a.severity,
            &a.message,
            &a.suggested_fix,
        )
            .cmp(&(
                &b.file,
                &b.pointer,
                b.code.as_str(),
                b.severity,
                &b.message,
                &b.suggested_fix,
            ))
    });
}

/// Schema type without version from a serialized document's envelope.
fn schema_family(value: &Value) -> Option<&str> {
    value
        .get("schema")
        .and_then(Value::as_str)
        .and_then(|schema| schema.split_once('/'))
        .map(|(family, _)| family)
}

/// Splits an RFC 6901 pattern (no leading slash for the root) into tokens.
fn pattern_tokens(pattern: &str) -> Vec<&str> {
    pattern.split('/').skip(1).collect()
}

/// Walks one row's pattern through one serialized document.
struct Walk<'a> {
    row: &'a NotExecutedRow,
    is_first: bool,
    first_occurrences: &'a BTreeMap<Ulid, ObjectKind>,
    document: &'a Value,
    path: &'a SourcePath,
    out: &'a mut Vec<Diagnostic>,
}

impl Walk<'_> {
    fn walk(&mut self, value: &Value, tokens: &[&str], pointer: &str) {
        let Some((&token, rest)) = tokens.split_first() else {
            if condition_holds(
                self.row.condition,
                value,
                self.is_first,
                self.first_occurrences,
                self.document,
                pointer,
            ) {
                push_warning(
                    self.out,
                    self.path,
                    pointer.to_string(),
                    DiagnosticCode::NotExecuted,
                    format!("{}; owner: {}", self.row.status, self.row.owner),
                    Some("keep it for a later engine version, or remove it"),
                );
            }
            return;
        };
        match value {
            Value::Object(map) => {
                if token == "*" {
                    for (key, child) in map {
                        let child_pointer = format!("{pointer}/{}", escape_segment(key));
                        self.walk(child, rest, &child_pointer);
                    }
                } else if let Some(prefix) = token.strip_suffix('*') {
                    for (key, child) in map {
                        let escaped = escape_segment(key);
                        if escaped.starts_with(prefix) {
                            let child_pointer = format!("{pointer}/{escaped}");
                            self.walk(child, rest, &child_pointer);
                        }
                    }
                } else {
                    for (key, child) in map {
                        let escaped = escape_segment(key);
                        if escaped == token {
                            let child_pointer = format!("{pointer}/{escaped}");
                            self.walk(child, rest, &child_pointer);
                            return;
                        }
                    }
                }
            }
            Value::Array(items) => {
                for (index, child) in items.iter().enumerate() {
                    if token == "*" || token == index.to_string() {
                        let child_pointer = format!("{pointer}/{index}");
                        self.walk(child, rest, &child_pointer);
                    }
                }
            }
            // A scalar stops the walk.
            _ => {}
        }
    }
}

/// Evaluates one row condition against the value the pattern reached.
fn condition_holds(
    condition: Condition,
    value: &Value,
    is_first: bool,
    first_occurrences: &BTreeMap<Ulid, ObjectKind>,
    document: &Value,
    pointer: &str,
) -> bool {
    match condition {
        Condition::Present => true,
        Condition::NonEmpty => match value {
            Value::Array(items) => !items.is_empty(),
            Value::Object(map) => !map.is_empty(),
            Value::String(text) => !text.is_empty(),
            _ => false,
        },
        Condition::In(texts) => {
            compact_json(value).is_some_and(|text| texts.contains(&text.as_str()))
        }
        Condition::NotIn(texts) => {
            compact_json(value).is_some_and(|text| !texts.contains(&text.as_str()))
        }
        Condition::RefersTo(kinds) => match value {
            Value::String(text) => text
                .parse::<Ulid>()
                .ok()
                .and_then(|id| first_occurrences.get(&id).copied())
                .is_some_and(|kind| kinds.contains(&kind)),
            _ => false,
        },
        Condition::AfterFirst => !is_first,
        Condition::PlacementPrefabIn(kinds) => {
            placement_prefab_in(document, first_occurrences, kinds, pointer)
        }
    }
}

/// True when `pointer` is under `/placements/<i>` and placement `i`'s prefab
/// first occurs as one of `kinds` (B-6).
fn placement_prefab_in(
    document: &Value,
    first_occurrences: &BTreeMap<Ulid, ObjectKind>,
    kinds: &[ObjectKind],
    pointer: &str,
) -> bool {
    let Some(rest) = pointer.strip_prefix('/') else {
        return false;
    };
    let mut tokens = rest.split('/');
    if tokens.next() != Some("placements") {
        return false;
    }
    let Some(index_text) = tokens.next() else {
        return false;
    };
    let canonical = index_text == "0"
        || (!index_text.is_empty()
            && !index_text.starts_with('0')
            && index_text.bytes().all(|byte| byte.is_ascii_digit()));
    if !canonical {
        return false;
    }
    let Ok(index) = index_text.parse::<usize>() else {
        return false;
    };
    document
        .get("placements")
        .and_then(Value::as_array)
        .and_then(|placements| placements.get(index))
        .and_then(|placement| placement.get("prefab"))
        .and_then(Value::as_str)
        .and_then(|text| text.parse::<Ulid>().ok())
        .and_then(|id| first_occurrences.get(&id))
        .is_some_and(|kind| kinds.contains(kind))
}

/// Compact JSON text used by `In` and `NotIn`.
fn compact_json(value: &Value) -> Option<String> {
    serde_json::to_string(value).ok()
}
