//! Unit tests of `host.rs`, one child file per group (F0d-1).

use super::*;

use super::frames::{commit_v3_stage, map_codec, queue_samples};
use super::receipts::{code, receipt_op_v3, refusal_code, trusted_status};
use super::records::build_host_record;
use super::resolve::lane_of;
use crate::capture::{
    HostOp, HostRecord, MAX_CAPTURE_BYTES, MAX_CAPTURE_RECORDS, MAX_CAPTURE_RECORD_BYTES,
    MAX_HOST_RECORD_BYTES, MAX_NEW_EVENTS_PER_COMMAND_RT,
};
use crate::host_v3::{host_facts_image, outbox_fits, Gate, OutboxEntry, Throttle};
use crate::nav::area_mesh;
use crpg_net::codec::CodecError;
use crpg_net::codec_transfer;
use crpg_net::codec_v2;
use crpg_net::codec_v3;
use crpg_net::codec_v4;
use crpg_net::facts_v3::clock_op;
use crpg_net::movement_v4::{MoveDown, MoveOutcome as MoveVerdict};
use crpg_net::projection_v3::EventCandidate as EventCandidateV3;
use crpg_net::protocol::{RejectionCode, LANE_COMBAT, MAX_DELTA_OPS};
use crpg_net::protocol_resume::{ConnectionFence, ResumeRejection, ResumeRequest};
use crpg_net::protocol_transfer::{HealthFact, TransferDown, TransferId, TransferUp, TurnFact};
use crpg_net::protocol_v3::{
    DeltaOp as DeltaOpV3, IntentBody as IntentBodyV3, IntentFrame as IntentFrameV3, PauseRights,
    POLICY_CLOCK_HEARTBEAT_TICKS,
};
use crpg_net::protocol_v4::{DeltaOp as DeltaOpV4, IntentFrame as IntentFrameV4, Point};
use crpg_net::transfer_v3;
use crpg_sim::{history_hash, HistoryEnvelope, HistoryEvent, MAX_HISTORY_EVENTS, MAX_HISTORY_PAGE};
use std::collections::BTreeSet;

mod g00_basics;
mod g01_session_defence;
mod g02_read_api;
mod g03_host_records;
mod g04_event_pages;
mod g05_v3_outbox;
mod g06_v3_survivors;
mod g07_v3_codes_fencing;
mod g08_v3_review_survivors;
mod g09_throttle;
mod g10_throttle_survivors;
mod g11_move_gaps;
mod g12_plan_v4_stage;
mod g13_plan_v4_survivors;
mod g14_samples_egress;
mod g15_move_survivors;
mod g16_grace_a;
mod g17_grace_b;
mod g18_move_round_survivors;
mod g19_lane1_reset;
mod g20_accepted_evidence;
mod g21_operation_entry;
mod g22_operation_entry_contract;
mod g23_intent_vocabulary;
mod g24_intent_vocabulary_contract;
mod g25_bootstrap;
mod g28_campaign;
mod g40_v5_session;
mod g41_v5_session_contract;
mod g43_v5_session_gaps;

use self::g01_session_defence::{ack_all, eid, fixture_host, full_grants, hide_b};
use self::g02_read_api::net;
use self::g03_host_records::{
    all_actors, host_fixture_value, intent, round_started, v2_host, RECORD_BOUND,
};
use self::g04_event_pages::timer_settings;
use self::g05_v3_outbox::{drained_v3_host, logged, outbox_len, staging_evidence, v3_facts};
use self::g06_v3_survivors::load_sizes;
use self::g07_v3_codes_fencing::v3_intent;
use self::g08_v3_review_survivors::envelope;
use self::g11_move_gaps::{bind_v4, moved_envelope, mv_host, mv_value};
use self::g12_plan_v4_stage::plan_v4_stage_of;
use self::g14_samples_egress::v4_host_with_log;
use self::g16_grace_a::{empty_control, resume_proof, resume_request};
use self::g17_grace_b::resume_denied;
use super::receipts::trusted_code;
