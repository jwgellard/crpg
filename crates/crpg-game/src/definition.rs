//! The immutable game definition built by [`crate::compile`] (ADR-0039 A3.1).

use std::collections::BTreeMap;

use crpg_core::Ulid;
use crpg_data::{Bounds, Campaign, Digest, EventGraph, LoadedCampaign, Quest, Transform, VarDecl};
use crpg_script::SubjectIndex;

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
}

impl GameDefinition {
    /// Builds a definition from its compiled parts; crate-private so only
    /// `compile` constructs one.
    pub(crate) fn new(
        identity: GameIdentity,
        campaign: LoadedCampaign,
        manifest: Campaign,
        variables: Vec<VarDecl>,
        pages: PageSet,
        entry: Entry,
        area_bounds: BTreeMap<Ulid, Bounds>,
    ) -> Self {
        Self {
            identity,
            campaign,
            manifest,
            variables,
            pages,
            entry,
            area_bounds,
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

    /// Every area's authored bounds by area identity.
    pub fn area_bounds(&self) -> &BTreeMap<Ulid, Bounds> {
        &self.area_bounds
    }
}
