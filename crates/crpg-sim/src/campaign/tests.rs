//! Crate-private unit tests of the campaign side of step 6 (T184c C8).

use crpg_data::DataValue;

use super::CampaignState;
use crate::operation::Store;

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
