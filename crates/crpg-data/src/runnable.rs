//! Whether this engine build can run a loaded campaign (ADR-0039 A3.5).
//!
//! [`validate`](crate::validate) answers "is the content well formed"; this
//! module answers "can the engine start it". The seat findings live here, not
//! in `validate`, because several callers refuse on *any* `validate` finding,
//! warnings included, and `implicit_seat_plan` fires on every shipped
//! campaign. One public helper, [`seat_plan`], names where the seats come
//! from so every caller applies the same rule.

use crate::validation::{push, push_warning};
use crate::{Campaign, Diagnostic, Document, Encounter, LoadedCampaign, PlayerSlot, SourcePath};
use crpg_core::Ulid;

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
                crate::DiagnosticCode::ImplicitSeatPlan,
                format!(
                    "no players: one slot controls the side of encounter {encounter}'s first participant"
                ),
                Some("set players to choose what each player controls"),
            ),
            Some(SeatPlan::Missing) => push(
                &mut out,
                path,
                "/players".into(),
                crate::DiagnosticCode::MissingSeatPlan,
                format!(
                    "no players, and entry area {} has no encounter to take the party from",
                    manifest.entry.area
                ),
                Some("set players: the slots and the creature placements each controls"),
            ),
            Some(SeatPlan::Authored(_)) | None => {}
        }
    }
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
    out
}
