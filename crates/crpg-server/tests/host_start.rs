//! T196c contract tests: `Host::start`, the opening rule, seat members,
//! `SeatGrant`, `Host::{seat_grants, placements, area}` (tasks/T196.md C1–C12).

#[path = "support/definition.rs"]
mod definition;

use crpg_core::{EntityId, Fx16_16, Ulid};
use crpg_game::{compile, CompileError, DiagnosticCode, SourcePath, ENGINE_VERSION};
use crpg_server::host::{
    Bootstrap, BootstrapError, ControlGrant, DisclosureGrants, EntityDisclosure, EntityFactGrant,
    FactGrants, Host, HostError, HostSettings, SeatGrant,
};
use crpg_sim::{history_hash, EncounterMode, HistoryWorld, NavRevision, RegistryError};
use definition::{adventure, basic, def, ent, mp, u, walk, with, Files, CFG, D, E, F, J, N, Q};
use serde_json::{json, Value};

// ---------------------------------------------------------------------------
// Campaign editing helpers.
// ---------------------------------------------------------------------------

fn path(text: &str) -> SourcePath {
    text.parse().expect("campaign source path")
}

fn campaign_json(files: &Files) -> Value {
    serde_json::from_slice(&files[&path("campaign.json")]).expect("campaign is JSON")
}

fn with_players(mut files: Files, players: Value) -> Files {
    let mut campaign = campaign_json(&files);
    campaign["players"] = players;
    with(&mut files, "campaign.json", campaign);
    files
}

fn with_entry(mut files: Files, area: Ulid, spawn: Ulid) -> Files {
    let mut campaign = campaign_json(&files);
    campaign["entry"]["area"] = json!(area.to_string());
    campaign["entry"]["spawn"] = json!(spawn.to_string());
    with(&mut files, "campaign.json", campaign);
    files
}

fn add_locale(files: &mut Files, key: &str, text: &str) {
    let path = path("locale/en.json");
    let mut locale: Value = serde_json::from_slice(&files[&path]).expect("locale is JSON");
    locale["strings"]
        .as_object_mut()
        .expect("locale strings object")
        .insert(key.to_owned(), json!(text));
    with(files, "locale/en.json", locale);
}

fn area_json(id: Ulid, slug: &str, name: &str) -> Value {
    json!({
        "ambience": null,
        "bounds": {"max": [65536, 65536, 65536], "min": [0, 0, 0]},
        "id": id.to_string(),
        "name": name,
        "neighbours": [],
        "schema": "crpg.area/1",
        "slug": slug
    })
}

fn placement_json(id: Ulid, slug: &str, name: &str, prefab: Ulid, position: [i32; 3]) -> Value {
    json!({
        "id": id.to_string(),
        "name": name,
        "overrides": {},
        "prefab": prefab.to_string(),
        "slug": slug,
        "transform": {
            "position": position,
            "rotation": [0, 0, 0],
            "scale": [65536, 65536, 65536]
        }
    })
}

fn placements_json(files: &Files) -> Value {
    serde_json::from_slice(&files[&path("areas/start/placements.json")])
        .expect("placements are JSON")
}

fn add_second_area(files: &mut Files, area: Ulid, placement: Ulid, slug: &str, name: &str) {
    with(
        files,
        &format!("areas/{slug}/area.json"),
        area_json(area, slug, name),
    );
    add_locale(files, name, "Second");
    let placements = json!({
        "area": area.to_string(),
        "placements": [placement_json(
            placement,
            "second-hero",
            "fixture.hero-spawn",
            u(16),
            [0, 0, 0]
        )],
        "schema": "crpg.placements/1"
    });
    with(files, &format!("areas/{slug}/placements.json"), placements);
}

fn add_world_area(files: &mut Files, area: Ulid) {
    let path = path("worlds/world.json");
    let mut world: Value = serde_json::from_slice(&files[&path]).expect("world is JSON");
    world["areas"]
        .as_array_mut()
        .expect("world areas list")
        .push(json!(area.to_string()));
    with(files, "worlds/world.json", world);
}

fn encounter_json(files: &Files, key: &str) -> Value {
    serde_json::from_slice(&files[&path(key)]).expect("encounter is JSON")
}

fn remove_encounters(files: &mut Files) {
    files.retain(|path, _| !path.as_str().starts_with("encounters/"));
}

fn add_second_ruleset(files: &mut Files) {
    let mut ruleset = serde_json::from_slice::<Value>(&files[&path("rulesets/minimal-d6.json")])
        .expect("ruleset is JSON");
    ruleset["id"] = json!(u(61).to_string());
    ruleset["slug"] = json!("second");
    ruleset["name"] = json!("fixture.second");
    ruleset["package"] = json!("second");
    with(files, "rulesets/z.json", ruleset);
    add_locale(files, "fixture.second", "Second");
}

fn invert_d_bounds(files: &mut Files) {
    let path = path("areas/start/area.json");
    let mut area: Value = serde_json::from_slice(&files[&path]).expect("area is JSON");
    area["bounds"]["min"][0] = json!(65536);
    area["bounds"]["max"][0] = json!(0);
    with(files, "areas/start/area.json", area);
}

/// `BASIC` plus `actions/mygame.json` declaring `mygame.open` with no
/// handler (T196b B4's campaign).
fn open_declaration_files() -> Files {
    let mut files = basic();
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
    with(&mut files, "actions/mygame.json", document);
    files
}

/// C6's two-ruleset campaign: no encounters, players `p` controlling `E`, and
/// a second ruleset `u(61)`.
fn two_ruleset_files() -> Files {
    let mut files = basic();
    remove_encounters(&mut files);
    let mut files = with_players(files, json!([{"slot": "p", "controls": [E.to_string()]}]));
    add_second_ruleset(&mut files);
    files
}

/// `BASIC` with a second ability `u(1)` whose ruleset lists both abilities in
/// descending id order (`[u(19), u(1)]`).
fn descending_ability_files() -> Files {
    let mut files = basic();
    let mut ability: Value =
        serde_json::from_slice(&files[&path("abilities/strike.json")]).expect("ability is JSON");
    ability["id"] = json!(u(1).to_string());
    ability["slug"] = json!("second-ability");
    ability["name"] = json!("fixture.second-ability");
    with(&mut files, "abilities/second-ability.json", ability);
    add_locale(&mut files, "fixture.second-ability", "Second Ability");
    let mut ruleset: Value =
        serde_json::from_slice(&files[&path("rulesets/minimal-d6.json")]).expect("ruleset is JSON");
    ruleset["abilities"] = json!([u(19).to_string(), u(1).to_string()]);
    with(&mut files, "rulesets/minimal-d6.json", ruleset);
    files
}

/// `BASIC` with a third creature placement `u(62)` in `D` and one seat whose
/// controls are authored in descending placement id order (`u(62), F, E`).
fn descended_controls_files() -> Files {
    let mut files = basic();
    let mut placements = placements_json(&files);
    placements["placements"]
        .as_array_mut()
        .expect("placements list")
        .push(placement_json(
            u(62),
            "third",
            "fixture.hero-spawn",
            u(16),
            [32_768, 0, 32_768],
        ));
    with(&mut files, "areas/start/placements.json", placements);
    with_players(
        files,
        json!([{
            "slot": "p",
            "controls": [u(62).to_string(), F.to_string(), E.to_string()]
        }]),
    )
}

// ---------------------------------------------------------------------------
// Grant and oracle helpers.
// ---------------------------------------------------------------------------

fn all_flags(entity: EntityId) -> EntityDisclosure {
    EntityDisclosure {
        entity,
        present: true,
        health: true,
        spawn: true,
        despawn: true,
        died: true,
        action_actor: true,
        action_target: true,
        action_outcome: true,
        action_damage: true,
        turn_start: true,
    }
}

fn expected_grant(
    slot: &str,
    actors: Vec<EntityId>,
    entities: Vec<EntityId>,
    abilities: Vec<Ulid>,
    encounters: Vec<Ulid>,
) -> SeatGrant {
    SeatGrant {
        slot: slot.to_owned(),
        control: ControlGrant {
            actors: actors.clone(),
        },
        disclosure: DisclosureGrants {
            entities: entities.into_iter().map(all_flags).collect(),
            abilities,
            encounters,
            turn_round: true,
            encounter_end: true,
            turn_state: true,
        },
        facts: FactGrants {
            entities: actors
                .into_iter()
                .map(|entity| EntityFactGrant {
                    entity,
                    pools: true,
                    effects: false,
                    stats: false,
                    tags: false,
                })
                .collect(),
            ..FactGrants::default()
        },
    }
}

/// The `authority_hash` a `Host::start` history has after acknowledging and
/// binding the revision the host bound.
fn oracle_hash(mut history: HistoryWorld, nav: Option<NavRevision>) -> [u8; 32] {
    history
        .acknowledge(history.last_sequence())
        .expect("acknowledges its own range");
    if let Some(revision) = nav {
        history.bind_nav(revision).expect("binds the revision");
    }
    history_hash(&history)
}

fn raw(x: i32, y: i32, z: i32) -> [Fx16_16; 3] {
    [
        Fx16_16::from_raw(x),
        Fx16_16::from_raw(y),
        Fx16_16::from_raw(z),
    ]
}

// ---------------------------------------------------------------------------
// C1–C12.
// ---------------------------------------------------------------------------

/// C1 (C-2, C-3, C-5): `start` opens the start encounter in the entry area.
#[test]
fn start_opens_the_start_encounter() {
    let definition = def(&basic());
    let host = Host::start(&definition, 7, CFG, 0, mp()).expect("starts");
    assert_eq!(host.area(), Some(D));
    let placed: Vec<Ulid> = host.placements().into_iter().map(|(_, p)| p).collect();
    assert_eq!(placed.len(), 2);
    assert!(placed.contains(&E));
    assert!(placed.contains(&F));
    assert!(host.is_attached());
    assert_eq!(host.paused(), None);

    let twin = Host::start(&definition, 7, CFG, 0, mp()).expect("starts");
    assert_eq!(host.authority_hash(), twin.authority_hash());
    let other = Host::start(&definition, 8, CFG, 0, mp()).expect("starts");
    assert_ne!(host.authority_hash(), other.authority_hash());
}

/// C2 (C-3): an `engage`-absent opening uses `bootstrap.settings.initial_mode`.
#[test]
fn start_mode_follows_initial_mode() {
    let definition = def(&walk());
    let bootstrap = Bootstrap {
        settings: HostSettings {
            initial_mode: EncounterMode::RealTime,
            ..HostSettings::multiplayer()
        },
        handlers: Vec::new(),
    };
    let host = Host::start(&definition, 7, CFG, 0, bootstrap).expect("starts");
    let orders = host.awaiting_orders();
    assert_eq!(orders.len(), 3);
    for placement in [E, Q, F] {
        assert!(orders.contains(&ent(&host, placement)));
    }
}

/// C3 (C-3, Decision 2 B): an `engage`-only entry area starts in real time
/// and the fight begins when a hero comes within range.
#[test]
fn engage_only_entry_area() {
    let definition = def(&adventure());
    let mut host = Host::start(&definition, 7, CFG, 0, mp()).expect("starts");
    assert_eq!(host.area(), Some(D));
    let placed: Vec<Ulid> = host.placements().into_iter().map(|(_, p)| p).collect();
    for placement in [E, Q, F] {
        assert!(placed.contains(&placement));
    }
    let orders = host.awaiting_orders();
    assert_eq!(orders.len(), 3);
    for placement in [E, Q, F] {
        assert!(orders.contains(&ent(&host, placement)));
    }
    assert!(!host.engaged());

    // Raw (9, 0, 6): 3 m from F, whose transform is raw (12, 0, 6).
    host.move_to(ent(&host, E), raw(589_824, 0, 393_216))
        .expect("the hero walks");
    let head = ent(&host, F);
    let mut turned = false;
    for step in 1..=200u64 {
        host.advance(step * 100).expect("advances");
        if host.awaiting_orders() == vec![head] {
            turned = true;
            break;
        }
    }
    assert!(turned, "within 200 steps the turn-based head is the goblin");
    assert_eq!(host.awaiting_orders(), vec![head]);
}

/// C-3: an entry area whose only encounter has an empty `engage` list
/// (`Some(0)`) starts no encounter; every seat member becomes a record.
#[test]
fn engage_count_zero_starts_nothing() {
    let mut files = adventure();
    let mut encounter = encounter_json(&files, "encounters/first-blood.json");
    encounter["engage"] = json!([]);
    with(&mut files, "encounters/first-blood.json", encounter);

    let definition = def(&files);
    let host = Host::start(&definition, 7, CFG, 0, mp()).expect("starts");
    assert_eq!(host.area(), Some(D));
    assert!(host.awaiting_orders().is_empty());
    let placed: Vec<Ulid> = host.placements().into_iter().map(|(_, p)| p).collect();
    assert_eq!(placed, vec![E, Q]);

    let mut oracle = HistoryWorld::new_in_area(7, D);
    let e = definition.creature_spec(E, J).expect("E under J");
    let q = definition.creature_spec(Q, J).expect("Q under J");
    oracle.register_creature(&e).expect("registers E");
    oracle.register_creature(&q).expect("registers Q");
    assert_eq!(
        host.authority_hash(),
        oracle_hash(oracle, host.nav_revision())
    );
    let grants = host.seat_grants();
    assert_eq!(grants.len(), 1);
    assert_eq!(grants[0].disclosure.abilities, Vec::<Ulid>::new());
    assert_eq!(grants[0].disclosure.encounters, Vec::<Ulid>::new());
}

/// C-3: an `engage`-absent start encounter opens even when an `engage`-only
/// encounter with a lower id and an earlier document key exists in the same
/// area.
#[test]
fn start_encounter_beats_a_lower_id_engage_only_encounter() {
    let mut files = adventure();
    let mut start = encounter_json(&files, "encounters/first-blood.json");
    start["id"] = json!(u(60).to_string());
    start["slug"] = json!("z-engage-start");
    start["name"] = json!("fixture.z-engage-start");
    start
        .as_object_mut()
        .expect("encounter object")
        .remove("engage");
    with(&mut files, "encounters/z-engage-start.json", start);
    add_locale(&mut files, "fixture.z-engage-start", "Z Engage Start");

    let definition = def(&files);
    let host = Host::start(&definition, 7, CFG, 0, mp()).expect("starts");
    assert_eq!(host.awaiting_orders(), vec![ent(&host, F)]);
    assert_eq!(host.seat_grants()[0].disclosure.encounters, vec![u(60)]);

    let tables = definition.spec_tables();
    let spec = tables.encounter(u(60)).expect("start encounter");
    let mut expected = HistoryWorld::new_in_area(7, D);
    expected
        .start_encounter_in_mode(&spec, EncounterMode::TurnBased)
        .expect("starts u(60)");
    assert_eq!(
        host.authority_hash(),
        oracle_hash(expected, host.nav_revision())
    );

    let spec = tables.encounter(N).expect("engage-only encounter");
    let mut not_started = HistoryWorld::new_in_area(7, D);
    not_started
        .start_encounter_in_mode(&spec, EncounterMode::RealTime)
        .expect("starts N in real time");
    assert_ne!(
        host.authority_hash(),
        oracle_hash(not_started, host.nav_revision())
    );
}

/// C-3: with two `engage`-only encounters and no start encounter, the first
/// in document key order opens (even though its id is the higher one).
#[test]
fn first_engage_only_encounter_in_key_order_opens() {
    let mut files = adventure();
    let mut first = encounter_json(&files, "encounters/first-blood.json");
    first["id"] = json!(u(60).to_string());
    first["slug"] = json!("a-engage");
    first["name"] = json!("fixture.a-engage");
    with(&mut files, "encounters/a-engage.json", first);
    add_locale(&mut files, "fixture.a-engage", "A Engage");

    let definition = def(&files);
    let host = Host::start(&definition, 7, CFG, 0, mp()).expect("starts");
    assert!(!host.engaged());
    assert_eq!(host.seat_grants()[0].disclosure.encounters, vec![u(60)]);
    let orders = host.awaiting_orders();
    assert_eq!(orders.len(), 3);
    for placement in [E, Q, F] {
        assert!(orders.contains(&ent(&host, placement)));
    }

    let tables = definition.spec_tables();
    let spec = tables
        .encounter(u(60))
        .expect("first engage-only encounter");
    let mut expected = HistoryWorld::new_in_area(7, D);
    expected
        .start_encounter_in_mode(&spec, EncounterMode::RealTime)
        .expect("starts u(60)");
    assert_eq!(
        host.authority_hash(),
        oracle_hash(expected, host.nav_revision())
    );

    let spec = tables.encounter(N).expect("second engage-only encounter");
    let mut not_started = HistoryWorld::new_in_area(7, D);
    not_started
        .start_encounter_in_mode(&spec, EncounterMode::RealTime)
        .expect("starts N in real time");
    assert_ne!(
        host.authority_hash(),
        oracle_hash(not_started, host.nav_revision())
    );
}

/// C4 (C-3): with two start encounters the first in document key order starts
/// and the other does not.
#[test]
fn several_start_encounters_start_the_first() {
    let mut files = basic();
    add_second_area(&mut files, u(62), u(63), "elsewhere", "fixture.elsewhere");

    let mut a_second = encounter_json(&files, "encounters/first-blood.json");
    a_second["id"] = json!(u(60).to_string());
    a_second["slug"] = json!("a-second");
    a_second["name"] = json!("fixture.a-second");
    a_second
        .as_object_mut()
        .expect("encounter object")
        .remove("engage");
    with(&mut files, "encounters/a-second.json", a_second);
    add_locale(&mut files, "fixture.a-second", "A Second");

    let mut z_elsewhere = encounter_json(&files, "encounters/first-blood.json");
    z_elsewhere["id"] = json!(u(64).to_string());
    z_elsewhere["slug"] = json!("z-elsewhere");
    z_elsewhere["name"] = json!("fixture.z-elsewhere");
    z_elsewhere["participants"] = json!([{"initiative": 10, "placement": u(63).to_string()}]);
    with(&mut files, "encounters/z-elsewhere.json", z_elsewhere);
    add_locale(&mut files, "fixture.z-elsewhere", "Z Elsewhere");

    let definition = def(&files);
    let host = Host::start(&definition, 7, CFG, 0, mp()).expect("starts");
    let placed: Vec<Ulid> = host.placements().into_iter().map(|(_, p)| p).collect();
    assert_eq!(placed.len(), 2);
    assert!(placed.contains(&E));
    assert!(placed.contains(&F));

    let tables = definition.spec_tables();
    let spec = tables.encounter(u(60)).expect("a-second spec");
    let mut expected = HistoryWorld::new_in_area(7, D);
    expected
        .start_encounter_in_mode(&spec, EncounterMode::TurnBased)
        .expect("starts a-second");
    assert_eq!(
        host.authority_hash(),
        oracle_hash(expected, host.nav_revision())
    );

    let spec = tables.encounter(N).expect("first-blood spec");
    let mut not_started = HistoryWorld::new_in_area(7, D);
    not_started
        .start_encounter_in_mode(&spec, EncounterMode::TurnBased)
        .expect("starts first-blood");
    assert_ne!(
        host.authority_hash(),
        oracle_hash(not_started, host.nav_revision())
    );
}

/// C5 (C-4): a seat member outside the opening becomes a creature record.
#[test]
fn seat_members_outside_the_opening_become_records() {
    let mut files = basic();
    let mut placements = placements_json(&files);
    placements["placements"]
        .as_array_mut()
        .expect("placements list")
        .push(placement_json(
            u(62),
            "third",
            "fixture.hero-spawn",
            u(16),
            [32_768, 0, 32_768],
        ));
    with(&mut files, "areas/start/placements.json", placements);
    let files = with_players(
        files,
        json!([{"slot": "p", "controls": [E.to_string(), u(62).to_string()]}]),
    );
    let definition = def(&files);
    let host = Host::start(&definition, 7, CFG, 0, mp()).expect("starts");

    let placed = host.placements();
    assert_eq!(placed.len(), 3);
    let by_placement: Vec<Ulid> = placed.iter().map(|(_, placement)| *placement).collect();
    for placement in [E, F, u(62)] {
        assert!(by_placement.contains(&placement));
    }
    let mut entities: Vec<EntityId> = placed.iter().map(|(entity, _)| *entity).collect();
    let total = entities.len();
    entities.sort_unstable();
    entities.dedup();
    assert_eq!(entities.len(), total, "no entity appears twice");
    let mut placements_sorted = by_placement.clone();
    placements_sorted.sort_unstable();
    placements_sorted.dedup();
    assert_eq!(placements_sorted.len(), total, "no placement appears twice");

    // The oracle starts N and registers u(62) as a record under J: the hash
    // equality pins E as a combatant and u(62) as a creature record.
    let tables = definition.spec_tables();
    let spec = tables.encounter(N).expect("encounter N");
    let mut oracle = HistoryWorld::new_in_area(7, D);
    oracle
        .start_encounter_in_mode(&spec, EncounterMode::TurnBased)
        .expect("starts N");
    let third = definition.creature_spec(u(62), J).expect("u(62) under J");
    oracle.register_creature(&third).expect("registers u(62)");
    assert_eq!(
        host.authority_hash(),
        oracle_hash(oracle, host.nav_revision())
    );
}

/// C6 (C-4, AT23): with no opening, the sole ruleset records seat members;
/// two rulesets leave no record ruleset.
#[test]
fn no_entry_encounter_uses_the_sole_ruleset() {
    let mut files = basic();
    remove_encounters(&mut files);
    let files = with_players(files, json!([{"slot": "p", "controls": [E.to_string()]}]));
    let definition = def(&files);
    let host = Host::start(&definition, 7, CFG, 0, mp()).expect("starts");
    assert_eq!(host.awaiting_orders(), Vec::new());
    let placed = host.placements();
    assert_eq!(placed.len(), 1);
    assert_eq!(placed[0].1, E);

    let spec = definition.creature_spec(E, J).expect("E under J");
    let mut oracle = HistoryWorld::new_in_area(7, D);
    oracle.register_creature(&spec).expect("registers E");
    assert_eq!(
        host.authority_hash(),
        oracle_hash(oracle, host.nav_revision())
    );

    let mut second = files;
    add_second_ruleset(&mut second);
    let second_def = def(&second);
    let error = Host::start(&second_def, 7, CFG, 0, mp()).expect_err("no record ruleset");
    assert_eq!(error, BootstrapError::RecordRuleset { placement: E });
}

/// C7 (AT30, C-2): two entries differing only in `entry` start in two areas.
#[test]
fn two_entries_start_in_two_areas() {
    let two_areas = || {
        let mut files = basic();
        add_second_area(&mut files, u(48), u(49), "second", "fixture.second");
        add_world_area(&mut files, u(48));
        with_players(
            files,
            json!([{"slot": "p", "controls": [E.to_string(), u(49).to_string()]}]),
        )
    };
    let first_def = def(&with_entry(two_areas(), D, E));
    let second_def = def(&with_entry(two_areas(), u(48), u(49)));
    let first = Host::start(&first_def, 7, CFG, 0, mp()).expect("starts in D");
    let second = Host::start(&second_def, 7, CFG, 0, mp()).expect("starts in u(48)");

    assert_eq!(first.area(), Some(D));
    assert_eq!(second.area(), Some(u(48)));
    let first_placements: Vec<Ulid> = first.placements().into_iter().map(|(_, p)| p).collect();
    let second_placements: Vec<Ulid> = second.placements().into_iter().map(|(_, p)| p).collect();
    assert!(first_placements.contains(&E));
    assert!(!first_placements.contains(&u(49)));
    assert!(second_placements.contains(&u(49)));
    assert!(!second_placements.contains(&E));
    assert_ne!(first.authority_hash(), second.authority_hash());
}

/// C8 (C-6, AT23): the implicit seat plan's grants are today's embedded shape.
#[test]
fn implicit_seat_is_todays_grant() {
    let definition = def(&basic());
    let host = Host::start(&definition, 7, CFG, 0, mp()).expect("starts");
    let e = ent(&host, E);
    let f = ent(&host, F);
    let mut entities = vec![e, f];
    entities.sort_unstable();
    assert_eq!(
        host.seat_grants(),
        &[expected_grant(
            "player",
            vec![e],
            entities,
            vec![u(19)],
            vec![N],
        )]
    );

    let adventure_def = def(&adventure());
    let adv = Host::start(&adventure_def, 7, CFG, 0, mp()).expect("starts");
    let ae = ent(&adv, E);
    let aq = ent(&adv, Q);
    let af = ent(&adv, F);
    let mut adv_entities = vec![ae, aq, af];
    adv_entities.sort_unstable();
    let mut adv_actors = vec![ae, aq];
    adv_actors.sort_unstable();
    assert_eq!(
        adv.seat_grants(),
        &[expected_grant(
            "player",
            adv_actors,
            adv_entities,
            vec![u(19)],
            vec![N],
        )]
    );
}

/// C-6: `SeatGrant.abilities` is ascending with no duplicate whatever order
/// the ruleset lists its abilities in.
#[test]
fn grant_abilities_ascend_without_duplicates() {
    let definition = def(&descending_ability_files());
    let host = Host::start(&definition, 7, CFG, 0, mp()).expect("starts");
    let grants = host.seat_grants();
    assert_eq!(grants.len(), 1);
    assert_eq!(grants[0].disclosure.abilities, vec![u(1), u(19)]);
    let mut unique = grants[0].disclosure.abilities.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique, grants[0].disclosure.abilities);
}

/// C-6: a seat controlling placements authored in descending order gets
/// `control.actors` and `disclosure.entities` ascending by entity.
#[test]
fn grant_actors_and_entities_ascend_by_entity() {
    let definition = def(&descended_controls_files());
    // Mint the third creature record before the opening's combatants so the
    // component insertion order is not entity order; the grant must sort.
    let tables = definition.spec_tables();
    let spec = tables.encounter(N).expect("encounter N");
    let mut history = HistoryWorld::new_in_area(7, D);
    let third = definition.creature_spec(u(62), J).expect("u(62) under J");
    history.register_creature(&third).expect("registers u(62)");
    history
        .start_encounter_in_mode(&spec, EncounterMode::TurnBased)
        .expect("starts N");
    history
        .acknowledge(history.last_sequence())
        .expect("acknowledges");
    let mut host = Host::from_history(history, CFG, 0).expect("wraps");
    host.attach(&definition, 0, mp()).expect("attaches");

    let entities = vec![ent(&host, u(62)), ent(&host, E), ent(&host, F)];
    assert!(entities.windows(2).all(|pair| pair[0] < pair[1]));
    assert_eq!(
        host.seat_grants(),
        &[expected_grant(
            "p",
            entities.clone(),
            entities,
            vec![u(19)],
            vec![N],
        )]
    );
}

/// C-6: with no opening, a seat's grant lists no abilities and no encounters.
#[test]
fn no_opening_grant_has_empty_abilities_and_encounters() {
    let mut files = basic();
    remove_encounters(&mut files);
    let files = with_players(files, json!([{"slot": "p", "controls": [E.to_string()]}]));
    let definition = def(&files);
    let host = Host::start(&definition, 7, CFG, 0, mp()).expect("starts");
    let grants = host.seat_grants();
    assert_eq!(grants.len(), 1);
    assert_eq!(grants[0].slot, "p");
    assert_eq!(grants[0].control.actors, vec![ent(&host, E)]);
    assert_eq!(grants[0].disclosure.abilities, Vec::<Ulid>::new());
    assert_eq!(grants[0].disclosure.encounters, Vec::<Ulid>::new());
}

/// C9 (C-6, AT23): two authored seat plans give two grant sets with equal
/// disclosure.
#[test]
fn two_seat_plans_give_two_grant_sets() {
    let split = def(&with_players(
        adventure(),
        json!([
            {"slot": "a", "controls": [E.to_string()]},
            {"slot": "b", "controls": [Q.to_string()]}
        ]),
    ));
    let joined = def(&with_players(
        adventure(),
        json!([{"slot": "a", "controls": [E.to_string(), Q.to_string()]}]),
    ));
    let left = Host::start(&split, 7, CFG, 0, mp()).expect("starts");
    let right = Host::start(&joined, 7, CFG, 0, mp()).expect("starts");
    let left_grants = left.seat_grants();
    let right_grants = right.seat_grants();
    let left_slots: Vec<&str> = left_grants.iter().map(|g| g.slot.as_str()).collect();
    let right_slots: Vec<&str> = right_grants.iter().map(|g| g.slot.as_str()).collect();
    assert_eq!(left_slots, vec!["a", "b"]);
    assert_eq!(right_slots, vec!["a"]);
    assert_eq!(left_grants[0].control.actors, vec![ent(&left, E)]);
    assert_eq!(left_grants[1].control.actors, vec![ent(&left, Q)]);
    assert_eq!(
        right_grants[0].control.actors,
        vec![ent(&right, E), ent(&right, Q)]
    );
    assert_ne!(left_grants[0].control, right_grants[0].control);
    assert_eq!(left_grants[0].disclosure, right_grants[0].disclosure);
    assert_eq!(left_grants[1].disclosure, right_grants[0].disclosure);
}

/// C10 (AT23): a campaign with no entry encounter and no seat plan never
/// compiles.
#[test]
fn missing_seat_plan_never_reaches_a_host() {
    let mut files = basic();
    remove_encounters(&mut files);
    let error = compile(&files, ENGINE_VERSION).expect_err("compile refuses");
    let CompileError::Invalid(findings) = error else {
        panic!("expected Invalid findings, got {error:?}");
    };
    assert!(
        findings.iter().any(|finding| {
            finding.code == DiagnosticCode::MissingSeatPlan && finding.pointer == "/players"
        }),
        "expected missing_seat_plan at /players, got {findings:?}"
    );
}

/// C11 (C-6): `attach` derives the same seats as `start` from the same world.
#[test]
fn attach_derives_the_same_seats() {
    let definition = def(&basic());
    let mut empty = Host::new(7, CFG, 0).expect("new");
    assert!(empty.seat_grants().is_empty());
    empty.attach(&definition, 0, mp()).expect("attaches");
    let grants = empty.seat_grants();
    assert_eq!(grants.len(), 1);
    assert_eq!(grants[0].slot, "player");
    assert!(grants[0].control.actors.is_empty());
    assert!(grants[0].disclosure.entities.is_empty());
    assert_eq!(grants[0].disclosure.abilities, vec![u(19)]);
    assert_eq!(grants[0].disclosure.encounters, vec![N]);
    assert!(grants[0].facts.entities.is_empty());

    let started = Host::start(&definition, 7, CFG, 0, mp()).expect("starts");
    let tables = definition.spec_tables();
    let spec = tables.encounter(N).expect("encounter N");
    let mut history = HistoryWorld::new_in_area(7, D);
    history
        .start_encounter_in_mode(&spec, EncounterMode::TurnBased)
        .expect("starts N");
    history
        .acknowledge(history.last_sequence())
        .expect("acknowledges");
    let mut twin = Host::from_history(history, CFG, 0).expect("wraps");
    twin.attach(&definition, 0, mp()).expect("attaches");
    assert_eq!(twin.seat_grants(), started.seat_grants());
}

/// C12 (C-1, C-4): each pair of faults reports the earlier step.
#[test]
fn start_refusals_in_order() {
    // InvalidSettings (step 5) beats Registry (step 6).
    let open_def = def(&open_declaration_files());
    let invalid_timer = Bootstrap {
        settings: HostSettings {
            turn_timer_ms: Some(0),
            ..HostSettings::single_player()
        },
        handlers: Vec::new(),
    };
    let error = Host::start(&open_def, 7, CFG, 0, invalid_timer).expect_err("timer refused");
    assert_eq!(error, BootstrapError::Host(HostError::InvalidSettings));

    // Registry (step 6) beats NavBake (step 9).
    let mut open_inverted = open_declaration_files();
    invert_d_bounds(&mut open_inverted);
    let open_inverted_def = def(&open_inverted);
    let error = Host::start(&open_inverted_def, 7, CFG, 0, mp()).expect_err("registry refused");
    assert_eq!(
        error,
        BootstrapError::Registry(RegistryError::SignatureWithoutHandler {
            id: "mygame.open".to_owned(),
        })
    );

    // NavBake (step 9) beats RecordRuleset (C-4).
    let mut two = two_ruleset_files();
    invert_d_bounds(&mut two);
    let two_def = def(&two);
    let error = Host::start(&two_def, 7, CFG, 0, mp()).expect_err("bake refused");
    assert!(
        matches!(error, BootstrapError::Host(HostError::NavBake(_))),
        "expected NavBake, got {error:?}"
    );
}
