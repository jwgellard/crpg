//! T141e: the in-flight throttle (E-2, E5) (F0d-1).

use super::*;

// -- T141e: the in-flight throttle (E-2, E5) -------------------------------

/// The policy constants are the receiver's held-delta budget (T140e), the
/// throttle spacing is ten ticks and the heartbeat is 100.
#[test]
fn t141e_in_flight_policy_equals_the_receiver_limits() {
    let limits = crpg_net::pool_v3::TransferLimitsV3::v3();
    assert_eq!(POLICY_V3_IN_FLIGHT_FRAMES, limits.delta_frames_per_receiver);
    assert_eq!(POLICY_V3_IN_FLIGHT_BYTES, limits.delta_bytes_per_receiver);
    assert_eq!(POLICY_V3_IN_FLIGHT_FRAMES, 128);
    assert_eq!(POLICY_V3_IN_FLIGHT_BYTES, 2_097_152);
    assert_eq!(POLICY_V3_THROTTLE_TICKS, 10);
    assert_eq!(POLICY_CLOCK_HEARTBEAT_TICKS, 100);
}

/// E-2: the spacing is exact (9 ticks held, 10 and 11 open) and counts from
/// the last logged frames; a page with no frames moves nothing.
#[test]
fn t141e_throttle_spacing_counts_from_the_last_logged_frames() {
    let mut throttle = Throttle::new(30, 1, 100);
    assert_eq!(throttle.gate(30, 1, 100), Gate::Held);
    assert_eq!(throttle.gate(39, 1, 100), Gate::Held);
    assert_eq!(throttle.gate(40, 1, 100), Gate::Open);
    assert_eq!(throttle.gate(41, 1, 100), Gate::Open);
    // An empty page changes nothing.
    throttle.record(40, 0, 0);
    assert_eq!(throttle.gate(40, 1, 100), Gate::Open);
    // Logged frames restart the spacing from their tick.
    throttle.record(45, 1, 100);
    assert_eq!(throttle.gate(54, 1, 100), Gate::Held);
    assert_eq!(throttle.gate(55, 1, 100), Gate::Open);
    // A staging at tick `s` restarts it from `s`.
    assert_eq!(Throttle::new(500, 1, 100).gate(509, 0, 0), Gate::Held);
    assert_eq!(Throttle::new(500, 1, 100).gate(510, 0, 0), Gate::Open);
}

/// E-2: the frame budget holds a page that fits exactly and refuses one
/// frame more; a closed throttle holds everything.
#[test]
fn t141e_frame_budget_is_exact_and_closing_is_final() {
    let throttle = Throttle::new(0, 127, 1_000);
    assert_eq!(throttle.gate(10, 1, 100), Gate::Open);
    assert_eq!(throttle.gate(10, 2, 100), Gate::Over);
    let full = Throttle::new(0, 128, 1_000);
    assert_eq!(full.gate(10, 0, 0), Gate::Open);
    assert_eq!(full.gate(10, 1, 1), Gate::Over);
    let mut closed = Throttle::new(0, 1, 100);
    closed.close();
    assert_eq!(closed.gate(10_000, 0, 0), Gate::Held);
    assert_eq!(closed.gate(10_000, 1, 1), Gate::Held);
}

/// E5: with pages of 20,000 bytes the byte budget stops the allowance at
/// 104 frames (2,080,000 bytes), before the 128-frame budget; the
/// remaining 17,152 bytes admit a page of exactly that size and not one
/// byte more.
#[test]
fn t141e_byte_budget_stops_before_the_frame_budget() {
    let mut throttle = Throttle::new(0, 0, 0);
    let mut tick = 0;
    let mut pages = 0;
    loop {
        tick += POLICY_V3_THROTTLE_TICKS;
        if throttle.gate(tick, 1, 20_000) != Gate::Open {
            break;
        }
        throttle.record(tick, 1, 20_000);
        pages += 1;
    }
    assert_eq!(pages, 104);
    assert_eq!(throttle.gate(tick, 1, 20_000), Gate::Over);
    assert_eq!(throttle.gate(tick, 1, 17_152), Gate::Open);
    assert_eq!(throttle.gate(tick, 1, 17_153), Gate::Over);
    // Control: pages of 100 bytes reach the frame budget instead.
    let mut small = Throttle::new(0, 0, 0);
    let mut small_pages = 0;
    let mut tick = 0;
    loop {
        tick += POLICY_V3_THROTTLE_TICKS;
        if small.gate(tick, 1, 100) != Gate::Open {
            break;
        }
        small.record(tick, 1, 100);
        small_pages += 1;
    }
    assert_eq!(small_pages, 128);
}
