//! T196b: a unit test for B-6, the attached registry with no declared
//! operation equals `OperationRegistry::builtins()`.

use super::*;

use std::collections::BTreeMap;

use crpg_game::{compile, SourcePath, ENGINE_VERSION};
use crpg_sim::{
    HandlerBinding, HandlerRefusal, Operation, OperationContext, OperationHandler,
    OperationRegistry, StoreSet, TargetRule, World,
};
use serde_json::json;

/// `campaigns/fixtures/combat_basic`'s documents, included at compile time.
pub(super) fn basic_files() -> BTreeMap<SourcePath, Vec<u8>> {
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

fn refuse_precondition(_world: &World, _operation: &Operation) -> Result<(), HandlerRefusal> {
    Err(HandlerRefusal::Rule("mygame.refused"))
}

fn never_run(
    _context: &mut OperationContext<'_>,
    _operation: &Operation,
) -> Result<(), HandlerRefusal> {
    Ok(())
}

/// B5 and B6 (B-1.6, B-2): `attach` installs the definition's registry with
/// its declared operation and handler once.
#[test]
fn attach_installs_the_definitions_handled_registry() {
    let mut files = basic_files();
    let document = json!({
        "schema": "crpg.actions/1",
        "namespace": "mygame",
        "actions": [],
        "checks": [],
        "operations": [
            {
                "action_id": "mygame.open",
                "target": "required",
                "parameters": []
            }
        ],
        "triggers": []
    });
    files.insert(
        "actions/mygame.json"
            .parse::<SourcePath>()
            .expect("source path"),
        serde_json::to_vec_pretty(&document).expect("json serializes"),
    );
    let definition = compile(&files, ENGINE_VERSION)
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
    assert!(!host.registry.ids().any(|id| id == "mygame.open"));
    host.attach(
        &definition,
        10,
        Bootstrap {
            settings: HostSettings::single_player(),
            handlers: vec![HandlerBinding {
                id: "mygame.open".to_owned(),
                handler: OperationHandler {
                    target: TargetRule::Required,
                    changes: StoreSet::EMPTY,
                    precondition: refuse_precondition,
                    run: never_run,
                },
            }],
        },
    )
    .expect("attaches");
    assert!(host.registry.ids().any(|id| id == "mygame.open"));
}
