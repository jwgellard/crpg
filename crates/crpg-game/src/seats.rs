//! The seat plan (T193c, Reading 13).

use std::collections::BTreeMap;

use crpg_core::Ulid;
use crpg_data::{seat_plan, Document, LoadedCampaign, SeatPlan};

use crate::placed::PlacedCreature;

/// The implicit plan's one slot id.
pub const IMPLICIT_SLOT: &str = "player";

/// One seat: its slot name and the placements it controls.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seat {
    /// Slot name.
    pub slot: String,
    /// Controlled placement identities in authored order.
    pub controls: Vec<Ulid>,
}

/// The campaign's seat plan: authored slots or the implicit one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seats {
    slots: Vec<Seat>,
    implicit: Option<Ulid>,
}

impl Seats {
    /// Builds the seat plan from `crpg_data::seat_plan` and the placed
    /// creatures (P-7).
    pub(crate) fn from_loaded(
        loaded: &LoadedCampaign,
        placed: &BTreeMap<Ulid, PlacedCreature>,
    ) -> Self {
        let Some(plan) = seat_plan(loaded) else {
            return Self {
                slots: Vec::new(),
                implicit: None,
            };
        };
        match plan {
            SeatPlan::Authored(slots) => Self {
                slots: slots
                    .iter()
                    .map(|slot| Seat {
                        slot: slot.slot.clone(),
                        controls: slot.controls.clone(),
                    })
                    .collect(),
                implicit: None,
            },
            SeatPlan::Implicit { encounter } => {
                let mut controls = Vec::new();
                let encounter_document =
                    loaded
                        .documents
                        .values()
                        .find_map(|document| match document {
                            Document::Encounter(value) if value.id == encounter => Some(value),
                            _ => None,
                        });
                if let Some(encounter_document) = encounter_document {
                    if let Some(first) = encounter_document.participants.first() {
                        if let Some(first_creature) = placed.get(&first.placement) {
                            let faction = first_creature.creature().faction;
                            let prefab = first_creature.placement().prefab;
                            for participant in &encounter_document.participants {
                                let Some(candidate) = placed.get(&participant.placement) else {
                                    continue;
                                };
                                let matches = match faction {
                                    Some(faction) => candidate.creature().faction == Some(faction),
                                    None => {
                                        candidate.creature().faction.is_none()
                                            && candidate.placement().prefab == prefab
                                    }
                                };
                                if matches && !controls.contains(&participant.placement) {
                                    controls.push(participant.placement);
                                }
                            }
                        }
                    }
                }
                Self {
                    slots: vec![Seat {
                        slot: IMPLICIT_SLOT.to_owned(),
                        controls,
                    }],
                    implicit: Some(encounter),
                }
            }
            SeatPlan::Missing => Self {
                slots: Vec::new(),
                implicit: None,
            },
        }
    }

    /// The seat slots in authored order (one implicit slot when implicit).
    pub fn slots(&self) -> &[Seat] {
        &self.slots
    }

    /// The seat encounter when the plan is implicit.
    pub fn implicit_encounter(&self) -> Option<Ulid> {
        self.implicit
    }
}
