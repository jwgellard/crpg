//! T196b: a unit test for B-6, the attached registry with no declared
//! operation equals `OperationRegistry::builtins()`.

use super::*;

use std::collections::BTreeMap;

use crpg_game::{compile, SourcePath, ENGINE_VERSION};
use crpg_sim::OperationRegistry;

/// `campaigns/fixtures/combat_basic`'s documents, included at compile time.
fn basic_files() -> BTreeMap<SourcePath, Vec<u8>> {
    [
        (
            "abilities/strike.json",
            include_str!("../../../../../campaigns/fixtures/combat_basic/abilities/strike.json"),
        ),
        (
            "areas/start/area.json",
            include_str!("../../../../../campaigns/fixtures/combat_basic/areas/start/area.json"),
        ),
        (
            "areas/start/placements.json",
            include_str!(
                "../../../../../campaigns/fixtures/combat_basic/areas/start/placements.json"
            ),
        ),
        (
            "assets/assets.lock",
            include_str!("../../../../../campaigns/fixtures/combat_basic/assets/assets.lock"),
        ),
        (
            "campaign.json",
            include_str!("../../../../../campaigns/fixtures/combat_basic/campaign.json"),
        ),
        (
            "campaign.lock",
            include_str!("../../../../../campaigns/fixtures/combat_basic/campaign.lock"),
        ),
        (
            "creatures/goblin.json",
            include_str!("../../../../../campaigns/fixtures/combat_basic/creatures/goblin.json"),
        ),
        (
            "creatures/hero.json",
            include_str!("../../../../../campaigns/fixtures/combat_basic/creatures/hero.json"),
        ),
        (
            "encounters/first-blood.json",
            include_str!(
                "../../../../../campaigns/fixtures/combat_basic/encounters/first-blood.json"
            ),
        ),
        (
            "locale/en.json",
            include_str!("../../../../../campaigns/fixtures/combat_basic/locale/en.json"),
        ),
        (
            "outcome_tables/roll-under.json",
            include_str!(
                "../../../../../campaigns/fixtures/combat_basic/outcome_tables/roll-under.json"
            ),
        ),
        (
            "rulesets/minimal-d6.json",
            include_str!("../../../../../campaigns/fixtures/combat_basic/rulesets/minimal-d6.json"),
        ),
        (
            "variables/campaign_state.json",
            include_str!(
                "../../../../../campaigns/fixtures/combat_basic/variables/campaign_state.json"
            ),
        ),
        (
            "worlds/world.json",
            include_str!("../../../../../campaigns/fixtures/combat_basic/worlds/world.json"),
        ),
    ]
    .into_iter()
    .map(|(path, text)| {
        (
            path.parse::<SourcePath>().expect("fixture source path"),
            text.as_bytes().to_vec(),
        )
    })
    .collect()
}

/// B6 (B-5): after attaching a definition with no declared operation, the
/// host's registry has `builtins()`'s identity and ids.
#[test]
fn an_attached_registry_without_declared_operations_is_the_builtins() {
    let definition = compile(&basic_files(), ENGINE_VERSION)
        .expect("fixture compiles")
        .definition;
    let mut host = Host::new(
        7,
        HostConfig {
            protocol: ProtocolSelection::V2,
            incarnation: 1,
        },
        0,
    )
    .expect("new");
    host.attach(
        &definition,
        10,
        Bootstrap {
            settings: HostSettings::single_player(),
            handlers: Vec::new(),
        },
    )
    .expect("attaches");
    let builtins = OperationRegistry::builtins();
    assert_eq!(host.registry.identity(), builtins.identity());
    let ids: Vec<&str> = host.registry.ids().collect();
    let expected: Vec<&str> = builtins.ids().collect();
    assert_eq!(ids, expected);
}
