#![forbid(unsafe_code)]
//! T193d cross-layer tests: `crpg-game::compile` over the shipped campaigns,
//! walked by the real `crpg-persist` walker.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crpg_core::Ulid;
use crpg_data::{DataError, Document, LoadedCampaign};
use crpg_game::{
    campaign_document_path, compile, CompileError, Severity, SourcePath, CAMPAIGN_LIMITS,
    ENGINE_VERSION,
};
use crpg_persist::{walk_campaign, RealFs, WalkLimits};
use crpg_sim::{start_encounter, state_hash, EncounterSpec, PlacementAndArea, World};

const SHIPPED: [&str; 4] = [
    "campaigns/demo/adventure",
    "campaigns/demo/walk",
    "campaigns/fixtures/combat_basic",
    "campaigns/fixtures/combat_srd",
];

fn shipped() -> Vec<(&'static str, PathBuf)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    SHIPPED
        .iter()
        .map(|relative| (*relative, root.join(relative)))
        .collect()
}

fn walk(dir: &Path) -> BTreeMap<SourcePath, Vec<u8>> {
    let limits = WalkLimits {
        file_bytes: CAMPAIGN_LIMITS.file_bytes,
        entries: CAMPAIGN_LIMITS.entries,
        depth: CAMPAIGN_LIMITS.depth,
        total_bytes: CAMPAIGN_LIMITS.total_bytes,
    };
    walk_campaign(&RealFs, dir, &limits, campaign_document_path)
        .unwrap_or_else(|error| panic!("walk {}: {error}", dir.display()))
}

fn manifest_id(files: &BTreeMap<SourcePath, Vec<u8>>) -> String {
    let bytes = files
        .iter()
        .find_map(|(path, bytes)| (path.as_str() == "campaign.json").then_some(bytes))
        .expect("campaign.json walked");
    let value: serde_json::Value = serde_json::from_slice(bytes).expect("campaign.json parses");
    value["id"]
        .as_str()
        .expect("campaign id is text")
        .to_owned()
}

#[test]
fn shipped_campaigns_walk_and_compile() {
    for (name, dir) in shipped() {
        let files = walk(&dir);
        let compiled = compile(&files, ENGINE_VERSION)
            .unwrap_or_else(|error| panic!("compile {name}: {error}"));
        assert!(
            compiled
                .findings
                .iter()
                .all(|finding| finding.severity != Severity::Error),
            "{name} has an error finding"
        );
        assert_eq!(
            compiled.definition.identity().campaign.to_string(),
            manifest_id(&files),
            "{name} identity campaign is the manifest id"
        );
        if name.ends_with("combat_basic") {
            assert_eq!(files.len(), 14, "combat_basic map has 14 keys");
        }
    }
}

#[test]
fn shipped_compiles_are_stable_and_distinct() {
    let mut digests = Vec::new();
    for (name, dir) in shipped() {
        let files = walk(&dir);
        let first = compile(&files, ENGINE_VERSION)
            .unwrap_or_else(|error| panic!("compile {name}: {error}"));
        let second = compile(&files, ENGINE_VERSION)
            .unwrap_or_else(|error| panic!("compile {name} again: {error}"));
        assert_eq!(first, second, "{name} compiles are equal");
        digests.push((name, first.definition.identity().digest));
    }
    for i in 0..digests.len() {
        for j in (i + 1)..digests.len() {
            assert_ne!(
                digests[i].1, digests[j].1,
                "{} and {} digests differ",
                digests[i].0, digests[j].0
            );
        }
    }
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("crpg-testkit")
        .join(name);
    match fs::remove_dir_all(&dir) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => panic!("cannot clear {}: {error}", dir.display()),
    }
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn copy_tree(source: &Path, destination: &Path) {
    fs::create_dir_all(destination).expect("create copy dir");
    for entry in fs::read_dir(source).expect("read source dir") {
        let entry = entry.expect("read source entry");
        let target = destination.join(entry.file_name());
        let kind = entry.file_type().expect("entry type");
        if kind.is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).expect("copy file");
        }
    }
}

#[test]
fn walker_and_compile_refuse_alike() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("campaigns/fixtures/combat_basic");
    let dir = temp_dir("t193d_combat_basic_malformed");
    copy_tree(&root, &dir);
    fs::write(dir.join("locale/en.json"), b"{").expect("truncate locale");
    let files = walk(&dir);
    let error = compile(&files, ENGINE_VERSION).expect_err("malformed locale refuses");
    match error {
        CompileError::Load(DataError::Malformed { .. }) => {}
        other => panic!("expected Load(Malformed), got {other:?}"),
    }
}

/// Copied from `crates/crpg-godot/src/core/authority.rs` `SpecParts` (T193d D4).
struct SpecParts<'a> {
    ruleset: &'a crpg_data::Ruleset,
    abilities: BTreeMap<Ulid, &'a crpg_data::Ability>,
    outcome_tables: BTreeMap<Ulid, &'a crpg_data::OutcomeTable>,
    placements: BTreeMap<Ulid, PlacementAndArea<'a>>,
    creatures: BTreeMap<Ulid, &'a crpg_data::Creature>,
    effects: BTreeMap<Ulid, &'a crpg_data::Effect>,
}

impl<'a> SpecParts<'a> {
    fn load(loaded: &'a LoadedCampaign, encounter: &crpg_data::Encounter) -> Result<Self, String> {
        let ruleset = loaded
            .documents
            .values()
            .find_map(|document| match document {
                Document::Ruleset(value) if value.id == encounter.ruleset => Some(value),
                _ => None,
            })
            .ok_or_else(|| format!("missing ruleset {}", encounter.ruleset))?;
        let mut abilities = BTreeMap::new();
        for document in loaded.documents.values() {
            if let Document::Ability(value) = document {
                abilities.insert(value.id, value);
            }
        }
        for listed in &ruleset.abilities {
            if !abilities.contains_key(listed) {
                return Err(format!("missing ability {listed}"));
            }
        }
        let mut outcome_tables = BTreeMap::new();
        for document in loaded.documents.values() {
            if let Document::OutcomeTable(value) = document {
                outcome_tables.insert(value.id, value);
            }
        }
        let mut placements = BTreeMap::new();
        for document in loaded.documents.values() {
            if let Document::Placements(value) = document {
                for placement in &value.placements {
                    placements.insert(
                        placement.id,
                        PlacementAndArea {
                            placement,
                            area: value.area,
                        },
                    );
                }
            }
        }
        let mut creatures = BTreeMap::new();
        for document in loaded.documents.values() {
            if let Document::Creature(value) = document {
                creatures.insert(value.id, value);
            }
        }
        let mut effects = BTreeMap::new();
        for document in loaded.documents.values() {
            if let Document::Effect(value) = document {
                effects.insert(value.id, value);
            }
        }
        Ok(Self {
            ruleset,
            abilities,
            outcome_tables,
            placements,
            creatures,
            effects,
        })
    }

    fn spec(&'a self, encounter: &'a crpg_data::Encounter) -> EncounterSpec<'a> {
        EncounterSpec {
            encounter,
            ruleset: self.ruleset,
            abilities: &self.abilities,
            outcome_tables: &self.outcome_tables,
            placements: &self.placements,
            creatures: &self.creatures,
            effects: &self.effects,
            hostility: None,
        }
    }
}

#[test]
fn definition_specs_start_like_today() {
    let mut encounters_seen = 0;
    for (name, dir) in shipped() {
        let files = walk(&dir);
        let compiled = compile(&files, ENGINE_VERSION)
            .unwrap_or_else(|error| panic!("compile {name}: {error}"));
        let definition = &compiled.definition;
        let campaign = definition.campaign();
        let tables = definition.spec_tables();
        for document in campaign.documents.values() {
            let Document::Encounter(encounter) = document else {
                continue;
            };
            encounters_seen += 1;
            let new_spec = tables
                .encounter(encounter.id)
                .unwrap_or_else(|| panic!("{name} encounter {} missing", encounter.id));
            let parts = SpecParts::load(campaign, encounter)
                .unwrap_or_else(|error| panic!("{name} spec parts: {error}"));
            let old_spec = parts.spec(encounter);
            let mut new_world = World::new(7);
            let mut old_world = World::new(7);
            let new_result = start_encounter(&mut new_world, &new_spec);
            let old_result = start_encounter(&mut old_world, &old_spec);
            assert_eq!(
                new_result, old_result,
                "{name} encounter {} start",
                encounter.id
            );
            assert_eq!(
                state_hash(&new_world),
                state_hash(&old_world),
                "{name} encounter {} state hash",
                encounter.id
            );
            assert_eq!(
                serde_json::to_vec(&new_world).expect("serialize new world"),
                serde_json::to_vec(&old_world).expect("serialize old world"),
                "{name} encounter {} world bytes",
                encounter.id
            );
        }
    }
    assert!(encounters_seen > 0, "shipped campaigns have encounters");
}

/// Presentation subset copied from `crates/crpg-godot/src/core/authority.rs`
/// (T193d D5); `combatant` is lines 432–449 verbatim.
struct BridgePresentation {
    strings: BTreeMap<String, String>,
    placements: BTreeMap<Ulid, (String, Ulid)>,
    creatures: BTreeMap<Ulid, (String, Option<Ulid>)>,
    factions: BTreeMap<Ulid, String>,
}

impl BridgePresentation {
    fn from_loaded(loaded: &LoadedCampaign) -> Self {
        let mut strings = BTreeMap::new();
        let mut placements = BTreeMap::new();
        let mut creatures = BTreeMap::new();
        let mut factions = BTreeMap::new();
        for document in loaded.documents.values() {
            match document {
                Document::Locale(locale) => {
                    for (key, text) in &locale.strings {
                        strings.insert(key.clone(), text.clone());
                    }
                }
                Document::Placements(list) => {
                    for placement in &list.placements {
                        placements.insert(placement.id, (placement.name.clone(), placement.prefab));
                    }
                }
                Document::Creature(creature) => {
                    creatures.insert(creature.id, (creature.name.clone(), creature.faction));
                }
                Document::Faction(faction) => {
                    factions.insert(faction.id, faction.name.clone());
                }
                _ => {}
            }
        }
        Self {
            strings,
            placements,
            creatures,
            factions,
        }
    }

    fn text(&self, key: &str) -> String {
        self.strings
            .get(key)
            .cloned()
            .unwrap_or_else(|| key.to_owned())
    }

    fn combatant(&self, placement: Ulid) -> (String, String) {
        let placed = self.placements.get(&placement);
        let creature = placed.and_then(|(_, prefab)| self.creatures.get(prefab));
        let name = match creature {
            Some((key, _)) => self.text(key),
            None => match placed {
                Some((key, _)) => self.text(key),
                None => placement.to_string(),
            },
        };
        let side = match creature {
            Some((key, faction)) => match faction.and_then(|id| self.factions.get(&id)) {
                Some(faction_key) => self.text(faction_key),
                None => self.text(key),
            },
            None => name.clone(),
        };
        (name, side)
    }
}

#[test]
fn implicit_seats_keep_todays_grants() {
    for (name, dir) in shipped() {
        let files = walk(&dir);
        let compiled = compile(&files, ENGINE_VERSION)
            .unwrap_or_else(|error| panic!("compile {name}: {error}"));
        let definition = &compiled.definition;
        let slots = definition.seats().slots();
        assert_eq!(slots.len(), 1, "{name} has one implicit seat");
        let slot = &slots[0];
        assert_eq!(slot.slot, "player", "{name} implicit slot id");
        let implicit = definition
            .seats()
            .implicit_encounter()
            .unwrap_or_else(|| panic!("{name} has an implicit encounter"));
        let campaign = definition.campaign();
        let encounter = campaign
            .documents
            .values()
            .find_map(|document| match document {
                Document::Encounter(value) if value.id == implicit => Some(value),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{name} implicit encounter {implicit} missing"));
        let bridge = BridgePresentation::from_loaded(campaign);
        let first = encounter
            .participants
            .first()
            .unwrap_or_else(|| panic!("{name} encounter has participants"));
        let first_side = bridge.combatant(first.placement).1;
        let mut expected: Vec<Ulid> = encounter
            .participants
            .iter()
            .filter(|participant| bridge.combatant(participant.placement).1 == first_side)
            .map(|participant| participant.placement)
            .collect();
        expected.sort();
        let mut controls = slot.controls.clone();
        controls.sort();
        assert_eq!(controls, expected, "{name} implicit seat controls");
    }
}
