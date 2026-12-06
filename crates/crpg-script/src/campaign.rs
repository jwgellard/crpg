//! The campaign page builder (T168c): turns one loaded campaign into the
//! subject facts and the compiled event-page [`Interpreter`] the host runs.
//!
//! Pages are the graphs of `crpg.triggers/1` documents only; `crpg.graph/1`
//! documents are call targets for the later graph compiler and would refuse a
//! campaign over graphs no trigger fires (T168 Reading 15). Quests are every
//! `crpg.quest/2` document. Documents are read in `LoadedCampaign.documents`
//! key order ([`SourcePath`](crpg_data::SourcePath) is `Ord`), then in authored
//! order. Subject facts cover every placement in the campaign, not only the
//! open encounter's, and a placement's tags are its prefab's own
//! ([`Placement::effective_tags`](crpg_data::Placement::effective_tags)).
//!
//! The builder performs no I/O and no validation of its own: every
//! [`Interpreter::new`] problem is returned unchanged and in its order, so the
//! host only ever takes an interpreter whose pages really run (T168 Reading
//! 13, fail closed at startup).

use std::collections::BTreeMap;
use std::fmt;

use crpg_core::Ulid;
use crpg_data::{Document, LoadedCampaign};

use crate::interpreter::{
    DuplicatePlacement, Interpreter, PageProblem, PlacementFacts, SubjectIndex,
};
use crate::pages::PageVocabulary;

/// Every placement of `campaign` as subject facts (T168c C-1).
///
/// Each placement of every `crpg.placements/2` document, in document key order
/// then authored order, becomes one [`PlacementFacts`]: its id, its prefab,
/// and its effective tags — its own plus the tags of the first
/// `crpg.creature/1`, `crpg.item/2` or `crpg.prop/1` document, in key order,
/// whose id is its prefab, or none when no such document exists. Repeated
/// placement ids are kept, for [`campaign_interpreter`] to refuse. The
/// campaign index is never read.
pub fn campaign_placement_facts(campaign: &LoadedCampaign) -> Vec<PlacementFacts> {
    let prefab_tags = prefab_tags(campaign);
    let mut facts = Vec::new();
    for document in campaign.documents.values() {
        let Document::Placements(placements) = document else {
            continue;
        };
        for placement in &placements.placements {
            let tags = prefab_tags
                .get(&placement.prefab)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            facts.push(PlacementFacts {
                placement: placement.id,
                prefab: placement.prefab,
                tags: placement.effective_tags(tags),
            });
        }
    }
    facts
}

/// The tags of each prefab id, the first document in key order winning.
fn prefab_tags(campaign: &LoadedCampaign) -> BTreeMap<Ulid, Vec<String>> {
    let mut tags: BTreeMap<Ulid, Vec<String>> = BTreeMap::new();
    for document in campaign.documents.values() {
        let (id, document_tags) = match document {
            Document::Creature(creature) => (creature.id, &creature.tags),
            Document::Item(item) => (item.id, &item.tags),
            Document::Prop(prop) => (prop.id, &prop.tags),
            _ => continue,
        };
        tags.entry(id).or_insert_with(|| document_tags.clone());
    }
    tags
}

/// Builds the page runner of one loaded campaign (T168c C-2).
///
/// The subject facts are [`campaign_placement_facts`], refused as
/// [`CampaignPagesError::DuplicatePlacement`] when two placements share an id;
/// the pages are every `crpg.triggers/1` document's graphs, cloned in authored
/// order; the quests are every `crpg.quest/2` document, cloned in key order.
/// [`Interpreter::new`] then validates them with `vocabulary`, and its problems
/// are returned unchanged as [`CampaignPagesError::Pages`]. No other document
/// kind contributes, and nothing is validated here.
pub fn campaign_interpreter(
    campaign: &LoadedCampaign,
    vocabulary: PageVocabulary,
) -> Result<Interpreter, CampaignPagesError> {
    let subjects = SubjectIndex::new(campaign_placement_facts(campaign))
        .map_err(CampaignPagesError::DuplicatePlacement)?;

    let mut pages = Vec::new();
    let mut quests = Vec::new();
    for document in campaign.documents.values() {
        match document {
            Document::Triggers(triggers) => pages.extend(triggers.graphs.iter().cloned()),
            Document::Quest(quest) => quests.push(quest.clone()),
            _ => {}
        }
    }

    Interpreter::new(pages, &quests, subjects, vocabulary).map_err(CampaignPagesError::Pages)
}

/// Why a campaign's pages cannot run (T168c).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CampaignPagesError {
    /// Two placements share an id; nothing was compiled.
    DuplicatePlacement(DuplicatePlacement),
    /// The pages or quests could not start: [`Interpreter::new`]'s problems,
    /// unchanged and in its order.
    Pages(Vec<PageProblem>),
}

impl fmt::Display for CampaignPagesError {
    /// Delegates the duplicate to [`DuplicatePlacement`]; renders a page
    /// failure as `event pages refused: ` then `<object> <problem>` per
    /// problem, joined by `; `.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicatePlacement(error) => fmt::Display::fmt(error, f),
            Self::Pages(problems) => {
                f.write_str("event pages refused: ")?;
                let rendered: Vec<String> = problems
                    .iter()
                    .map(|problem| format!("{} {problem}", problem.object))
                    .collect();
                f.write_str(&rendered.join("; "))
            }
        }
    }
}

impl std::error::Error for CampaignPagesError {
    /// The wrapped [`DuplicatePlacement`] for that variant, else `None`.
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::DuplicatePlacement(error) => Some(error),
            Self::Pages(_) => None,
        }
    }
}
