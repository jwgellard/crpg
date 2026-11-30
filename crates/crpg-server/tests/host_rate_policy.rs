//! T043a rate/queue policy gap tests (tests only): the lane-0 frame refill, the
//! lane-0 byte refill, the lane-0 byte-before-frame room refusal and the size
//! cap's precedence over queue room, each beside its valid control.
//!
//! Every row runs on a fresh host and peer bound at `now_ms` 0, so both
//! buckets are full (`crates/crpg-net/src/sim.rs:171-178`). `J` is one junk
//! byte; `K` is 4,096 bytes of `0xAB`; `K+` is 4,097. The arithmetic is
//! milli-tokens: a bucket gains `elapsed_ms × per_sec` and spends 1,000 per
//! token. Rows R1 to R4 own this file, one `#[test]` each.

use crpg_core::{EntityId, Ulid};
use crpg_net::protocol::{ReceiptStatus, RejectionCode};
use crpg_server::host::{
    ControlGrant, DisclosureGrants, EntityDisclosure, Host, HostConfig, IngestDisposition,
    PeerHandle, ProtocolSelection,
};
use serde_json::json;

const V2: ProtocolSelection = ProtocolSelection::V2;

/// `J`: one junk byte (the pump would reject it, but no row pumps unless it
/// says so).
const J: [u8; 1] = [0x02];

/// `K`: 4,096 bytes of `0xAB` (exactly the intent frame cap).
fn k() -> Vec<u8> {
    vec![0xAB; 4_096]
}

/// `K+`: 4,097 bytes of `0xAB` (one byte over the cap).
fn k_plus() -> Vec<u8> {
    vec![0xAB; 4_097]
}

fn eid(index: u32) -> EntityId {
    serde_json::from_value(json!({"index": index, "generation": 1})).expect("valid entity id")
}
fn a() -> EntityId {
    eid(0)
}
fn b() -> EntityId {
    eid(1)
}
fn c() -> EntityId {
    eid(2)
}
fn strike() -> Ulid {
    Ulid::from_u128(603)
}
fn smite() -> Ulid {
    Ulid::from_u128(604)
}

fn full(entity: EntityId) -> EntityDisclosure {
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
fn full_grants() -> DisclosureGrants {
    DisclosureGrants {
        entities: vec![full(a()), full(b()), full(c())],
        abilities: vec![strike(), smite()],
        encounters: vec![Ulid::from_u128(601)],
        turn_round: true,
        encounter_end: true,
        turn_state: true,
    }
}
fn all_actors() -> ControlGrant {
    ControlGrant {
        actors: vec![a(), b(), c()],
    }
}

/// A fresh host and peer bound at `now_ms` 0, both buckets full.
fn fresh() -> (Host, PeerHandle) {
    let config = HostConfig {
        protocol: V2,
        incarnation: 1,
    };
    let mut host = Host::new(1, config, 0).expect("new");
    let peer = host
        .bind_peer(all_actors(), full_grants(), 0)
        .expect("binds");
    (host, peer)
}

/// Ingests `bytes` at `now` and asserts the frame was staged. The message
/// carries the row's step by its byte length and time, which every step below
/// fixes.
fn staged(host: &mut Host, peer: PeerHandle, bytes: &[u8], now: u64) {
    let got = host.ingest(peer, bytes, now).expect("ingest");
    assert_eq!(
        got,
        IngestDisposition::Staged,
        "expected Staged for {} bytes at {now} ms, got {got:?}",
        bytes.len()
    );
}

/// Ingests `bytes` at `now` and asserts the frame was refused, returning the
/// refusal code.
fn refused(host: &mut Host, peer: PeerHandle, bytes: &[u8], now: u64) -> RejectionCode {
    let got = host.ingest(peer, bytes, now).expect("ingest");
    match got {
        IngestDisposition::Refused {
            status: ReceiptStatus::Rejected(code),
        } => code,
        other => panic!(
            "expected Refused for {} bytes at {now} ms, got {other:?}",
            bytes.len()
        ),
    }
}

// ---------------------------------------------------------------------------
// R1 (L2): lane-0 frames refill at exactly 40 per second (25 ms per frame).
// ---------------------------------------------------------------------------

#[test]
fn lane0_frames_refill_at_40_per_second() {
    let (mut host, peer) = fresh();

    // Step 1: the 80-frame burst, all staged at 0 ms.
    for _ in 0..80 {
        staged(&mut host, peer, &J, 0);
    }

    // Step 2: the 81st frame at 0 ms spends nothing refilled.
    assert_eq!(
        refused(&mut host, peer, &J, 0),
        RejectionCode::RateLimited,
        "R1 step 2: the 81st frame at 0 ms is RateLimited"
    );

    // Steps 3/4 are the control pair: 960 milli-tokens are short, 1,000 admit.
    assert_eq!(
        refused(&mut host, peer, &J, 24),
        RejectionCode::RateLimited,
        "R1 step 3: at 24 ms only 960 milli-tokens are refilled"
    );
    staged(&mut host, peer, &J, 25);

    // Step 5: no second frame at 25 ms.
    assert_eq!(
        refused(&mut host, peer, &J, 25),
        RejectionCode::RateLimited,
        "R1 step 5: no second frame at 25 ms"
    );

    // Step 6: 50 ms refills exactly two tokens.
    staged(&mut host, peer, &J, 75);
    staged(&mut host, peer, &J, 75);
    assert_eq!(
        refused(&mut host, peer, &J, 75),
        RejectionCode::RateLimited,
        "R1 step 6: the third frame at 75 ms is RateLimited"
    );
}

// ---------------------------------------------------------------------------
// R2 (L4): bytes refill at exactly 64 KiB per second.
// ---------------------------------------------------------------------------

#[test]
fn lane0_bytes_refill_at_64_kib_per_second() {
    let (mut host, peer) = fresh();
    let k = k();

    // Step 1: exactly the 131,072-byte burst, 32 frames of 4,096.
    for _ in 0..32 {
        staged(&mut host, peer, &k, 0);
    }

    // Step 2: one junk byte is refused on the byte bucket alone; the frame
    // bucket still has 48 of its 80 tokens.
    assert_eq!(
        refused(&mut host, peer, &J, 0),
        RejectionCode::RateLimited,
        "R2 step 2: the byte bucket is empty while frames remain"
    );

    // Steps 3/4 are the control pair: 62 ms refills 4,063,232 milli-tokens
    // (< 4,096,000); 63 ms refills 4,128,768 (>= 4,096,000).
    assert_eq!(
        refused(&mut host, peer, &k, 62),
        RejectionCode::RateLimited,
        "R2 step 3: 62 ms refills 4,063,232 milli-tokens, short of 4,096"
    );
    staged(&mut host, peer, &k, 63);
}

// ---------------------------------------------------------------------------
// R3 (L10, lane 0): staged bytes are refused before staged frames.
// ---------------------------------------------------------------------------

#[test]
fn lane0_byte_room_refuses_before_frame_room() {
    let (mut host, peer) = fresh();
    let k = k();

    // Step 1: 64 frames of 4,096 bytes land exactly on 262,144 bytes (the cap
    // is inclusive), far below the 128-frame cap.
    for i in 1..=64u64 {
        staged(&mut host, peer, &k, i * 100);
    }

    // Step 2: the bytes are full (64 frames staged, well under 128 frames).
    assert_eq!(
        refused(&mut host, peer, &k, 6_500),
        RejectionCode::QueueFull,
        "R3 step 2: staged bytes refuse before staged frames"
    );

    // Step 3 control: draining the 64 junk frames frees the byte room again.
    host.pump(6_500).expect("pump drains the staged junk");
    staged(&mut host, peer, &k, 6_600);
}

// ---------------------------------------------------------------------------
// R4 (P1's size-before-room): the size cap is checked before queue room.
// ---------------------------------------------------------------------------

#[test]
fn lane0_size_cap_precedes_queue_room() {
    let (mut host, peer) = fresh();

    // Step 1: 128 one-byte frames fill the per-peer frame room; one token is
    // refilled every 25 ms, so every frame is admitted.
    for i in 1..=128u64 {
        staged(&mut host, peer, &J, i * 25);
    }

    // Step 2: 4,097 bytes is over the size cap and the frame room is full.
    assert_eq!(
        refused(&mut host, peer, &k_plus(), 3_225),
        RejectionCode::FrameTooLarge,
        "R4 step 2: the size cap is checked before queue room"
    );

    // Step 3 control: one byte smaller is a room refusal instead.
    assert_eq!(
        refused(&mut host, peer, &k(), 3_225),
        RejectionCode::QueueFull,
        "R4 step 3: one byte smaller flips the code to QueueFull"
    );
}
