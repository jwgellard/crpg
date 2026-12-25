//! The immutable game definition built by [`crate::compile`] (ADR-0039 A3.1).

use std::collections::BTreeMap;

use crpg_core::Ulid;
use crpg_data::{
    Bounds, Campaign, Digest, Document, EventGraph, LoadedCampaign, Quest, Transform, VarDecl,
};
use crpg_script::{Interpreter, PageProblem, PageVocabulary, SubjectIndex};
use crpg_sim::CreatureSpec;

use crate::operations::OperationTable;
use crate::placed::{PlacedCreature, SpecTables};
use crate::presentation::Presentation;
use crate::relations::Relations;
use crate::seats::Seats;

/// The definition's identity: campaign, version text and content digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameIdentity {
    /// Campaign manifest identity.
    pub campaign: Ulid,
    /// Manifest version text (`version.to_string()`), as a save records it.
    pub version: String,
    /// Authoritative-content digest (ADR-0039 A3.1).
    pub digest: Digest,
}

/// One encounter of the entry area (ADR-0039 A3.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntryEncounter {
    /// The encounter's identity.
    pub id: Ulid,
    /// The ruleset governing the encounter.
    pub ruleset: Ulid,
    /// `None`: `engage` absent; `Some(n)`: `n` authored triggers (`Some(0)` is "never").
    pub engage: Option<usize>,
}

/// The validated campaign entry point.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Starting world identity.
    pub world: Ulid,
    /// Starting area identity.
    pub area: Ulid,
    /// Spawn placement identity.
    pub spawn: Ulid,
    /// The spawn placement's authored transform.
    pub transform: Transform,
}

/// The page set the interpreter is built from: trigger graphs, quests and
/// placement subject facts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageSet {
    pages: Vec<EventGraph>,
    quests: Vec<Quest>,
    subjects: SubjectIndex,
}

impl PageSet {
    /// Collects the page set; crate-private so only `compile` builds one.
    pub(crate) fn new(pages: Vec<EventGraph>, quests: Vec<Quest>, subjects: SubjectIndex) -> Self {
        Self {
            pages,
            quests,
            subjects,
        }
    }

    /// Trigger graphs in document key order, then authored order.
    pub fn pages(&self) -> &[EventGraph] {
        &self.pages
    }

    /// Quests in document key order.
    pub fn quests(&self) -> &[Quest] {
        &self.quests
    }

    /// Placement subject facts.
    pub fn subjects(&self) -> &SubjectIndex {
        &self.subjects
    }
}

/// Immutable; constructed only by `compile`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameDefinition {
    identity: GameIdentity,
    campaign: LoadedCampaign,
    manifest: Campaign,
    variables: Vec<VarDecl>,
    pages: PageSet,
    entry: Entry,
    area_bounds: BTreeMap<Ulid, Bounds>,
    placed: BTreeMap<Ulid, PlacedCreature>,
    relations: Relations,
    seats: Seats,
    presentation: Presentation,
    operations: OperationTable,
}

impl GameDefinition {
    /// Builds a definition from its compiled parts; crate-private so only
    /// `compile` constructs one.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        identity: GameIdentity,
        campaign: LoadedCampaign,
        manifest: Campaign,
        variables: Vec<VarDecl>,
        pages: PageSet,
        entry: Entry,
        area_bounds: BTreeMap<Ulid, Bounds>,
        placed: BTreeMap<Ulid, PlacedCreature>,
        relations: Relations,
        seats: Seats,
        presentation: Presentation,
        operations: OperationTable,
    ) -> Self {
        Self {
            identity,
            campaign,
            manifest,
            variables,
            pages,
            entry,
            area_bounds,
            placed,
            relations,
            seats,
            presentation,
            operations,
        }
    }

    /// The definition's identity: campaign, version and digest.
    pub fn identity(&self) -> &GameIdentity {
        &self.identity
    }

    /// The validated loaded campaign.
    pub fn campaign(&self) -> &LoadedCampaign {
        &self.campaign
    }

    /// The campaign manifest document.
    pub fn manifest(&self) -> &Campaign {
        &self.manifest
    }

    /// Every variable declaration in document key order, then authored order.
    pub fn variables(&self) -> &[VarDecl] {
        &self.variables
    }

    /// The page set.
    pub fn pages(&self) -> &PageSet {
        &self.pages
    }

    /// The validated entry point and spawn transform.
    pub fn entry(&self) -> &Entry {
        &self.entry
    }

    /// The encounters of the entry area, in document key order.
    pub fn entry_encounters(&self) -> Vec<EntryEncounter> {
        crpg_data::entry_area_encounters(&self.campaign)
            .into_iter()
            .map(|encounter| EntryEncounter {
                id: encounter.id,
                ruleset: encounter.ruleset,
                engage: encounter.engage.as_ref().map(|triggers| triggers.len()),
            })
            .collect()
    }

    /// Every ruleset's id in document key order, duplicates as they occur.
    pub fn rulesets(&self) -> Vec<Ulid> {
        self.campaign
            .documents
            .values()
            .filter_map(|document| match document {
                Document::Ruleset(ruleset) => Some(ruleset.id),
                _ => None,
            })
            .collect()
    }

    /// Every area's authored bounds by area identity.
    pub fn area_bounds(&self) -> &BTreeMap<Ulid, Bounds> {
        &self.area_bounds
    }

    /// Every creature placement with its overrides applied, by placement id.
    pub fn placed_creatures(&self) -> &BTreeMap<Ulid, PlacedCreature> {
        &self.placed
    }

    /// One placed creature by placement id.
    pub fn placed_creature(&self, placement: Ulid) -> Option<&PlacedCreature> {
        self.placed.get(&placement)
    }

    /// `None` unless `placement` is a creature placement and `ruleset` a
    /// ruleset.
    pub fn creature_spec(&self, placement: Ulid, ruleset: Ulid) -> Option<CreatureSpec<'_>> {
        let placed = self.placed.get(&placement)?;
        let ruleset = self
            .campaign
            .documents
            .values()
            .find_map(|document| match document {
                Document::Ruleset(value) if value.id == ruleset => Some(value),
                _ => None,
            })?;
        Some(CreatureSpec {
            ruleset,
            placement: placed.placement(),
            area: placed.area(),
            creature: placed.creature(),
        })
    }

    /// The document lookups one encounter spec borrows.
    pub fn spec_tables(&self) -> SpecTables<'_> {
        SpecTables::new(&self.campaign, &self.placed, self.relations.hostility())
    }

    /// The faction relation table.
    pub fn relations(&self) -> &Relations {
        &self.relations
    }

    /// The seat plan.
    pub fn seats(&self) -> &Seats {
        &self.seats
    }

    /// The presentation tables.
    pub fn presentation(&self) -> &Presentation {
        &self.presentation
    }

    /// The operation signature table (ADR-0039 A1.2).
    pub fn operations(&self) -> &OperationTable {
        &self.operations
    }

    /// A fresh page interpreter for one host (ADR-0039 A3.4): the compiled page
    /// set judged with `vocabulary`, the built-ins plus the host's trusted
    /// extras. Parses and validates no document; every call builds a new one.
    pub fn build_interpreter(
        &self,
        vocabulary: PageVocabulary,
    ) -> Result<Interpreter, Vec<PageProblem>> {
        Interpreter::new(
            self.pages.pages().to_vec(),
            self.pages.quests(),
            self.pages.subjects().clone(),
            vocabulary,
        )
    }
}
