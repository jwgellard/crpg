//! Placed creatures with overrides applied and the lookup tables one
//! encounter spec borrows (T193c, Readings 8–10).

use std::collections::BTreeMap;

use crpg_core::{Fx16_16, Ulid};
use crpg_data::{
    pointer_tokens, Ability, Creature, Document, Effect, Encounter, LoadedCampaign, OutcomeTable,
    OverrideValue, Placement, Ruleset,
};
use crpg_sim::{EncounterSpec, Hostility, PlacementAndArea};

/// One creature placement with its overrides applied (Reading 8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacedCreature {
    area: Ulid,
    placement: Placement,
    keyed: Placement,
    creature: Creature,
}

impl PlacedCreature {
    /// The owning area's identity.
    pub fn area(&self) -> Ulid {
        self.area
    }

    /// The authored placement, unchanged.
    pub fn placement(&self) -> &Placement {
        &self.placement
    }

    /// The effective creature; `id` is the prefab's.
    pub fn creature(&self) -> &Creature {
        &self.creature
    }

    /// The authored placement with `prefab` set to the placement id
    /// (Reading 10).
    pub(crate) fn keyed(&self) -> &Placement {
        &self.keyed
    }
}

/// Builds every creature placement's effective creature (P-1, Reading 8).
pub(crate) fn build_placed(loaded: &LoadedCampaign) -> BTreeMap<Ulid, PlacedCreature> {
    let mut prefabs: BTreeMap<Ulid, &Creature> = BTreeMap::new();
    for document in loaded.documents.values() {
        if let Document::Creature(creature) = document {
            prefabs.entry(creature.id).or_insert(creature);
        }
    }
    let mut placed = BTreeMap::new();
    for document in loaded.documents.values() {
        let Document::Placements(placements) = document else {
            continue;
        };
        for placement in &placements.placements {
            let Some(prefab) = prefabs.get(&placement.prefab) else {
                continue;
            };
            let creature = effective_creature(prefab, placement);
            let mut keyed = placement.clone();
            keyed.prefab = placement.id;
            placed.insert(
                placement.id,
                PlacedCreature {
                    area: placements.area,
                    placement: placement.clone(),
                    keyed,
                    creature,
                },
            );
        }
    }
    placed
}

/// The prefab clone with the executable `/stats/<k>` and `/faction`
/// overrides applied, in key order (Reading 8).
fn effective_creature(prefab: &Creature, placement: &Placement) -> Creature {
    let mut creature = prefab.clone();
    for (key, value) in &placement.overrides {
        let Ok(tokens) = pointer_tokens(key) else {
            continue;
        };
        match tokens.as_slice() {
            [first, stat] if first.as_str() == "stats" => {
                if let OverrideValue::Integer(raw) = value {
                    if let Ok(raw) = i32::try_from(*raw) {
                        creature.stats.insert(stat.clone(), Fx16_16::from_raw(raw));
                    }
                }
            }
            [only] if only.as_str() == "faction" => match value {
                OverrideValue::Null => creature.faction = None,
                OverrideValue::Text(text) => {
                    if let Ok(id) = text.parse::<Ulid>() {
                        creature.faction = Some(id);
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
    creature
}

/// The document lookups one encounter spec borrows (Reading 10).
pub struct SpecTables<'a> {
    rulesets: BTreeMap<Ulid, &'a Ruleset>,
    encounters: BTreeMap<Ulid, &'a Encounter>,
    abilities: BTreeMap<Ulid, &'a Ability>,
    outcome_tables: BTreeMap<Ulid, &'a OutcomeTable>,
    effects: BTreeMap<Ulid, &'a Effect>,
    placements: BTreeMap<Ulid, PlacementAndArea<'a>>,
    creatures: BTreeMap<Ulid, &'a Creature>,
    hostility: &'a Hostility,
}

impl<'a> SpecTables<'a> {
    /// Collects the tables from the definition's loaded campaign and placed
    /// creatures (P-4).
    pub(crate) fn new(
        loaded: &'a LoadedCampaign,
        placed: &'a BTreeMap<Ulid, PlacedCreature>,
        hostility: &'a Hostility,
    ) -> Self {
        let mut rulesets = BTreeMap::new();
        let mut encounters = BTreeMap::new();
        let mut abilities = BTreeMap::new();
        let mut outcome_tables = BTreeMap::new();
        let mut effects = BTreeMap::new();
        let mut placements = BTreeMap::new();
        for document in loaded.documents.values() {
            match document {
                Document::Ruleset(value) => {
                    rulesets.entry(value.id).or_insert(value.as_ref());
                }
                Document::Encounter(value) => {
                    encounters.entry(value.id).or_insert(value);
                }
                Document::Ability(value) => {
                    abilities.entry(value.id).or_insert(value);
                }
                Document::OutcomeTable(value) => {
                    outcome_tables.entry(value.id).or_insert(value);
                }
                Document::Effect(value) => {
                    effects.entry(value.id).or_insert(value);
                }
                Document::Placements(list) => {
                    for placement in &list.placements {
                        let chosen = placed
                            .get(&placement.id)
                            .map_or(placement, |created| created.keyed());
                        placements.insert(
                            placement.id,
                            PlacementAndArea {
                                placement: chosen,
                                area: list.area,
                            },
                        );
                    }
                }
                _ => {}
            }
        }
        let mut creatures = BTreeMap::new();
        for (id, created) in placed {
            creatures.insert(*id, created.creature());
        }
        Self {
            rulesets,
            encounters,
            abilities,
            outcome_tables,
            effects,
            placements,
            creatures,
            hostility,
        }
    }

    /// `None` for an id that is no encounter, or whose ruleset is absent.
    pub fn encounter(&self, encounter: Ulid) -> Option<EncounterSpec<'_>> {
        let encounter = *self.encounters.get(&encounter)?;
        let ruleset = *self.rulesets.get(&encounter.ruleset)?;
        Some(EncounterSpec {
            encounter,
            ruleset,
            abilities: &self.abilities,
            outcome_tables: &self.outcome_tables,
            placements: &self.placements,
            creatures: &self.creatures,
            effects: &self.effects,
            hostility: Some(self.hostility),
        })
    }
}
