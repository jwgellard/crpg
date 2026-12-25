//! T184b B4 (AT10): the hash of a campaign with no campaign-scope state and
//! one area is that area's `history_hash`, for a bare wrapper, a bound
//! wrapper and the three history golden schedules, with no re-baseline
//! (tasks/T184.md B-5). The golden last lines are `*run.hashes.last()`: the
//! schedules are the goldens' source.

#[allow(dead_code)]
mod support;

#[allow(dead_code)]
#[path = "support/history_schedule.rs"]
mod history_schedule;

#[allow(dead_code)]
#[path = "support/history_v2_schedule.rs"]
mod history_v2_schedule;

// The MOVE fixture is shared with the movement tests and the authoring
// example: one source, compiled here and there.
#[path = "support/movement_schedule.rs"]
mod movement_schedule;

#[path = "support/history_v3_schedule.rs"]
mod history_v3_schedule;

use crpg_core::Ulid;
use crpg_sim::{campaign_hash, history_hash, Campaign, EntityMeta, HistoryWorld};

/// Asserts the one-area campaign over `world` hashes as `world` does.
fn assert_at10(world: &HistoryWorld) {
    let campaign = Campaign::new(world.clone());
    assert!(campaign.state().is_empty());
    assert_eq!(campaign_hash(&campaign), history_hash(world));
}

#[test]
fn at10_one_area_hash_is_history_hash() {
    assert_at10(&HistoryWorld::new(7));

    let mut bound = HistoryWorld::new_in_area(7, Ulid::from_u128(41));
    bound.spawn(EntityMeta {}).unwrap();
    bound.spawn(EntityMeta {}).unwrap();
    bound.tick().unwrap();
    assert_at10(&bound);

    let v1 = history_schedule::run_golden_schedule();
    assert_at10(&v1.world);
    assert_eq!(
        campaign_hash(&Campaign::new(v1.world.clone())),
        *v1.hashes.last().unwrap()
    );

    let v2 = history_v2_schedule::run_golden_schedule();
    assert_at10(&v2.world);
    assert_eq!(
        campaign_hash(&Campaign::new(v2.world.clone())),
        *v2.hashes.last().unwrap()
    );

    let v3 = history_v3_schedule::run_golden_schedule();
    assert_at10(&v3.world);
    assert_eq!(
        campaign_hash(&Campaign::new(v3.world.clone())),
        *v3.hashes.last().unwrap()
    );
}
