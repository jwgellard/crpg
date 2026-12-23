//! The pure, I/O-free compile (ADR-0039 A3.1; T193 B-1–B-9).

use std::collections::BTreeMap;
use std::fmt;

use crpg_data::{
    Campaign, DataError, Diagnostic, DiagnosticCode, Document, LoadedCampaign, Severity, SourcePath,
};
use crpg_script::{
    campaign_interpreter, campaign_placement_facts, CampaignPagesError, PageVocabulary,
    SubjectIndex,
};

use crate::definition::{Entry, GameDefinition, GameIdentity, PageSet};
use crate::digest::content_digest;

/// A compiled campaign and the warnings that did not refuse it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compiled {
    /// The definition.
    pub definition: GameDefinition,
    /// `validate`'s findings, then `validate_runnable`'s, each in its own order.
    pub findings: Vec<Diagnostic>,
}

/// Why a document set does not compile.
#[derive(Debug)]
pub enum CompileError {
    /// The engine version text does not parse.
    EngineVersion {
        /// The input text.
        text: String,
    },
    /// `load_campaign` refused the set.
    Load(DataError),
    /// A finding is an error: every finding of the stages that ran (B-4).
    Invalid(Vec<Diagnostic>),
    /// The page interpreter refused the pages (B-6).
    Pages(CampaignPagesError),
}

impl fmt::Display for CompileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EngineVersion { text } => {
                write!(f, "engine version {text:?} does not parse")
            }
            Self::Load(error) => fmt::Display::fmt(error, f),
            Self::Invalid(findings) => {
                let count = findings
                    .iter()
                    .filter(|finding| finding.severity == Severity::Error)
                    .count();
                let first = findings
                    .iter()
                    .find(|finding| finding.severity == Severity::Error);
                write!(f, "campaign refused: {count} error(s); first: ")?;
                match first {
                    Some(error) => fmt::Display::fmt(error, f),
                    None => Ok(()),
                }
            }
            Self::Pages(error) => fmt::Display::fmt(error, f),
        }
    }
}

impl std::error::Error for CompileError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::EngineVersion { .. } | Self::Invalid(_) => None,
            Self::Load(error) => Some(error),
            Self::Pages(error) => Some(error),
        }
    }
}

/// Compiles one document set; pure, deterministic, no I/O (ADR-0039 A3.1).
pub fn compile(
    files: &BTreeMap<SourcePath, Vec<u8>>,
    engine_version: &str,
) -> Result<Compiled, CompileError> {
    // Stage 1: parse the engine version text.
    let version = engine_version
        .parse()
        .map_err(|_| CompileError::EngineVersion {
            text: engine_version.to_owned(),
        })?;

    // Stage 2: load and check the document set.
    let loaded = crpg_data::load_campaign(files, &version).map_err(CompileError::Load)?;

    // Stage 3: crpg-data's semantic validation and runnability findings.
    let mut findings = crpg_data::validate(&loaded);
    findings.extend(crpg_data::validate_runnable(&loaded));
    if findings
        .iter()
        .any(|finding| finding.severity == Severity::Error)
    {
        return Err(CompileError::Invalid(findings));
    }

    // Stage 4: compile's own whole-definition checks.
    let (manifest_path, manifest) = manifest(&loaded);
    let checks = entry_findings(&loaded, &manifest_path, manifest);
    if !checks.is_empty() {
        findings.extend(checks);
        return Err(CompileError::Invalid(findings));
    }

    // Stage 5: build the page interpreter only to judge the pages, then drop it.
    let interpreter =
        campaign_interpreter(&loaded, PageVocabulary::builtin()).map_err(CompileError::Pages)?;
    drop(interpreter);

    // Stage 6: build the immutable definition.
    let digest = content_digest(files, &loaded.documents);
    let identity = GameIdentity {
        campaign: manifest.id,
        version: manifest.version.to_string(),
        digest,
    };
    let entry = Entry {
        world: manifest.entry.world,
        area: manifest.entry.area,
        spawn: manifest.entry.spawn,
        transform: spawn_transform(&loaded, manifest),
    };
    let mut variables = Vec::new();
    let mut pages = Vec::new();
    let mut quests = Vec::new();
    let mut area_bounds = BTreeMap::new();
    for document in loaded.documents.values() {
        match document {
            Document::Variables(document) => {
                variables.extend(document.variables.iter().cloned());
            }
            Document::World(world) => {
                variables.extend(world.variables.iter().cloned());
            }
            Document::Triggers(triggers) => {
                pages.extend(triggers.graphs.iter().cloned());
            }
            Document::Quest(quest) => {
                quests.push(quest.clone());
            }
            Document::Area(area) => {
                area_bounds.insert(area.id, area.bounds.clone());
            }
            _ => {}
        }
    }
    let subjects = SubjectIndex::new(campaign_placement_facts(&loaded))
        .expect("stage 5 verified the subject facts");
    let page_set = PageSet::new(pages, quests, subjects);
    let manifest = manifest.clone();
    let definition = GameDefinition::new(
        identity,
        loaded,
        manifest,
        variables,
        page_set,
        entry,
        area_bounds,
    );
    Ok(Compiled {
        definition,
        findings,
    })
}

/// The manifest document and its source path; layout verified both exist.
fn manifest(loaded: &LoadedCampaign) -> (SourcePath, &Campaign) {
    loaded
        .documents
        .iter()
        .find_map(|(path, document)| match document {
            Document::Campaign(manifest) => Some((path.clone(), manifest)),
            _ => None,
        })
        .expect("layout verified campaign")
}

/// Stage 4's entry consistency checks (B-5): the entry area belongs to the
/// entry world, and the spawn is a placement of the entry area.
fn entry_findings(
    loaded: &LoadedCampaign,
    manifest_path: &SourcePath,
    manifest: &Campaign,
) -> Vec<Diagnostic> {
    let entry = &manifest.entry;
    let mut out = Vec::new();
    let area_in_world = loaded.documents.values().any(|document| match document {
        Document::World(world) => world.id == entry.world && world.areas.contains(&entry.area),
        _ => false,
    });
    if !area_in_world {
        out.push(Diagnostic {
            file: Some(manifest_path.clone()),
            pointer: "/entry/area".to_owned(),
            severity: Severity::Error,
            code: DiagnosticCode::ForeignReference,
            message: format!(
                "entry area {} is not an area of world {}",
                entry.area, entry.world
            ),
            suggested_fix: Some(
                "list the area in the world, or set entry.area to one of its areas".to_owned(),
            ),
        });
    }
    let spawn_in_area = loaded.documents.values().any(|document| match document {
        Document::Placements(placements) => {
            placements.area == entry.area
                && placements
                    .placements
                    .iter()
                    .any(|placement| placement.id == entry.spawn)
        }
        _ => false,
    });
    if !spawn_in_area {
        out.push(Diagnostic {
            file: Some(manifest_path.clone()),
            pointer: "/entry/spawn".to_owned(),
            severity: Severity::Error,
            code: DiagnosticCode::ForeignReference,
            message: format!(
                "entry spawn {} is not a placement of area {}",
                entry.spawn, entry.area
            ),
            suggested_fix: Some("set entry.spawn to a placement in the entry area".to_owned()),
        });
    }
    out
}

/// The spawn placement's authored transform; stage 4 verified the placement.
fn spawn_transform(loaded: &LoadedCampaign, manifest: &Campaign) -> crpg_data::Transform {
    let entry = &manifest.entry;
    loaded
        .documents
        .values()
        .find_map(|document| match document {
            Document::Placements(placements) if placements.area == entry.area => placements
                .placements
                .iter()
                .find(|placement| placement.id == entry.spawn)
                .map(|placement| placement.transform.clone()),
            _ => None,
        })
        .expect("stage 4 verified the spawn placement")
}
