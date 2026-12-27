//! The framed authoritative-content digest (ADR-0039 A3.1; T193 B-7).

use std::collections::BTreeMap;

use crpg_data::{asset_digest, Digest, Document, SourcePath};

/// Prefix of every framed authoritative-content digest (ADR-0039 A3.1).
///
/// Durable once F0l saves it: changing the tag or the framing invalidates
/// saves and needs a version bump and a reviewed re-baseline.
pub const CONTENT_DIGEST_TAG: &[u8] = b"crpg.content-digest/1\n";

/// Whether `document`'s raw input bytes are part of the digest.
///
/// One exhaustive `match` over all 23 variants, with no `_` arm: a new
/// variant must be decided explicitly.
fn in_content_digest(document: &Document) -> bool {
    match document {
        Document::Campaign(_)
        | Document::World(_)
        | Document::Area(_)
        | Document::Creature(_)
        | Document::Item(_)
        | Document::Prop(_)
        | Document::Dialogue(_)
        | Document::Quest(_)
        | Document::Faction(_)
        | Document::Graph(_)
        | Document::Ruleset(_)
        | Document::Ability(_)
        | Document::OutcomeTable(_)
        | Document::Encounter(_)
        | Document::Effect(_)
        | Document::Placements(_)
        | Document::Triggers(_)
        | Document::Variables(_)
        | Document::Actions(_) => true,
        Document::Locale(_)
        | Document::AssetsLock(_)
        | Document::Ui(_)
        | Document::CampaignLock(_) => false,
    }
}

/// The framed authoritative-content digest of `documents` and their raw
/// input bytes in `files` (B-7).
///
/// Frames [`CONTENT_DIGEST_TAG`], then per included document in ascending
/// `SourcePath` order the path length (`u64` little-endian), the path bytes,
/// the content length (`u64` little-endian) and the raw input bytes.
pub(crate) fn content_digest(
    files: &BTreeMap<SourcePath, Vec<u8>>,
    documents: &BTreeMap<SourcePath, Document>,
) -> Digest {
    let mut framed: Vec<u8> = Vec::new();
    framed.extend_from_slice(CONTENT_DIGEST_TAG);
    for (path, document) in documents {
        if !in_content_digest(document) {
            continue;
        }
        let path_bytes = path.as_str().as_bytes();
        let bytes = &files[path];
        framed.extend_from_slice(&(path_bytes.len() as u64).to_le_bytes());
        framed.extend_from_slice(path_bytes);
        framed.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
        framed.extend_from_slice(bytes);
    }
    asset_digest(&framed)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use crpg_core::Ulid;
    use crpg_data::{
        read_document, ActionsDocument, Dialogue, Document, Effect, EffectAimWire, EventGraph,
        Faction, Item, PolicyWire, Prop, Trigger, UiDocument,
    };

    use super::in_content_digest;

    fn read(bytes: &[u8]) -> Document {
        read_document(bytes).expect("fixture document reads")
    }

    const BASIC_CAMPAIGN: &[u8] = include_bytes!("../tests/fixtures/basic/campaign.json");
    const BASIC_WORLD: &[u8] = include_bytes!("../tests/fixtures/basic/worlds/world.json");
    const BASIC_AREA: &[u8] = include_bytes!("../tests/fixtures/basic/areas/start/area.json");
    const BASIC_CREATURE: &[u8] = include_bytes!("../tests/fixtures/basic/creatures/hero.json");
    const BASIC_RULESET: &[u8] = include_bytes!("../tests/fixtures/basic/rulesets/minimal-d6.json");
    const BASIC_ABILITY: &[u8] = include_bytes!("../tests/fixtures/basic/abilities/strike.json");
    const BASIC_OUTCOME: &[u8] =
        include_bytes!("../tests/fixtures/basic/outcome_tables/roll-under.json");
    const BASIC_ENCOUNTER: &[u8] =
        include_bytes!("../tests/fixtures/basic/encounters/first-blood.json");
    const BASIC_PLACEMENTS: &[u8] =
        include_bytes!("../tests/fixtures/basic/areas/start/placements.json");
    const BASIC_LOCALE: &[u8] = include_bytes!("../tests/fixtures/basic/locale/en.json");
    const BASIC_VARIABLES: &[u8] =
        include_bytes!("../tests/fixtures/basic/variables/campaign_state.json");
    const BASIC_CAMPAIGN_LOCK: &[u8] = include_bytes!("../tests/fixtures/basic/campaign.lock");
    const BASIC_ASSETS_LOCK: &[u8] = include_bytes!("../tests/fixtures/basic/assets/assets.lock");
    const PAGES_TRIGGERS: &[u8] =
        include_bytes!("../tests/fixtures/pages/areas/start/triggers.json");
    const PAGES_QUEST: &[u8] = include_bytes!("../tests/fixtures/pages/quests/main.json");

    #[test]
    fn every_authoritative_kind_is_hashed() {
        let id = Ulid::from_u128(1);
        let empty = String::new();
        let graph = EventGraph {
            id,
            slug: empty.clone(),
            name: empty.clone(),
            note: None,
            entry: Trigger::AreaEnter,
            start: id,
            nodes: Vec::new(),
            edges: Vec::new(),
            locals: Vec::new(),
        };
        let docs: [(&str, Document); 23] = [
            ("Campaign", read(BASIC_CAMPAIGN)),
            ("World", read(BASIC_WORLD)),
            ("Area", read(BASIC_AREA)),
            ("Creature", read(BASIC_CREATURE)),
            (
                "Item",
                Document::Item(Item {
                    id,
                    slug: empty.clone(),
                    name: empty.clone(),
                    note: None,
                    stats: BTreeMap::new(),
                    tags: Vec::new(),
                    model: None,
                    equip: None,
                }),
            ),
            (
                "Prop",
                Document::Prop(Prop {
                    id,
                    slug: empty.clone(),
                    name: empty.clone(),
                    note: None,
                    tags: Vec::new(),
                    model: None,
                }),
            ),
            (
                "Dialogue",
                Document::Dialogue(Dialogue {
                    id,
                    slug: empty.clone(),
                    name: empty.clone(),
                    note: None,
                    entry: id,
                    nodes: Vec::new(),
                }),
            ),
            ("Quest", read(PAGES_QUEST)),
            (
                "Faction",
                Document::Faction(Faction {
                    id,
                    slug: empty.clone(),
                    name: empty.clone(),
                    note: None,
                    relations: Vec::new(),
                }),
            ),
            ("Graph", Document::Graph(graph)),
            ("Ruleset", read(BASIC_RULESET)),
            ("Ability", read(BASIC_ABILITY)),
            ("OutcomeTable", read(BASIC_OUTCOME)),
            ("Encounter", read(BASIC_ENCOUNTER)),
            (
                "Effect",
                Document::Effect(Effect {
                    id,
                    slug: empty.clone(),
                    name: empty.clone(),
                    note: None,
                    aim: EffectAimWire::Slf,
                    mod_type: empty.clone(),
                    policy: PolicyWire::StackAll,
                    modifiers: Vec::new(),
                    duration_rounds: 1,
                    grants: None,
                    lifetime: None,
                }),
            ),
            ("Placements", read(BASIC_PLACEMENTS)),
            ("Triggers", read(PAGES_TRIGGERS)),
            ("Locale", read(BASIC_LOCALE)),
            ("Variables", read(BASIC_VARIABLES)),
            ("CampaignLock", read(BASIC_CAMPAIGN_LOCK)),
            ("AssetsLock", read(BASIC_ASSETS_LOCK)),
            (
                "Ui",
                Document::Ui(UiDocument {
                    ruleset: id,
                    stats: None,
                    pools: None,
                    abilities: None,
                    effects: None,
                    outcomes: None,
                    screens: None,
                    note: None,
                }),
            ),
            (
                "Actions",
                Document::Actions(ActionsDocument {
                    note: None,
                    namespace: "fixture".to_owned(),
                    actions: Vec::new(),
                    checks: Vec::new(),
                    operations: Vec::new(),
                    triggers: Vec::new(),
                }),
            ),
        ];
        let mut excluded: Vec<&str> = docs
            .iter()
            .filter(|(_, document)| !in_content_digest(document))
            .map(|(name, _)| *name)
            .collect();
        excluded.sort_unstable();
        assert_eq!(docs.len(), 23);
        assert_eq!(excluded, ["AssetsLock", "CampaignLock", "Locale", "Ui"]);
    }
}
