//! Crate-private unit tests of the campaign side of step 6 (T184c C8).

use crpg_data::DataValue;

use super::{BatchMark, Campaign, CampaignState, OperationRecord, StagedState};
use crate::event::SimEvent;
use crate::history::{HistoryError, HistoryEvent, HistoryWorld, Recorded};
use crate::operation::{Store, StoreSet};
use crate::transform::Transform;
use crate::world::EntityMeta;
use crpg_core::Ulid;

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
