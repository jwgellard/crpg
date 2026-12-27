//! Crate-private unit tests of the campaign side of step 6 (T184c C8).

use crpg_data::DataValue;
use crpg_rules::{
    Outcome, OutcomeBand, OutcomeTable, OutcomeTableId, RefreshTrigger, ResourcePool,
    ResourcePoolId,
};

use super::{BatchMark, Campaign, CampaignState, OperationRecord, StagedState};
use crate::combat::{
    CombatDefinition, CombatState, Combatant, EncounterMode, Hostility, Lifecycle,
};
use crate::continuation::OpenDialogue;
use crate::creature::CreatureState;
use crate::event::SimEvent;
use crate::history::{HistoryError, HistoryEvent, HistoryWorld, Recorded};
use crate::movement::{Mover, NavRevision};
use crate::operation::{Store, StoreSet};
use crate::timeline::InitiativeKey;
use crate::transform::Transform;
use crate::world::{EntityMeta, World};
use crpg_core::{EntityId, Ulid};

/// A state holding `"test.a" = value`.
fn with_a(value: bool) -> CampaignState {
    let mut state = CampaignState::new();
    state.set_variable("test.a", DataValue::Bool(value));
    state
}

/// C8 `store_differs_reads_only_campaign_stores` (C-8).
#[test]
fn store_differs_reads_only_campaign_stores() {
    let s0 = CampaignState::new();
    let s1 = with_a(true);
    let s2 = with_a(false);
    for store in Store::ALL {
        assert_eq!(
            s0.store_differs(&s1, store),
            store == Store::CampaignVariables,
            "{store:?}"
        );
    }
    assert!(s1.store_differs(&s2, Store::CampaignVariables));
    assert!(!s1.store_differs(&s1.clone(), Store::CampaignVariables));
}

/// U1 `script_only_change_compares_every_campaign_field` (Q-8, unit).
#[test]
fn script_only_change_compares_every_campaign_field() {
    let s0 = CampaignState::new();
    let s1 = with_a(true);
    assert!(s0.script_only_change(&s0.clone()));
    assert!(s1.script_only_change(&s1.clone()));
    assert!(!s0.script_only_change(&s1));
    assert!(!s1.script_only_change(&s0));
}

/// U1 `the_page_tail_classifies_by_declared_store` (O-7, unit).
#[test]
fn the_page_tail_classifies_by_declared_store() {
    let mut hw = HistoryWorld::new(7);
    let e = hw.spawn(EntityMeta {}).unwrap();
    let mut staged = hw.world().clone();
    staged.transforms_mut().insert(e, Transform::default());
    let transforms = StoreSet::EMPTY.with(Store::Transforms);
    let quests = StoreSet::EMPTY.with(Store::Quests);

    let refused = |recorded: Vec<Recorded>, declared: StoreSet| {
        let result = hw
            .clone()
            .commit_page_batch(staged.clone(), recorded, declared, true);
        matches!(result, Err(HistoryError::NotScriptChange))
    };
    assert!(refused(vec![], StoreSet::EMPTY));
    assert!(refused(vec![], quests));
    assert!(hw
        .clone()
        .commit_page_batch(staged.clone(), vec![], transforms, true)
        .is_ok());
    assert!(refused(
        vec![Recorded::Page(SimEvent::Died { entity: e })],
        transforms
    ));
    let mut ran = hw.clone();
    ran.commit_page_batch(
        staged.clone(),
        vec![Recorded::Run(HistoryEvent::Died { entity: e })],
        transforms,
        true,
    )
    .unwrap();
    let last = ran.read_after(0, 16).unwrap().pop().unwrap();
    assert_eq!(last.payload, HistoryEvent::Died { entity: e });
}

/// A batch whose closure replaces its state with a literal holding the flag
/// and `record`'s fields; returns the page's result and the campaign.
fn literal_batch(
    declared: StoreSet,
    refused: bool,
    foreign_mark: bool,
) -> (Option<Result<(), HistoryError>>, Campaign) {
    let area = Ulid::from_u128(41);
    let mut c = Campaign::new(HistoryWorld::new_in_area(7, area));
    let page = c.run_script(Some(area), |s| {
        let mark = if foreign_mark {
            BatchMark::default()
        } else {
            s.record.as_ref().unwrap().mark.clone()
        };
        let mut campaign = CampaignState::new();
        campaign.set_variable("test.flag", DataValue::Bool(true));
        *s = StagedState {
            world: s.world().clone(),
            campaign,
            record: Some(OperationRecord {
                mark,
                events: vec![],
                declared,
                refused,
            }),
        };
    });
    (page, c)
}

/// U2 `the_campaign_half_admits_declared_variables_only` (O-7, unit).
#[test]
fn the_campaign_half_admits_declared_variables_only() {
    let variables = StoreSet::EMPTY.with(Store::CampaignVariables);
    let quests = StoreSet::EMPTY.with(Store::Quests);

    let (page, c) = literal_batch(variables, false, false);
    assert!(matches!(page, Some(Ok(()))));
    assert_eq!(
        c.state().variable("test.flag"),
        Some(&DataValue::Bool(true))
    );

    let (page, c) = literal_batch(quests, false, false);
    assert!(matches!(page, Some(Err(HistoryError::NotScriptChange))));
    assert_eq!(c.state(), &CampaignState::new());

    let (page, c) = literal_batch(variables, true, false);
    assert!(matches!(page, Some(Err(HistoryError::NotScriptChange))));
    assert_eq!(c.state(), &CampaignState::new());

    let (page, c) = literal_batch(variables, false, true);
    assert!(matches!(page, Some(Err(HistoryError::NotScriptChange))));
    assert_eq!(c.state(), &CampaignState::new());
}

/// A minimal combatant for the `combatants` store row.
fn one_combatant() -> Combatant {
    let pool = ResourcePool::new(
        ResourcePoolId(Ulid::from_u128(5)),
        1,
        1,
        RefreshTrigger::OnTurnStart,
    )
    .expect("a valid pool");
    serde_json::from_value(serde_json::json!({
        "placement": Ulid::from_u128(1),
        "initiative": 0,
        "attributes": [],
        "health": 1,
        "max_health": 1,
        "dead": false,
        "action_pool": pool,
    }))
    .expect("a combatant")
}

/// A minimal encounter state for the `combat` store row.
fn one_combat() -> CombatState {
    let outcome_table = OutcomeTable::new(
        OutcomeTableId(Ulid::from_u128(4)),
        vec![OutcomeBand {
            min_margin: i64::MIN,
            outcome: Outcome::Success,
        }],
        Vec::new(),
    )
    .expect("a valid outcome table");
    CombatState {
        definition: CombatDefinition {
            encounter: Ulid::from_u128(6),
            ruleset: Ulid::from_u128(7),
            ability: Ulid::from_u128(8),
            dice: "1d20".parse().expect("test dice parse"),
            attribute: "str".into(),
            health_stat: "hp".into(),
            attribute_names: Vec::new(),
            damage: Vec::new(),
            cost: 0,
            requires_target: false,
            allow_self_target: false,
            outcome_table,
            pool_id: Ulid::from_u128(9),
            pool_max: 1,
            pool_refresh: RefreshTrigger::OnTurnStart,
            abilities: Vec::new(),
            pools: Vec::new(),
            effects: Vec::new(),
            derived: Vec::new(),
            initiative: None,
            movement: None,
            engage: Vec::new(),
            hostility: Hostility::new(std::iter::empty()),
        },
        round: 0,
        active: None,
        mode: EncounterMode::TurnBased,
        clock: None,
        pending_mode: None,
        lifecycle: Lifecycle::default(),
        pending_joins: Vec::new(),
    }
}

/// A minimal mover for the `movers` store row.
fn one_mover() -> Mover {
    serde_json::from_value(serde_json::json!({
        "position": [0, 0, 0],
        "speed": 65536,
        "step": 65536,
    }))
    .expect("a mover")
}

/// O-7 / Reading 8: every field `World::script_only_change` compares through
/// `kept(..)` is admitted by its own declared store and no other.
#[test]
fn script_only_change_visits_every_compared_field_with_its_store() {
    type Row = (Store, &'static str, fn(&World, EntityId) -> World);
    let rows: [Row; 12] = [
        (Store::Transforms, "transforms", |base, e| {
            let mut staged = base.clone();
            staged.transforms_mut().insert(e, Transform::default());
            staged
        }),
        (Store::Timeline, "timeline", |base, e| {
            let mut staged = base.clone();
            staged.timeline_mut().insert(InitiativeKey(0), e);
            staged
        }),
        (Store::Rng, "rng", |base, _| {
            let mut staged = base.clone();
            staged.rng_mut().stream("check.roll").next_u64();
            staged
        }),
        (Store::Tick, "tick", |base, _| {
            let mut staged = base.clone();
            staged.advance_tick();
            staged
        }),
        (Store::Combatants, "combatants", |base, e| {
            let mut staged = base.clone();
            staged.combatants_mut().insert(e, one_combatant());
            staged
        }),
        (Store::Combat, "combat", |base, _| {
            let mut staged = base.clone();
            *staged.combat_mut() = Some(one_combat());
            staged
        }),
        (Store::Interners, "interners", |base, _| {
            let mut staged = base.clone();
            staged.interners_mut().intern_tag("probe");
            staged
        }),
        (Store::Area, "area", |_, _| {
            let mut staged = World::new_in_area(7, Ulid::from_u128(2));
            staged.spawn(EntityMeta {});
            staged
        }),
        (Store::Creatures, "creatures", |base, e| {
            let mut staged = base.clone();
            staged.creatures_mut().insert(
                e,
                CreatureState {
                    placement: Ulid::from_u128(1),
                    ruleset: Ulid::from_u128(2),
                    attributes: Vec::new(),
                    fixed: Vec::new(),
                    health: 1,
                    max_health: 1,
                    pools: Vec::new(),
                    suspended: Vec::new(),
                    tags: Vec::new(),
                    faction: None,
                },
            );
            staged
        }),
        (Store::Movers, "movers", |base, e| {
            let mut staged = base.clone();
            staged.movers_mut().insert(e, one_mover());
            staged
        }),
        (Store::Nav, "nav", |base, _| {
            let mut staged = base.clone();
            staged.set_nav(NavRevision::of_bytes(b"probe"));
            staged
        }),
        (Store::Dialogues, "dialogues", |base, e| {
            let mut staged = base.clone();
            staged
                .open_dialogue(
                    e,
                    OpenDialogue {
                        dialogue: Ulid::from_u128(10),
                        node: Ulid::from_u128(11),
                    },
                )
                .expect("the dialogue opens");
            staged
        }),
    ];

    let mut base = World::new_in_area(7, Ulid::from_u128(1));
    let e = base.spawn(EntityMeta {});
    for (own, name, change) in rows {
        let staged = change(&base, e);
        for store in Store::ALL {
            assert_eq!(
                base.store_differs(&staged, store),
                store == own,
                "{name}: store_differs({store:?})"
            );
        }
        let declared = StoreSet::EMPTY.with(own);
        assert!(
            base.script_only_change(&staged, declared),
            "{name}: own store declared"
        );
        let others = Store::ALL
            .into_iter()
            .filter(|store| *store != own)
            .fold(StoreSet::EMPTY, StoreSet::with);
        assert!(
            !base.script_only_change(&staged, others),
            "{name}: only other stores declared"
        );
    }
}
