//! One lookup over the compiled campaign's documents (ADR-0039 F3, T171b1a).

use std::collections::{BTreeMap, BTreeSet};

use crpg_core::Ulid;
use crpg_data::{
    ChoiceWire, CreationStepWire, CreationWire, Creature, Document, Effect, GrantWire, Item,
    OptionWire, PremadeWire, ProgressionWire, RestId, RestKindWire, Ruleset,
};

/// The ruleset, item, effect and creature documents of a campaign, each
/// looked up by its own id (Reading 1).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RulesCatalog {
    rulesets: BTreeMap<Ulid, Ruleset>,
    items: BTreeMap<Ulid, Item>,
    effects: BTreeMap<Ulid, Effect>,
    creatures: BTreeMap<Ulid, Creature>,
}

impl RulesCatalog {
    /// The catalog with no documents.
    pub const fn empty() -> Self {
        Self {
            rulesets: BTreeMap::new(),
            items: BTreeMap::new(),
            effects: BTreeMap::new(),
            creatures: BTreeMap::new(),
        }
    }

    /// First document per id wins; other kinds are ignored.
    pub fn from_documents<'a>(documents: impl IntoIterator<Item = &'a Document>) -> Self {
        let mut catalog = Self::empty();
        for document in documents {
            match document {
                Document::Ruleset(ruleset) => {
                    catalog
                        .rulesets
                        .entry(ruleset.id)
                        .or_insert_with(|| (**ruleset).clone());
                }
                Document::Item(item) => {
                    catalog.items.entry(item.id).or_insert_with(|| item.clone());
                }
                Document::Effect(effect) => {
                    catalog
                        .effects
                        .entry(effect.id)
                        .or_insert_with(|| effect.clone());
                }
                Document::Creature(creature) => {
                    catalog
                        .creatures
                        .entry(creature.id)
                        .or_insert_with(|| creature.clone());
                }
                _ => {}
            }
        }
        catalog
    }

    /// The ruleset with `id`, if present.
    pub fn ruleset(&self, id: Ulid) -> Option<&Ruleset> {
        self.rulesets.get(&id)
    }

    /// The item prefab with `id`, if present.
    pub fn item(&self, id: Ulid) -> Option<&Item> {
        self.items.get(&id)
    }

    /// The effect with `id`, if present.
    pub fn effect(&self, id: Ulid) -> Option<&Effect> {
        self.effects.get(&id)
    }

    /// The creature prefab with `id`, if present.
    pub fn creature(&self, id: Ulid) -> Option<&Creature> {
        self.creatures.get(&id)
    }

    /// The rest kind `rest` declared by `ruleset`, if present.
    pub fn rest(&self, ruleset: Ulid, rest: RestId) -> Option<&RestKindWire> {
        self.ruleset(ruleset)?
            .rests
            .as_ref()?
            .iter()
            .find(|kind| kind.id == rest)
    }

    /// The option `id` declared by `ruleset`, if present.
    pub fn option(&self, ruleset: Ulid, id: &str) -> Option<&OptionWire> {
        self.ruleset(ruleset)?
            .options
            .as_ref()?
            .iter()
            .find(|option| option.id == id)
    }

    /// The choice `id` declared by `ruleset`, if present.
    pub fn choice(&self, ruleset: Ulid, id: &str) -> Option<&ChoiceWire> {
        self.ruleset(ruleset)?
            .choices
            .as_ref()?
            .iter()
            .find(|choice| choice.id == id)
    }

    /// The progression `id` declared by `ruleset`, if present.
    pub fn progression(&self, ruleset: Ulid, id: &str) -> Option<&ProgressionWire> {
        self.ruleset(ruleset)?
            .progressions
            .as_ref()?
            .iter()
            .find(|progression| progression.id == id)
    }

    /// The creation block of `ruleset`, if present.
    pub fn creation(&self, ruleset: Ulid) -> Option<&CreationWire> {
        self.ruleset(ruleset)?.creation.as_ref()
    }

    /// The pre-made for `creature` declared by `ruleset`, if present.
    pub fn premade(&self, ruleset: Ulid, creature: Ulid) -> Option<&PremadeWire> {
        self.ruleset(ruleset)?
            .creation
            .as_ref()?
            .premades
            .as_ref()?
            .iter()
            .find(|premade| premade.creature == creature)
    }
}

/// Abilities an `ability` grant of `ruleset` names (Reading 9), ascending.
pub fn granted_only_abilities(ruleset: &Ruleset) -> BTreeSet<Ulid> {
    let mut abilities = BTreeSet::new();
    let mut collect = |list: &[GrantWire]| {
        for grant in list {
            if let GrantWire::Ability(id) = grant {
                abilities.insert(*id);
            }
        }
    };
    for option in ruleset.options.iter().flatten() {
        collect(&option.grants);
    }
    for progression in ruleset.progressions.iter().flatten() {
        for level in &progression.levels {
            collect(&level.grants);
        }
    }
    if let Some(creation) = &ruleset.creation {
        for step in &creation.steps {
            if let CreationStepWire::Grant(list) = step {
                collect(list);
            }
        }
    }
    abilities
}
