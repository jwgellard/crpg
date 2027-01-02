//! Lane-0 ingestion, the admission pipeline and rejections (F0d-2: moved out of `host.rs`, text unchanged).

use crate::host_v3::Gate;
use crate::nav::plan_route;
use crpg_core::Fx16_16;
use crpg_net::codec::{self, CodecError};
use crpg_net::codec_v2;
use crpg_net::codec_v3;
use crpg_net::codec_v4;
use crpg_net::protocol::{
    IntentBody, IntentFrame, ReceiptStatus, RejectionCode, LANE_COMBAT, MAX_INTENT_FRAME_BYTES,
    POLICY_OBSERVED_TICK_WINDOW, SEQ_LAST,
};
use crpg_net::protocol_v3::{
    DeltaFrame as DeltaFrameV3, IntentFrame as IntentFrameV3, PauseReason,
    ReceiptStatus as ReceiptV3, RejectionCode as CodeV3,
};
use crpg_net::protocol_v4::{
    DeltaOp as DeltaOpV4, IntentBody as IntentBodyV4, IntentFrame as IntentFrameV4,
};
use crpg_net::protocol_v5::{OperationResult, OperationStatus};
use crpg_sim::{
    validate_action, validate_move, CombatAction, CombatError, EncounterMode, HistoryError,
    MoveError, MoveRoute, OperationRefusal, RouteTag,
};

use super::{
    Accepted, AdmissionResult, Approach, CacheEntry, Decoded, Frame, Host, HostError,
    IngestDisposition, Intent, IntentHeader, LoggedFrame, PeerHandle, ProtocolSelection,
    PumpSummary, Resolved, Session, StagedCommand, Step,
};

use super::frames::{encode_frame, map_codec, push_frames, V3_ENCODE};
use super::operation::{as_performed, OperationAuthority, OperationRejection};
use super::receipts::{
    cache_insert, code, receipt_gate, receipt_op, receipt_op_v3, record_throttle, refusal_code,
    trusted_status, try_consume_failure,
};
use super::resolve::{approachable, body_v3, resolve_action, resolve_v3};
use super::v5;

impl Host {
    // -- ingress and admission ---------------------------------------------

    /// Byte-level admission: host open, time monotonic, peer bound, intent
    /// rate budgets, frame cap, then per-peer and host ingress room. Never
    /// decodes and never consumes lane sequence.
    pub fn ingest(
        &mut self,
        peer: PeerHandle,
        bytes: &[u8],
        now_ms: u64,
    ) -> Result<IngestDisposition, HostError> {
        if self.closed {
            return Err(HostError::Closed);
        }
        self.check_time(now_ms)?;
        self.last_now_ms = now_ms;
        let refuse = |code| {
            Ok(IngestDisposition::Refused {
                status: ReceiptStatus::Rejected(code),
            })
        };
        let Some(session) = self.sessions.get_mut(&peer) else {
            return refuse(RejectionCode::Unauthenticated);
        };
        // Both budgets deduct per attempt, retries and invalid attempts
        // included, so neither short-circuits the other.
        let frames_ok = session.intent_frames.consume(now_ms, 1);
        let bytes_ok = session.intent_bytes.consume(now_ms, bytes.len() as u64);
        if !frames_ok || !bytes_ok {
            return refuse(RejectionCode::RateLimited);
        }
        if bytes.len() > MAX_INTENT_FRAME_BYTES {
            return refuse(RejectionCode::FrameTooLarge);
        }
        let caps = self.ingress_caps;
        if session.ingress_frames + 1 > caps.per_peer_frames
            || session.ingress_bytes + bytes.len() > caps.per_peer_bytes
            || self.ingress.len() + 1 > caps.host_frames
            || self.ingress_bytes + bytes.len() > caps.host_bytes
        {
            return refuse(RejectionCode::QueueFull);
        }
        session.ingress_frames += 1;
        session.ingress_bytes += bytes.len();
        self.ingress_bytes += bytes.len();
        self.ingress.push_back(StagedCommand {
            peer,
            bytes: bytes.to_vec(),
        });
        Ok(IngestDisposition::Staged)
    }

    /// Drains staged commands FIFO through the §3 pipeline, stopping at the
    /// first head whose reservation fails (it stays staged). After shutdown
    /// returns an empty summary.
    pub fn pump(&mut self, now_ms: u64) -> Result<PumpSummary, HostError> {
        let mut summary = PumpSummary::empty();
        if self.closed {
            return Ok(summary);
        }
        self.check_time(now_ms)?;
        self.last_now_ms = now_ms;
        self.sweep_graces(now_ms);
        while let Some(staged) = self.ingress.pop_front() {
            self.release_ingress(&staged);
            match self.admit(&staged, now_ms)? {
                Step::Removed { result, dropped } => {
                    summary.admitted += 1;
                    match result.status {
                        ReceiptStatus::Applied => summary.applied += 1,
                        ReceiptStatus::Rejected(_) => summary.rejected += 1,
                    }
                    if dropped {
                        summary.dropped_replies += 1;
                    }
                    summary.results.push(result);
                }
                Step::Blocked => {
                    let seq = self
                        .decode(staged.peer, &staged.bytes)
                        .ok()
                        .map(|frame| frame.header_seq());
                    summary.backpressured = 1;
                    summary.results.push(AdmissionResult {
                        peer: staged.peer,
                        seq,
                        status: ReceiptStatus::Rejected(RejectionCode::QueueFull),
                        cached: false,
                        retained_in_ingress: true,
                    });
                    self.restage_front(staged);
                    break;
                }
            }
        }
        Ok(summary)
    }

    fn release_ingress(&mut self, staged: &StagedCommand) {
        self.ingress_bytes -= staged.bytes.len();
        if let Some(session) = self.sessions.get_mut(&staged.peer) {
            session.ingress_frames -= 1;
            session.ingress_bytes -= staged.bytes.len();
        }
    }

    fn restage_front(&mut self, staged: StagedCommand) {
        self.ingress_bytes += staged.bytes.len();
        if let Some(session) = self.sessions.get_mut(&staged.peer) {
            session.ingress_frames += 1;
            session.ingress_bytes += staged.bytes.len();
        }
        self.ingress.push_front(staged);
    }

    /// Decodes with the session's codec: v4 for a session bound with
    /// `bind_v4_peer`, v3 for `bind_v3_peer`, else the host-wide v1/v2
    /// (T141d D-1, T037b B-2). A peer with no session decodes with the
    /// host-wide codec (and is then `SessionExpired`).
    fn decode(&self, peer: PeerHandle, bytes: &[u8]) -> Result<Decoded, CodecError> {
        if let Some(session) = self.sessions.get(&peer) {
            if let Some(v3) = session.v3.as_ref() {
                if v3.v5 {
                    return v5::decode(bytes);
                }
                if v3.v4.is_some() {
                    let frame = codec_v4::decode_intent(bytes)?;
                    return Ok(Decoded::V4(Frame {
                        epoch: frame.epoch,
                        seq: frame.seq,
                        observed_tick: frame.observed_tick,
                        actor: frame.actor,
                        body: frame.body,
                    }));
                }
                let frame = codec_v3::decode_intent(bytes)?;
                return Ok(Decoded::V4(Frame {
                    epoch: frame.epoch,
                    seq: frame.seq,
                    observed_tick: frame.observed_tick,
                    actor: frame.actor,
                    body: frame.body.into(),
                }));
            }
        }
        let frame = match self.config.protocol {
            ProtocolSelection::V1 => codec::decode_intent(bytes),
            ProtocolSelection::V2 => codec_v2::decode_intent(bytes),
        }?;
        Ok(Decoded::V4(Frame {
            epoch: frame.epoch,
            seq: frame.seq,
            observed_tick: frame.observed_tick,
            actor: frame.actor,
            body: match frame.body {
                IntentBody::DeclareAction { ability, target } => {
                    IntentBodyV4::DeclareAction { ability, target }
                }
                IntentBody::EndTurn => IntentBodyV4::EndTurn,
            },
        }))
    }

    /// The canonical bytes of `frame` in its session's codec (D-1); the raw
    /// bytes when the frame cannot be re-encoded.
    fn canonical(&self, v3: bool, v4: bool, frame: &Frame, raw: &[u8]) -> Vec<u8> {
        let encoded = if v4 {
            codec_v4::encode_intent(&IntentFrameV4 {
                epoch: frame.epoch,
                lane: LANE_COMBAT,
                seq: frame.seq,
                observed_tick: frame.observed_tick,
                actor: frame.actor,
                body: frame.body,
            })
        } else if v3 {
            let Some(body) = body_v3(frame.body) else {
                return raw.to_vec();
            };
            codec_v3::encode_intent(&IntentFrameV3 {
                epoch: frame.epoch,
                lane: LANE_COMBAT,
                seq: frame.seq,
                observed_tick: frame.observed_tick,
                actor: frame.actor,
                body,
            })
        } else {
            let body = match frame.body {
                IntentBodyV4::DeclareAction { ability, target } => {
                    IntentBody::DeclareAction { ability, target }
                }
                IntentBodyV4::EndTurn => IntentBody::EndTurn,
                _ => return raw.to_vec(),
            };
            let legacy = IntentFrame {
                epoch: frame.epoch,
                lane: LANE_COMBAT,
                seq: frame.seq,
                observed_tick: frame.observed_tick,
                actor: frame.actor,
                body,
            };
            match self.config.protocol {
                ProtocolSelection::V1 => codec::encode_intent(&legacy),
                ProtocolSelection::V2 => codec_v2::encode_intent(&legacy),
            }
        };
        encoded.unwrap_or_else(|_| raw.to_vec())
    }

    /// The §3 pipeline for one removed head command.
    fn admit(&mut self, staged: &StagedCommand, now_ms: u64) -> Result<Step, HostError> {
        let peer = staged.peer;
        let removed = |seq, status, cached| Step::Removed {
            result: AdmissionResult {
                peer,
                seq,
                status,
                cached,
                retained_in_ingress: false,
            },
            dropped: false,
        };
        // 1. Decode with the session's codec; identity code map.
        let decoded = match self.decode(peer, &staged.bytes) {
            Ok(decoded) => decoded,
            Err(error) => {
                return Ok(removed(
                    None,
                    ReceiptStatus::Rejected(map_codec(error)),
                    false,
                ));
            }
        };
        let frame_seq = decoded.header_seq();
        let seq = Some(frame_seq);
        // 2. Session epoch of the staged peer.
        let Some(session) = self.sessions.get(&peer) else {
            return Ok(removed(
                seq,
                ReceiptStatus::Rejected(RejectionCode::SessionExpired),
                false,
            ));
        };
        if decoded.header_epoch() != session.epoch {
            return Ok(removed(
                seq,
                ReceiptStatus::Rejected(RejectionCode::SessionExpired),
                false,
            ));
        }
        let v3 = session.v3.is_some();
        let v4 = session
            .v3
            .as_ref()
            .is_some_and(|session| session.v4.is_some());
        // 3. Seq/cache, cache-first.
        let canonical = match &decoded {
            _ if v5::is_v5(session) => v5::canonical(&decoded, &staged.bytes),
            Decoded::V4(frame) => self.canonical(v3, v4, frame, &staged.bytes),
            Decoded::Operation(_) => staged.bytes.clone(),
        };
        if let Some(entry) = session.cache.iter().find(|entry| entry.seq == frame_seq) {
            if entry.canonical == canonical {
                return self.cache_hit(peer, frame_seq, now_ms);
            }
            self.fence(peer);
            return Ok(removed(
                seq,
                ReceiptStatus::Rejected(RejectionCode::SeqConflict),
                false,
            ));
        }
        if session.next_new_seq > SEQ_LAST {
            return Ok(removed(
                seq,
                ReceiptStatus::Rejected(RejectionCode::SeqExhausted),
                false,
            ));
        }
        if frame_seq > session.next_new_seq {
            return Ok(removed(
                seq,
                ReceiptStatus::Rejected(RejectionCode::SeqGap),
                false,
            ));
        }
        if frame_seq < session.next_new_seq {
            return Ok(removed(
                seq,
                ReceiptStatus::Rejected(RejectionCode::StaleSeq),
                false,
            ));
        }
        // 4. Freshness against the server tick.
        let server_tick = self.server_tick();
        let mut terminal: Option<(CodeV3, Option<CombatError>)> = None;
        let observed_tick = decoded.observed_tick();
        if observed_tick > server_tick {
            terminal = Some((RejectionCode::FutureTick.into(), None));
        } else if observed_tick < server_tick.saturating_sub(POLICY_OBSERVED_TICK_WINDOW) {
            terminal = Some((RejectionCode::StaleTick.into(), None));
        }
        // 5. Mapping / ownership / disclosure-gated identity (D-2).
        let mut resolved = None;
        // V-7: the status a refused operation frame answers with, when its
        // refusal came from the operation's own resolution (Reading 5).
        let mut answer: Option<OperationStatus> = None;
        if terminal.is_none() {
            let found = match (&decoded, &session.v3) {
                (Decoded::V4(frame), Some(v3_session)) => {
                    resolve_v3(self.held().world(), session, v3_session, frame)
                }
                (Decoded::V4(frame), None) => {
                    resolve_action(session, frame).ok_or(CodeV3::NotAuthorized)
                }
                // Reading 4: a preview is answered by the wrapped receipt,
                // rejected `UnknownMessage`, before anything is resolved.
                (Decoded::Operation(frame), _) if frame.preview => Err(CodeV3::UnknownMessage),
                (Decoded::Operation(frame), Some(v3_session)) => v5::resolve(
                    self.held().world(),
                    &self.registry,
                    session,
                    v3_session,
                    frame,
                )
                .map_err(|status| {
                    let code = v5::receipt_code(&status);
                    answer = Some(status);
                    code
                }),
                // An operation frame decodes only on a v5 session.
                (Decoded::Operation(_), None) => Err(CodeV3::NotAuthorized),
            };
            match found {
                Ok(found) => resolved = Some(found),
                Err(code) => terminal = Some((code, None)),
            }
        }
        // V-5a: a refusal of a resolved combat call is `[1, 7, 0]`.
        let combat_answer = decoded.header_answers().then(v5::combat_refusal);
        // Gameplay class through sim's single legality source (no copy).
        // B-3 (T166b): a v4 real-time strike whose only failure is
        // `OutOfRange` is an approach, not a refusal (D82a).
        // E-3 (T166e): a v4 turn-based one is one `DeclareMove` to the walk's
        // point, then the strike as a host action once it is legal.
        let mut approach: Option<CombatAction> = None;
        let mut turn_strike: Option<CombatAction> = None;
        let mut turned: Option<([Fx16_16; 3], CombatAction)> = None;
        if let Some(Resolved {
            combat: Some(action),
            ..
        }) = &resolved
        {
            if let Err(error) = validate_action(self.held().world(), action) {
                let window = self.held().world().combat().is_some_and(|combat| {
                    combat.mode == EncounterMode::RealTime
                        && combat
                            .clock
                            .is_some_and(|clock| clock.elapsed < crpg_sim::RT_CLOCK_MAX)
                });
                let turn_based = self
                    .held()
                    .world()
                    .combat()
                    .is_some_and(|combat| combat.mode == EncounterMode::TurnBased);
                let walk = if v4 && turn_based && self.nav.is_some() {
                    self.turn_approach(action)
                } else {
                    None
                };
                if let Some(destination) = walk {
                    turned = Some((destination, *action));
                } else if v4
                    && window
                    && self.nav.is_some()
                    && approachable(self.held().world(), action)
                {
                    approach = Some(*action);
                } else {
                    terminal = Some((refusal_code(v3, &error), Some(error)));
                }
            }
        }
        if let Some((destination, action)) = turned {
            if let Some(resolved) = resolved.as_mut() {
                resolved.intent = Intent::Move(destination);
                resolved.combat = None;
            }
            turn_strike = Some(action);
        }
        // C-2 (Reading 19): a `DeclareMove` checks the turn, then plans its
        // route, then validates the move; steps 2 and 3 leave
        // `last_combat_error` unchanged. Only an accepted class reaches the
        // reservation with the route kept for execution.
        let mut move_route: Option<MoveRoute> = None;
        if let Some(Resolved {
            actor,
            intent: Intent::Move(destination),
            ..
        }) = &resolved
        {
            let actor = *actor;
            match validate_action(self.held().world(), &CombatAction::EndTurn { actor }) {
                Err(error) => terminal = Some((code(&error), Some(error))),
                Ok(()) => match plan_route(
                    self.nav.as_ref(),
                    self.held().world(),
                    actor,
                    *destination,
                    RouteTag(frame_seq),
                ) {
                    Err(_) => terminal = Some((CodeV3::IllegalAction, None)),
                    Ok(route) => match validate_move(self.held().world(), actor, &route) {
                        Err(MoveError::Combat(error)) => {
                            terminal = Some((code(&error), Some(error)))
                        }
                        Err(_) => terminal = Some((CodeV3::IllegalAction, None)),
                        Ok(_) => move_route = Some(route),
                    },
                },
            }
        }
        // 6. Reservation, then 7–8 execution and commit.
        match (terminal, resolved) {
            (Some((code, error)), resolved) => {
                let answer = answer.or_else(|| resolved.and(combat_answer));
                self.reject(peer, &decoded, canonical, code, error, now_ms, !v3, answer)
            }
            (None, Some(resolved)) => {
                if !self.accepted_room()? {
                    return Ok(Step::Blocked);
                }
                let before = self.held().last_sequence();
                // B-3 (T166b): an approach clears the actor's standing order
                // (Reading 7), keeps itself in host state, and commits with no
                // order given yet.
                if let Some(
                    action @ CombatAction::UseAbility {
                        actor,
                        ability,
                        target,
                    },
                ) = approach
                {
                    let standing = self
                        .held()
                        .world()
                        .combatants()
                        .get(actor)
                        .is_some_and(|state| state.order().is_some());
                    if standing {
                        let entered = self.enter_operation(
                            OperationAuthority::Peer(peer),
                            &CombatAction::Stop { actor }.to_operation(),
                        );
                        match as_performed(entered)? {
                            Ok(_) => {}
                            Err(HistoryError::Combat(error)) => {
                                let code = refusal_code(v3, &error);
                                return self.reject(
                                    peer,
                                    &decoded,
                                    canonical,
                                    code,
                                    Some(error),
                                    now_ms,
                                    false,
                                    combat_answer.clone(),
                                );
                            }
                            Err(_) => return Ok(Step::Blocked),
                        }
                    }
                    self.approaches.insert(
                        actor,
                        Approach {
                            peer,
                            ability,
                            target,
                            ordered: false,
                            moves_from: self.next_move_order,
                        },
                    );
                    self.commit_accepted(
                        peer,
                        &decoded,
                        canonical,
                        &Accepted::from_combat(&action, None),
                        before,
                    )?;
                    return Ok(removed(seq, ReceiptStatus::Applied, false));
                }
                let accepted = match &resolved.intent {
                    // V-5: a v5 operation that is not a combat built-in. The
                    // entry's refusal is the one answer; a capacity failure
                    // commits nothing and stays retryable (V-7).
                    Intent::Operation(operation) if resolved.combat.is_none() => {
                        match self.enter_operation(OperationAuthority::Peer(peer), operation) {
                            Ok(accepted) => accepted,
                            Err(OperationRejection::Sim(OperationRefusal::Commit(
                                HistoryError::SequenceExhausted
                                | HistoryError::EventLimit
                                | HistoryError::ByteLimit,
                            ))) => return Ok(Step::Blocked),
                            Err(rejection) => {
                                let status = v5::status_of_rejection(&rejection);
                                let code = v5::receipt_code(&status);
                                return self.reject(
                                    peer,
                                    &decoded,
                                    canonical,
                                    code,
                                    None,
                                    now_ms,
                                    false,
                                    Some(status),
                                );
                            }
                        }
                    }
                    Intent::Operation(operation) => {
                        let entered =
                            self.enter_operation(OperationAuthority::Peer(peer), operation);
                        match as_performed(entered)? {
                            Ok(accepted) => accepted,
                            // Unreachable after validate_action; committed under
                            // the accepted reservation, which is a superset.
                            Err(HistoryError::Combat(error)) => {
                                let code = refusal_code(v3, &error);
                                return self.reject(
                                    peer,
                                    &decoded,
                                    canonical,
                                    code,
                                    Some(error),
                                    now_ms,
                                    false,
                                    combat_answer.clone(),
                                );
                            }
                            // Sim capacity failures commit nothing: retryable.
                            Err(_) => return Ok(Step::Blocked),
                        }
                    }
                    // A mode request reserves the accepted class; the sim's
                    // refusal commits a rejection under that reservation (D-3).
                    Intent::Mode(mode) => {
                        match self.with_area(|history| history.request_mode(*mode)) {
                            Ok(()) => Accepted::Control {
                                actor: resolved.actor,
                            },
                            Err(HistoryError::Combat(error)) => {
                                let code = refusal_code(v3, &error);
                                return self.reject(
                                    peer,
                                    &decoded,
                                    canonical,
                                    code,
                                    Some(error),
                                    now_ms,
                                    false,
                                    combat_answer.clone(),
                                );
                            }
                            Err(_) => return Ok(Step::Blocked),
                        }
                    }
                    // C-3: an accepted turn-based move pays, journals its one
                    // `Moved` and clears the route; the record carries no
                    // returned outcome (`capture_outcome(None, ..)`).
                    Intent::Move(_) => {
                        let route = move_route.expect("a checked move keeps its route");
                        match self.with_area(|history| history.perform_move(resolved.actor, &route))
                        {
                            Ok(_) => Accepted::Control {
                                actor: resolved.actor,
                            },
                            Err(HistoryError::Move(MoveError::Combat(error))) => {
                                let code = code(&error);
                                return self.reject(
                                    peer,
                                    &decoded,
                                    canonical,
                                    code,
                                    Some(error),
                                    now_ms,
                                    false,
                                    combat_answer.clone(),
                                );
                            }
                            Err(HistoryError::Move(_)) => {
                                return self.reject(
                                    peer,
                                    &decoded,
                                    canonical,
                                    CodeV3::IllegalAction,
                                    None,
                                    now_ms,
                                    false,
                                    combat_answer.clone(),
                                );
                            }
                            // Sim capacity failures commit nothing: retryable.
                            Err(_) => return Ok(Step::Blocked),
                        }
                    }
                    // Pause and unpause cannot fail (D-5).
                    Intent::Pause => {
                        if self.paused.is_none() {
                            self.set_paused(PauseReason::Player);
                        }
                        Accepted::Control {
                            actor: resolved.actor,
                        }
                    }
                    Intent::Unpause => {
                        if self.paused.take().is_some() {
                            self.resume_timer();
                        }
                        Accepted::Control {
                            actor: resolved.actor,
                        }
                    }
                };
                self.commit_accepted(peer, &decoded, canonical, &accepted, before)?;
                // E-3 (T166e): the strike follows its move at once as a host
                // action, with its own record, only when the move brought it
                // into reach (D82b (a)). The entry cannot have survived the
                // rewrite, so it is removed explicitly.
                if let Some(strike) = turn_strike {
                    if validate_action(self.held().world(), &strike).is_ok() {
                        let _ = self.host_action(&strike);
                    }
                    self.approaches.remove(&resolved.actor);
                }
                // B-4 (a): any other accepted action ends its actor's approach,
                // unless it is the entry's own ability and target, which keeps
                // the chase (Reading 10).
                if let Some(action) = resolved.combat {
                    let same = self.approaches.get(&resolved.actor).is_some_and(|entry| {
                        matches!(action, CombatAction::UseAbility { ability, target, .. }
                            if entry.ability == ability && entry.target == target)
                    });
                    if same {
                        if let Some(entry) = self.approaches.get_mut(&resolved.actor) {
                            entry.ordered = true;
                        }
                    } else {
                        self.approaches.remove(&resolved.actor);
                    }
                }
                Ok(removed(seq, ReceiptStatus::Applied, false))
            }
            (None, None) => Err(HostError::Invariant("admission without action or terminal")),
        }
    }

    /// Commits a terminal rejection and builds its result. A v1/v2 session's
    /// receipt must fit its egress room (`block`, else the head stays staged);
    /// a v3 session never blocks: its receipt is logged when it fits and
    /// dropped otherwise, and the client's retry recovers it (Reading 12).
    /// `answer` is `None` for today's receipt; `Some(status)` sends a v5
    /// `OperationResult` with that status in the receipt's place (V-7), under
    /// the same egress gate, failure spend and `last_combat_error`.
    #[allow(clippy::too_many_arguments)]
    fn reject(
        &mut self,
        peer: PeerHandle,
        frame: &impl IntentHeader,
        canonical: Vec<u8>,
        code: CodeV3,
        error: Option<CombatError>,
        now_ms: u64,
        block: bool,
        answer: Option<OperationStatus>,
    ) -> Result<Step, HostError> {
        let server_tick = self.server_tick();
        let frame_seq = frame.header_seq();
        let status = ReceiptV3::Rejected(code);
        let session = self.sessions.get(&peer).expect("bound by caller");
        let receipt =
            self.receipt_frame(session, frame_seq, server_tick, status, answer.as_ref())?;
        let fits = self.room(session, std::slice::from_ref(&receipt));
        let receipt = if session.v3.is_some() {
            // The throttle decides too (D-6, E-2): a receipt is one delta
            // frame, so it counts toward the in-flight allowance.
            let gate = receipt_gate(session, server_tick, receipt.bytes.len());
            if gate == Gate::Over {
                self.close_throttle(peer);
            }
            (fits && gate == Gate::Open).then_some(receipt)
        } else if block && !session.resync_pending && !fits {
            return Ok(Step::Blocked);
        } else {
            Some(receipt)
        };
        if let Some(error) = error {
            self.last_combat_error = Some(error);
        }
        let dropped = self.commit_rejection(
            peer,
            (frame.header_epoch(), frame_seq),
            canonical,
            (status, answer),
            server_tick,
            receipt,
            now_ms,
        )?;
        Ok(Step::Removed {
            result: AdmissionResult {
                peer,
                seq: Some(frame_seq),
                status: trusted_status(status),
                cached: false,
                retained_in_ingress: false,
            },
            dropped,
        })
    }

    /// Cache hit: return the retained outcome without re-execution and make
    /// sure the receipt is deliverable.
    fn cache_hit(&mut self, peer: PeerHandle, seq: u64, now_ms: u64) -> Result<Step, HostError> {
        let session = self.sessions.get(&peer).expect("bound by caller");
        let entry = session
            .cache
            .iter()
            .find(|entry| entry.seq == seq)
            .expect("hit by caller");
        let status = entry.status;
        let answer = entry.answer.clone();
        let deliverable = entry.receipt.is_some_and(|(generation, ordinal)| {
            generation == session.generation && ordinal > session.delivered
        });
        let mut dropped = false;
        if !deliverable && !session.resync_pending {
            let frame =
                self.receipt_frame(session, seq, entry.processed_tick, status, answer.as_ref())?;
            // Best effort under the egress caps: a cache hit reserves nothing,
            // and the sender's next identical retry recovers the receipt.
            // A v3 session's receipt is also a throttled delta frame (E-2).
            let gate = receipt_gate(session, self.server_tick(), frame.bytes.len());
            if gate == Gate::Over {
                self.close_throttle(peer);
            }
            let session = self.sessions.get(&peer).expect("bound by caller");
            if gate == Gate::Open && self.room(session, std::slice::from_ref(&frame)) {
                let tick = self.server_tick();
                let session = self.sessions.get_mut(&peer).expect("bound by caller");
                let spend = match status {
                    ReceiptV3::Applied => true,
                    ReceiptV3::Rejected(_) => {
                        try_consume_failure(session, now_ms, frame.bytes.len())
                    }
                };
                if spend {
                    let generation = session.generation;
                    let ordinal = session.next_ordinal;
                    let len = frame.bytes.len();
                    push_frames(&mut self.egress_bytes, session, vec![frame])?;
                    record_throttle(session, tick, len);
                    let entry = session
                        .cache
                        .iter_mut()
                        .find(|entry| entry.seq == seq)
                        .expect("hit by caller");
                    entry.receipt = Some((generation, ordinal));
                } else {
                    dropped = true;
                }
            }
        }
        Ok(Step::Removed {
            result: AdmissionResult {
                peer,
                seq: Some(seq),
                status: trusted_status(status),
                cached: true,
                retained_in_ingress: false,
            },
            dropped,
        })
    }

    /// Builds the originator's receipt-only frame at its next delivery seq,
    /// in the session's wire (v3 sessions carry the exact code).
    fn receipt_frame(
        &self,
        session: &Session,
        seq: u64,
        processed_tick: u64,
        status: ReceiptV3,
        answer: Option<&OperationStatus>,
    ) -> Result<LoggedFrame, HostError> {
        let bytes = if session.v3.is_some() {
            let op = receipt_op_v3(session.epoch, seq, processed_tick, status);
            if session.v3.as_ref().is_some_and(|v3| v3.v4.is_some()) {
                // V-7: an answered operation's one reply is its result.
                let (ops, result) = match answer {
                    Some(status) => (
                        Vec::new(),
                        Some(OperationResult {
                            epoch: session.epoch,
                            seq,
                            tick: processed_tick,
                            status: status.clone(),
                        }),
                    ),
                    None => (vec![DeltaOpV4::V3(op)], None),
                };
                v5::encode_delta(
                    v5::is_v5(session),
                    self.server_tick(),
                    session.next_event_seq,
                    ops,
                    result,
                )
                .map_err(|_| HostError::Invariant(V3_ENCODE))?
            } else {
                codec_v3::encode_delta(&DeltaFrameV3 {
                    lane: LANE_COMBAT,
                    server_tick: self.server_tick(),
                    event_seq: session.next_event_seq,
                    ops: vec![op],
                })
                .map_err(|_| HostError::Invariant(V3_ENCODE))?
            }
        } else {
            let ops = vec![receipt_op(
                session.epoch,
                seq,
                processed_tick,
                trusted_status(status),
            )];
            encode_frame(
                self.config.protocol,
                self.server_tick(),
                session.next_event_seq,
                &ops,
            )?
        };
        Ok(LoggedFrame {
            ordinal: 0,
            event_seq: Some(session.next_event_seq),
            bytes,
        })
    }

    /// Commits a terminal rejection: sequence, cache, receipt subject to the
    /// failure budgets. `receipt` is `None` when a v3 session had no room for
    /// it. Returns whether the reply was dropped by a budget.
    #[allow(clippy::too_many_arguments)]
    fn commit_rejection(
        &mut self,
        peer: PeerHandle,
        header: ([u8; 16], u64),
        canonical: Vec<u8>,
        (status, answer): (ReceiptV3, Option<OperationStatus>),
        processed_tick: u64,
        receipt: Option<LoggedFrame>,
        now_ms: u64,
    ) -> Result<bool, HostError> {
        let v3 = self
            .sessions
            .get(&peer)
            .is_some_and(|session| session.v3.is_some());
        let v4 = self
            .sessions
            .get(&peer)
            .and_then(|session| session.v3.as_ref())
            .is_some_and(|session| session.v4.is_some());
        let (epoch, seq) = header;
        let v5 = self.sessions.get(&peer).is_some_and(v5::is_v5);
        let template = self.receipt_template_len(
            (v3, v4, v5),
            epoch,
            seq,
            processed_tick,
            status,
            answer.as_ref(),
        )?;
        let session = self.sessions.get_mut(&peer).expect("bound by caller");
        session.next_new_seq = seq + 1;
        let mut entry = CacheEntry {
            seq,
            bytes: canonical.len() + template,
            canonical,
            status,
            processed_tick,
            answer,
            receipt: None,
        };
        // A pending resync stages the fresh state first; the sender's retry
        // recovers this receipt afterwards (like the accepted path).
        let dropped = match receipt {
            _ if session.resync_pending => false,
            None => false,
            Some(receipt) => {
                if try_consume_failure(session, now_ms, receipt.bytes.len()) {
                    entry.receipt = Some((session.generation, session.next_ordinal));
                    let len = receipt.bytes.len();
                    push_frames(&mut self.egress_bytes, session, vec![receipt])?;
                    record_throttle(session, processed_tick, len);
                    false
                } else {
                    true
                }
            }
        };
        cache_insert(session, entry);
        Ok(dropped)
    }
}
