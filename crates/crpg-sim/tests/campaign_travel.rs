//! T184d: the `area.travel` built-in (ADR-0039 A2.3, A2.4; AT9a variable half;
//! tasks/T184.md D-1..D-7). One test per Behaviour item group; D1 is the unit
//! test `the_travel_row_and_its_refusals` in `src/operation/tests.rs`.

use std::collections::BTreeMap;

use crpg_core::{EntityId, Tick, Ulid};
use crpg_data::{ActionParameter, ActionSignature, ActionSignatureStore, DataValue, ValueType};
use crpg_sim::{
    campaign_hash, history_hash, transfer_history_entity, Applied, Campaign, CampaignApplied,
    CampaignState, EntityMeta, HandlerBinding, HandlerRefusal, HistoryError, HistoryEvent,
    HistoryWorld, OpenDialogue, Operation, OperationContext, OperationHandler, OperationRefusal,
    OperationRegistry, RegistryError, Store, StoreSet, TargetRule, World, AREA_TRAVEL,
    MAX_HISTORY_EVENTS,
};

fn u(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

fn a() -> Ulid {
    u(41)
}

fn b() -> Ulid {
    u(42)
}

fn far() -> Ulid {
    u(43)
}

/// `H(seed, area)`.
fn h(seed: u64, area: Ulid) -> HistoryWorld {
    HistoryWorld::new_in_area(seed, area)
}

/// `bare(seed)`: an unbound wrapper.
fn bare(seed: u64) -> HistoryWorld {
    HistoryWorld::new(seed)
}

fn bytes<T: serde::Serialize>(value: &T) -> Vec<u8> {
    serde_json::to_vec(value).unwrap()
}

/// `snap(&campaign)`: the campaign's bytes and hash.
fn snap(campaign: &Campaign) -> (Vec<u8>, [u8; 32]) {
    (bytes(campaign), campaign_hash(campaign))
}

/// `CV`: the campaign-variable store.
fn cv() -> StoreSet {
    StoreSet::EMPTY.with(Store::CampaignVariables)
}

fn sig(id: &str) -> ActionSignature {
    ActionSignature {
        action_id: id.into(),
        parameters: vec![],
    }
}

/// `travel_sig`.
fn travel_sig() -> ActionSignature {
    ActionSignature {
        action_id: "area.travel".into(),
        parameters: vec![ActionParameter {
            name: "to".into(),
            value_type: ValueType::ObjectRef,
            required: true,
        }],
    }
}

fn ok_pre(_: &World, _: &Operation) -> Result<(), HandlerRefusal> {
    Ok(())
}

type Run = fn(&mut OperationContext<'_>, &Operation) -> Result<(), HandlerRefusal>;

/// `handler(changes, run)`: a target-forbidding handler with an accepting precondition.
fn handler(changes: StoreSet, run: Run) -> OperationHandler {
    OperationHandler {
        target: TargetRule::Forbidden,
        changes,
        precondition: ok_pre,
        run,
    }
}

/// `reg(&[(id, handler)])`: a registry holding parameterless operations.
fn reg(handlers: &[(&str, OperationHandler)]) -> OperationRegistry {
    OperationRegistry::new(
        u(900),
        handlers.iter().map(|(id, _)| sig(id)).collect(),
        handlers
            .iter()
            .map(|(id, handler)| HandlerBinding {
                id: (*id).into(),
                handler: *handler,
            })
            .collect(),
    )
    .expect("the registry builds")
}

fn op(id: &str, actor: EntityId, target: Option<EntityId>) -> Operation {
    Operation {
        id: id.into(),
        actor,
        target,
        args: BTreeMap::new(),
    }
}

/// `travel(x, to)`.
fn travel(actor: EntityId, to: Ulid) -> Operation {
    Operation {
        id: AREA_TRAVEL.into(),
        actor,
        target: None,
        args: BTreeMap::from([("to".into(), DataValue::ObjectRef(to))]),
    }
}

/// An independent encoding of the call by `crpg-data`.
fn oracle_call(signature: ActionSignature, operation: &Operation) -> String {
    let store = ActionSignatureStore::new(u(0), vec![signature]).expect("the oracle store builds");
    String::from_utf8(
        store
            .write_call(store.identity(), &operation.call())
            .expect("the oracle call writes"),
    )
    .expect("a call is UTF-8")
}

fn set_flag(ctx: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    ctx.stage_campaign(|s| {
        s.set_variable("test.flag", DataValue::Bool(true));
    })?;
    Ok(())
}

fn read_flag(ctx: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    if ctx.read_campaign(|s| s.variable("test.flag").is_some())? {
        Ok(())
    } else {
        Err(HandlerRefusal::Rule("test.unset"))
    }
}

/// `r`: `test.flag` and `test.read` (the built-ins come with every registry).
fn registry() -> OperationRegistry {
    reg(&[
        ("test.flag", handler(cv(), set_flag)),
        ("test.read", handler(StoreSet::EMPTY, read_flag)),
    ])
}

/// Spawns one entity in the held area.
fn spawn_in(campaign: &mut Campaign, area: Ulid) -> EntityId {
    campaign
        .area_mut(Some(area), |history| history.spawn(EntityMeta {}))
        .expect("the area is held")
        .expect("the spawn fits")
}

/// Fixture `two()`: `a` holding `x` then `w`, `b` holding one entity.
fn two() -> (Campaign, EntityId, EntityId) {
    let mut campaign = Campaign::restore(CampaignState::new(), vec![h(7, a()), h(8, b())])
        .expect("two ascending areas restore");
    let x = spawn_in(&mut campaign, a());
    let w = spawn_in(&mut campaign, a());
    spawn_in(&mut campaign, b());
    (campaign, x, w)
}

/// Spawns in `area` until its journal holds `pending` events.
fn fill(campaign: &mut Campaign, area: Ulid, pending: usize) {
    campaign
        .area_mut(Some(area), |history| {
            while history.pending_len() < pending {
                history.spawn(EntityMeta {}).expect("a spawn fits");
            }
        })
        .expect("the area is held");
}

/// D2 `travel_is_transfer_history_entity_plus_its_operation` (D-4, D-5, D-6).
#[test]
fn travel_is_transfer_history_entity_plus_its_operation() {
    let (mut campaign, x, w) = two();
    let mut sa = campaign.area(Some(a())).unwrap().clone();
    let mut sb = campaign.area(Some(b())).unwrap().clone();
    let moved = transfer_history_entity(&mut sa, &mut sb, x).expect("the oracle transfer");
    let s0 = campaign.area(Some(a())).unwrap().last_sequence();
    let before = campaign_hash(&campaign);
    let r = registry();
    let operation = travel(x, b());

    assert_eq!(
        campaign.apply_operation(Some(a()), &r, &operation),
        Ok(CampaignApplied::Travel(moved))
    );
    assert_eq!(campaign.area(Some(b())).unwrap(), &sb);
    assert_eq!(campaign.area(Some(a())).unwrap().world(), sa.world());

    let source = campaign.area(Some(a())).unwrap();
    let tick = source.world().tick();
    let journal = source.read_after(s0, 256).expect("the journal reads");
    let payloads: Vec<&HistoryEvent> = journal.iter().map(|e| &e.payload).collect();
    assert_eq!(
        payloads,
        [
            &HistoryEvent::Operation {
                id: "area.travel".into(),
                actor: x,
                target: None,
                call: oracle_call(travel_sig(), &operation),
            },
            &HistoryEvent::Despawned { entity: x },
        ]
    );
    assert_eq!(
        journal.iter().map(|e| (e.seq, e.tick)).collect::<Vec<_>>(),
        [(s0 + 1, tick), (s0 + 2, tick)]
    );
    let oracle_journal = sa.read_after(s0, 256).expect("the oracle journal reads");
    assert_eq!(
        oracle_journal
            .iter()
            .map(|e| &e.payload)
            .collect::<Vec<_>>(),
        [&HistoryEvent::Despawned { entity: x }]
    );
    assert_eq!(source.version(), 4);
    assert_eq!(campaign.area(Some(b())).unwrap().version(), sb.version());
    assert!(campaign.state().is_empty());
    assert!(source.world().contains(w));
    assert_ne!(campaign_hash(&campaign), before);
}

/// T184f `travel_is_journaled_at_the_source_tick` (D-4).
#[test]
fn travel_is_journaled_at_the_source_tick() {
    let (mut campaign, x, _) = two();
    for _ in 0..3 {
        assert_eq!(
            campaign.area_mut(Some(a()), |history| history.tick()),
            Some(Ok(()))
        );
    }
    assert_eq!(
        campaign.area_mut(Some(b()), |history| history.tick()),
        Some(Ok(()))
    );
    assert_eq!(
        campaign.area(Some(a())).unwrap().world().tick(),
        Tick::new(3)
    );
    assert_eq!(
        campaign.area(Some(b())).unwrap().world().tick(),
        Tick::new(1)
    );

    let mut sa = campaign.area(Some(a())).unwrap().clone();
    let mut sb = campaign.area(Some(b())).unwrap().clone();
    let moved = transfer_history_entity(&mut sa, &mut sb, x).expect("the oracle transfer");
    let s0 = campaign.area(Some(a())).unwrap().last_sequence();
    let b0 = campaign.area(Some(b())).unwrap().last_sequence();
    let r = registry();
    let operation = travel(x, b());

    assert_eq!(
        campaign.apply_operation(Some(a()), &r, &operation),
        Ok(CampaignApplied::Travel(moved))
    );
    assert_eq!(campaign.area(Some(b())).unwrap(), &sb);

    let source = campaign.area(Some(a())).unwrap();
    let journal = source.read_after(s0, 256).expect("the journal reads");
    let payloads: Vec<&HistoryEvent> = journal.iter().map(|e| &e.payload).collect();
    assert_eq!(
        payloads,
        [
            &HistoryEvent::Operation {
                id: "area.travel".into(),
                actor: x,
                target: None,
                call: oracle_call(travel_sig(), &operation),
            },
            &HistoryEvent::Despawned { entity: x },
        ]
    );
    assert_eq!(
        journal.iter().map(|e| (e.seq, e.tick)).collect::<Vec<_>>(),
        [(s0 + 1, Tick::new(3)), (s0 + 2, Tick::new(3))]
    );
    let destination = campaign.area(Some(b())).unwrap();
    let arrived = destination.read_after(b0, 256).expect("b's journal reads");
    assert_eq!(
        arrived.iter().map(|e| &e.payload).collect::<Vec<_>>(),
        [&HistoryEvent::Spawned { entity: moved }]
    );
    assert_eq!(
        arrived.iter().map(|e| (e.seq, e.tick)).collect::<Vec<_>>(),
        [(b0 + 1, Tick::new(1))]
    );
}

/// D3 `travel_refusals_keep_every_area_byte_identical` (D-2, D-3).
#[test]
fn travel_refusals_keep_every_area_byte_identical() {
    let mut campaign = Campaign::restore(CampaignState::new(), vec![bare(5), h(7, a()), h(8, b())])
        .expect("three ascending areas restore");
    let v = campaign
        .area_mut(None, |history| history.spawn(EntityMeta {}))
        .expect("the unbound area is held")
        .expect("the spawn fits");
    let x = spawn_in(&mut campaign, a());
    let z = spawn_in(&mut campaign, a());
    campaign
        .area_mut(Some(a()), |history| {
            history
                .open_dialogue(
                    z,
                    OpenDialogue {
                        dialogue: u(12),
                        node: u(13),
                    },
                )
                .expect("the dialogue opens");
        })
        .unwrap();
    let d = spawn_in(&mut campaign, a());
    assert_eq!(
        campaign
            .area_mut(Some(a()), |history| history.despawn(d))
            .unwrap(),
        Ok(true)
    );

    let r = registry();
    let rows: [(Option<Ulid>, Operation, &str); 6] = [
        (Some(far()), travel(x, b()), "campaign.unknown_area"),
        (Some(a()), travel(x, far()), "area.unknown_destination"),
        (Some(a()), travel(x, a()), "area.same_area"),
        (None, travel(v, a()), "area.unbound_source"),
        (Some(a()), travel(d, b()), "area.absent_entity"),
        (Some(a()), travel(z, b()), "area.script_state"),
    ];
    for (area, operation, rule) in rows {
        let before = snap(&campaign);
        let refusal = campaign
            .apply_operation(area, &r, &operation)
            .expect_err("a travel refusal");
        assert_eq!(
            refusal,
            OperationRefusal::Precondition(HandlerRefusal::Rule(rule)),
            "{rule}"
        );
        assert_eq!(refusal.step(), 4, "{rule}");
        assert_eq!(snap(&campaign), before, "{rule}");
    }

    // A step-4 refusal beats a full journal: `preflight` runs before any commit.
    fill(&mut campaign, a(), MAX_HISTORY_EVENTS);
    let before = snap(&campaign);
    let refusal = campaign
        .apply_operation(Some(a()), &r, &travel(d, b()))
        .expect_err("an absent traveller is refused");
    assert_eq!(
        refusal,
        OperationRefusal::Precondition(HandlerRefusal::Rule("area.absent_entity"))
    );
    assert_eq!(refusal.step(), 4);
    assert_eq!(snap(&campaign), before);

    // Steps 1-2 come first: a target is refused before the area is looked up.
    let before = snap(&campaign);
    let mut targeted = travel(x, b());
    targeted.target = Some(x);
    let refusal = campaign
        .apply_operation(Some(far()), &r, &targeted)
        .expect_err("a target is refused");
    assert_eq!(refusal, OperationRefusal::Target);
    assert_eq!(snap(&campaign), before);
}

/// D4 `travel_commit_refusals_publish_neither_wrapper` (D-4).
#[test]
fn travel_commit_refusals_publish_neither_wrapper() {
    let cases: [(Ulid, usize, &str); 3] = [
        (a(), MAX_HISTORY_EVENTS, "the Operation commit fails"),
        (
            a(),
            MAX_HISTORY_EVENTS - 1,
            "the Operation fits, Despawned does not",
        ),
        (b(), MAX_HISTORY_EVENTS, "Spawned fails"),
    ];
    for (area, pending, why) in cases {
        let (mut campaign, x, _) = two();
        fill(&mut campaign, area, pending);
        assert_eq!(
            campaign.area(Some(area)).unwrap().pending_len(),
            pending,
            "{why}"
        );
        let before = snap(&campaign);
        let refusal = campaign
            .apply_operation(Some(a()), &registry(), &travel(x, b()))
            .expect_err("a full journal refuses travel");
        assert_eq!(
            refusal,
            OperationRefusal::Commit(HistoryError::EventLimit),
            "{why}"
        );
        assert_eq!(refusal.step(), 7, "{why}");
        assert_eq!(snap(&campaign), before, "{why}");
    }
}

/// D5 `the_bare_wrapper_refuses_travel` (D-2).
#[test]
fn the_bare_wrapper_refuses_travel() {
    let mut history = h(7, a());
    let x = history.spawn(EntityMeta {}).unwrap();
    let builtins = OperationRegistry::builtins();
    let before = (bytes(&history), history_hash(&history));

    let refusal = history
        .apply_operation(&builtins, &travel(x, b()))
        .expect_err("a bare wrapper has no campaign");
    assert_eq!(
        refusal,
        OperationRefusal::Precondition(HandlerRefusal::Rule("area.no_campaign"))
    );
    assert_eq!(refusal.step(), 4);
    assert_eq!((bytes(&history), history_hash(&history)), before);

    let mut targeted = travel(x, b());
    targeted.target = Some(x);
    assert_eq!(
        history.apply_operation(&builtins, &targeted),
        Err(OperationRefusal::Target)
    );
    assert_eq!((bytes(&history), history_hash(&history)), before);
}

/// What one AT9a run leaves: the reloaded campaign, the traveller's old id `x`,
/// the entity `w` that stayed in `a`, the traveller's new id `y` in `b`, `a`'s
/// bytes after the travel, and the reloaded campaign's hash.
struct Ran {
    restored: Campaign,
    x: EntityId,
    w: EntityId,
    y: EntityId,
    kept: Vec<u8>,
    hash: [u8; 32],
}

/// One AT9a run: set the variable (or not) in `a`, travel to `b`, drive only
/// `b`, then save and reload.
fn run(set: bool) -> Ran {
    let (mut campaign, x, w) = two();
    let r = registry();
    if set {
        assert_eq!(
            campaign.apply_operation(Some(a()), &r, &op("test.flag", x, None)),
            Ok(CampaignApplied::Area(Applied::Done))
        );
    }
    let Ok(CampaignApplied::Travel(y)) = campaign.apply_operation(Some(a()), &r, &travel(x, b()))
    else {
        panic!("the travel succeeds");
    };
    let kept = bytes(campaign.area(Some(a())).unwrap());
    for _ in 0..3 {
        assert_eq!(
            campaign.area_mut(Some(b()), |history| history.tick()),
            Some(Ok(()))
        );
    }
    assert_eq!(
        bytes(campaign.area(Some(a())).unwrap()),
        kept,
        "a is not driven"
    );
    let restored: Campaign = serde_json::from_slice(&bytes(&campaign)).expect("the save reloads");
    assert_eq!(restored, campaign);
    let hash = campaign_hash(&restored);
    Ran {
        restored,
        x,
        w,
        y,
        kept,
        hash,
    }
}

/// D6 `at9a_variable_survives_travel_unload_and_reload` (D-7; AT9a variable half).
#[test]
fn at9a_variable_survives_travel_unload_and_reload() {
    let r = registry();
    let Ran {
        mut restored,
        x,
        w,
        y,
        kept,
        hash,
    } = run(true);
    assert_eq!(
        restored.state().variable("test.flag"),
        Some(&DataValue::Bool(true))
    );
    assert_eq!(bytes(restored.area(Some(a())).unwrap()), kept);
    assert_eq!(
        restored.apply_operation(Some(b()), &r, &op("test.read", y, None)),
        Ok(CampaignApplied::Area(Applied::Done)),
        "the variable is read back in b"
    );
    let world_a = restored.area(Some(a())).unwrap().world();
    assert!(world_a.contains(w), "a holds w");
    assert!(!world_a.contains(x), "a no longer holds x");
    assert_eq!(
        restored.apply_operation(Some(a()), &r, &op("test.read", w, None)),
        Ok(CampaignApplied::Area(Applied::Done)),
        "the reloaded area reads it too"
    );

    assert_eq!(
        hash,
        run(true).hash,
        "the hash repeats across identical runs"
    );
    let Ran {
        restored: mut without,
        y,
        hash: plain,
        ..
    } = run(false);
    assert_ne!(hash, plain, "the hash differs without the set");
    assert_eq!(
        without.apply_operation(Some(b()), &r, &op("test.read", y, None)),
        Err(OperationRefusal::Run(HandlerRefusal::Rule("test.unset")))
    );
}

/// D7 `the_registry_admits_travel` (D-1).
#[test]
fn the_registry_admits_travel() {
    let r = registry();
    let mut world = World::new(0);
    let x = world.spawn(EntityMeta {});

    assert_eq!(r.admit(&travel(x, b())), Ok(()));
    let mut targeted = travel(x, b());
    targeted.target = Some(x);
    assert_eq!(r.admit(&targeted), Err(OperationRefusal::Target));
    assert!(matches!(
        r.admit(&op("area.travel", x, None)),
        Err(OperationRefusal::Arguments(_))
    ));
    let mut mistyped = op("area.travel", x, None);
    mistyped.args.insert("to".into(), DataValue::Integer(1));
    assert!(matches!(
        r.admit(&mistyped),
        Err(OperationRefusal::Arguments(_))
    ));
    assert_eq!(r.signature("area.travel"), Some(&travel_sig()));

    assert_eq!(
        OperationRegistry::new(
            u(900),
            vec![sig("area.custom")],
            vec![HandlerBinding {
                id: "area.custom".into(),
                handler: handler(StoreSet::EMPTY, read_flag),
            }],
        )
        .expect_err("a game id in area. is refused"),
        RegistryError::EngineNamespace {
            id: "area.custom".into()
        }
    );
}
