//! Presentation tables: merged locale text, placement names and sides,
//! ability names (T193c, Reading 14).

use std::collections::BTreeMap;

use crpg_core::Ulid;
use crpg_data::{Document, LoadedCampaign};

use crate::placed::PlacedCreature;

/// The presentation tables built from the definition (P-8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Presentation {
    strings: BTreeMap<String, String>,
    combatants: BTreeMap<Ulid, (String, String)>,
    abilities: BTreeMap<Ulid, String>,
}

impl Presentation {
    /// Collects the merged locale strings, placement names and sides, and
    /// ability names (P-8).
    pub(crate) fn from_loaded(
        loaded: &LoadedCampaign,
        placed: &BTreeMap<Ulid, PlacedCreature>,
    ) -> Self {
        let mut strings = BTreeMap::new();
        for document in loaded.documents.values() {
            if let Document::Locale(locale) = document {
                for (key, text) in &locale.strings {
                    strings.insert(key.clone(), text.clone());
                }
            }
        }
        let mut factions: BTreeMap<Ulid, String> = BTreeMap::new();
        for document in loaded.documents.values() {
            if let Document::Faction(faction) = document {
                factions
                    .entry(faction.id)
                    .or_insert_with(|| faction.name.clone());
            }
        }
        let mut abilities = BTreeMap::new();
        for document in loaded.documents.values() {
            if let Document::Ability(ability) = document {
                abilities
                    .entry(ability.id)
                    .or_insert_with(|| lookup(&strings, &ability.name));
            }
        }
        let mut combatants = BTreeMap::new();
        for document in loaded.documents.values() {
            let Document::Placements(list) = document else {
                continue;
            };
            for placement in &list.placements {
                let pair = match placed.get(&placement.id) {
                    Some(created) => {
                        let creature = created.creature();
                        let name = lookup(&strings, &creature.name);
                        let side = match creature.faction.and_then(|id| factions.get(&id)) {
                            Some(faction_key) => lookup(&strings, faction_key),
                            None => lookup(&strings, &creature.name),
                        };
                        (name, side)
                    }
                    None => {
                        let name = lookup(&strings, &placement.name);
                        (name.clone(), name)
                    }
                };
                combatants.insert(placement.id, pair);
            }
        }
        Self {
            strings,
            combatants,
            abilities,
        }
    }

    /// The merged locale text of `key`, else `key`.
    pub fn text(&self, key: &str) -> String {
        lookup(&self.strings, key)
    }

    /// (name, side) of a placement; `(id, id)` as text for an unknown one.
    pub fn combatant(&self, placement: Ulid) -> (String, String) {
        self.combatants.get(&placement).cloned().unwrap_or_else(|| {
            let text = placement.to_string();
            (text.clone(), text)
        })
    }

    /// Ability id to display text.
    pub fn abilities(&self) -> &BTreeMap<Ulid, String> {
        &self.abilities
    }
}

fn lookup(strings: &BTreeMap<String, String>, key: &str) -> String {
    strings.get(key).cloned().unwrap_or_else(|| key.to_owned())
}
