//! T042c1 hostile-server suite (client side): the welcome, close-code,
//! certificate-chain, stream-reset and datagram-envelope refusals a real
//! hostile QUIC server can produce, all against a raw quinn server on IPv4
//! loopback (`channel.rs`'s `RawServer` shape, plus the `/3` and chain
//! builders), through the public `crpg_net_quic` API.
//!
//! Waits are the rig's 30 s guards, never oracles. Every refusal has its
//! honest control on the same endpoint. No `#[should_panic]`: each row ends
//! in its exact documented result, never a panic, never partial state.
#![allow(dead_code)] // The raw server and helpers are shared across every row.

#[path = "support/quic_rig.rs"]
mod quic_rig;

use std::net::SocketAddr;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crpg_net_quic::{
    Channel, ClientConfig, ClientLimits, CloseCode, CloseReason, ConnectError, Framing,
    HandshakeError, Hello, QuicClient, Welcome, ALPN_LANE0_V1, ALPN_LANE0_V2, ALPN_LANE0_V3,
};
use quic_rig::*;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};

/// `E1` = `[0x01; 16]`, `EF` = `[0xFF; 16]`: the epoch is opaque, any 16 bytes.
const E1: [u8; 16] = [0x01; 16];
const EF: [u8; 16] = [0xFF; 16];

/// A client connect running on its own thread.
type Connect = JoinHandle<Result<QuicClient, ConnectError>>;

/// Spawns a `/2` connect on its own thread.
fn connect_framed_async(
    config: ClientConfig,
    server: SocketAddr,
    hello: Hello,
    framing: Framing,
) -> Connect {
    std::thread::spawn(move || QuicClient::connect_framed(config, server, &hello, framing))
}

/// Spawns a `/3` movement connect on its own thread.
fn connect_movement_async(config: ClientConfig, server: SocketAddr, hello: Hello) -> Connect {
    std::thread::spawn(move || QuicClient::connect_movement(config, server, &hello))
}

/// Raw read of exactly `n` bytes under the 30 s guard.
fn raw_read_exact(rt: &RawRuntime, recv: &mut quinn::RecvStream, n: usize) -> Vec<u8> {
    let mut buf = vec![0u8; n];
    rt.run(async {
        tokio::time::timeout(DEADLINE, recv.read_exact(&mut buf))
            .await
            .expect("deadline: raw read")
            .expect("raw read");
    });
    buf
}

/// A raw quinn server on `loopback()` with the fixture cert, TLS 1.3/ring
/// and `alpns` in order (copied from `channel.rs`'s `RawServer`).
struct RawServer {
    rt: RawRuntime,
    endpoint: quinn::Endpoint,
}

fn raw_server(alpns: &[&[u8]]) -> RawServer {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let cert = CertificateDer::from(SERVER_A_CERT.to_vec());
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(SERVER_A_KEY.to_vec()));
    let mut tls = rustls::ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .expect("tls13")
        .with_no_client_auth()
        .with_single_cert(vec![cert], key)
        .expect("raw server identity");
    tls.alpn_protocols = alpns.iter().map(|alpn| alpn.to_vec()).collect();
    let crypto = quinn::crypto::rustls::QuicServerConfig::try_from(tls).expect("quic tls");
    let config = quinn::ServerConfig::with_crypto(Arc::new(crypto));
    let rt = RawRuntime::new();
    let endpoint = rt.run(async move {
        quinn::Endpoint::server(config, loopback()).expect("raw server endpoint")
    });
    RawServer { rt, endpoint }
}

/// `raw_server`, presenting the given certificate chain (end entity first)
/// with `SERVER_A_KEY`.
fn raw_server_chain(alpns: &[&[u8]], chain: Vec<CertificateDer<'static>>) -> RawServer {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(SERVER_A_KEY.to_vec()));
    let mut tls = rustls::ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .expect("tls13")
        .with_no_client_auth()
        .with_single_cert(chain, key)
        .expect("raw server identity");
    tls.alpn_protocols = alpns.iter().map(|alpn| alpn.to_vec()).collect();
    let crypto = quinn::crypto::rustls::QuicServerConfig::try_from(tls).expect("quic tls");
    let config = quinn::ServerConfig::with_crypto(Arc::new(crypto));
    let rt = RawRuntime::new();
    let endpoint = rt.run(async move {
        quinn::Endpoint::server(config, loopback()).expect("raw server endpoint")
    });
    RawServer { rt, endpoint }
}

impl RawServer {
    fn accept_lane(&self) -> (quinn::Connection, quinn::SendStream, quinn::RecvStream) {
        self.rt.run(async {
            let incoming = self.endpoint.accept().await.expect("raw accept");
            let connection = incoming.await.expect("raw incoming");
            let (send, recv) = connection.accept_bi().await.expect("raw bi");
            (connection, send, recv)
        })
    }

    fn read_exact(&self, recv: &mut quinn::RecvStream, n: usize) -> Vec<u8> {
        raw_read_exact(&self.rt, recv, n)
    }

    fn write(&self, send: &mut quinn::SendStream, bytes: &[u8]) {
        self.rt
            .run(async { send.write_all(bytes).await })
            .expect("raw write");
    }

    fn finish(&self, send: &mut quinn::SendStream) {
        send.finish().expect("finish");
    }

    fn close(&self, conn: &quinn::Connection, code: u32) {
        self.close_varint(conn, quinn::VarInt::from_u32(code));
    }

    fn close_varint(&self, conn: &quinn::Connection, code: quinn::VarInt) {
        conn.close(code, b"raw");
        let endpoint = self.endpoint.clone();
        self.rt.run(async move {
            let _ = tokio::time::timeout(Duration::from_secs(2), endpoint.wait_idle()).await;
        });
    }

    /// The peer's application close code, once the connection ends.
    fn closed_code(&self, conn: &quinn::Connection) -> Option<u64> {
        let connection = conn.clone();
        let error = self.rt.run(async move {
            tokio::time::timeout(DEADLINE, connection.closed())
                .await
                .expect("deadline: raw close")
        });
        match error {
            quinn::ConnectionError::ApplicationClosed(close) => Some(close.error_code.into_inner()),
            _ => None,
        }
    }

    /// The peer's application close reason phrase, once the connection ends.
    fn closed_reason(&self, conn: &quinn::Connection) -> Option<Vec<u8>> {
        let connection = conn.clone();
        let error = self.rt.run(async move {
            tokio::time::timeout(DEADLINE, connection.closed())
                .await
                .expect("deadline: raw close")
        });
        match error {
            quinn::ConnectionError::ApplicationClosed(close) => Some(close.reason.to_vec()),
            _ => None,
        }
    }

    /// Resets the lane send stream (RESET_STREAM, code 0).
    fn reset(&self, send: &mut quinn::SendStream) {
        send.reset(quinn::VarInt::from_u32(0)).expect("reset");
    }

    /// Sends one datagram on the connection.
    fn datagram(&self, conn: &quinn::Connection, bytes: &[u8]) {
        conn.send_datagram(bytes.to_vec().into())
            .expect("send datagram");
    }
}

/// An accepted raw lane: the client thread, the QUIC connection and its lane
/// streams (before the opening is read).
struct RawLane {
    pending: Connect,
    conn: quinn::Connection,
    send: quinn::SendStream,
    recv: quinn::RecvStream,
}

/// Spawns a `/1` connect and accepts its lane stream.
fn raw_hello_open(raw: &RawServer) -> RawLane {
    let pending = connect_async(
        client_config(ClientLimits::v1()),
        raw.endpoint.local_addr().expect("raw addr"),
        hello(1),
    );
    let (conn, send, recv) = raw.accept_lane();
    RawLane {
        pending,
        conn,
        send,
        recv,
    }
}

/// Spawns a `/2` connect and accepts its lane stream.
fn raw_v2_open(raw: &RawServer) -> RawLane {
    let pending = connect_framed_async(
        client_config(ClientLimits::v1()),
        raw.endpoint.local_addr().expect("raw addr"),
        hello(1),
        Framing::V2,
    );
    let (conn, send, recv) = raw.accept_lane();
    RawLane {
        pending,
        conn,
        send,
        recv,
    }
}

/// Spawns a `/3` movement connect and accepts its lane stream.
fn raw_movement_open(raw: &RawServer) -> RawLane {
    let pending = connect_movement_async(
        client_config(ClientLimits::v1()),
        raw.endpoint.local_addr().expect("raw addr"),
        hello(4),
    );
    let (conn, send, recv) = raw.accept_lane();
    RawLane {
        pending,
        conn,
        send,
        recv,
    }
}

/// Reads a raw opening: the 4-byte length and that many undecoded body bytes
/// (a `/3` hello names version 4, which the public `Hello::decode` refuses).
fn read_opening(raw: &RawServer, recv: &mut quinn::RecvStream) -> Vec<u8> {
    let header = raw.read_exact(recv, 4);
    let len = usize::try_from(u32::from_be_bytes([
        header[0], header[1], header[2], header[3],
    ]))
    .expect("opening length");
    raw.read_exact(recv, len)
}

/// A 21-byte welcome frame: `[0, 0, 0, 17] ++ [version] ++ epoch`.
fn welcome_frame(version: u8, epoch: [u8; 16]) -> Vec<u8> {
    let mut out = vec![0, 0, 0, 17, version];
    out.extend_from_slice(&epoch);
    out
}

/// Guard: the client's next inbound channel frame, panicking on a close.
fn client_recv_channel(client: &mut QuicClient) -> (Channel, Vec<u8>) {
    let start = Instant::now();
    loop {
        match client.try_recv_channel() {
            Ok(Some(pair)) => return pair,
            Ok(None) => {}
            Err(reason) => panic!("client closed before a frame: {reason:?}"),
        }
        assert!(start.elapsed() < DEADLINE, "deadline: client channel frame");
        client.wait(Duration::from_millis(20));
    }
}

/// Guard: the client's close reason once drained.
fn client_err_channel(client: &mut QuicClient) -> CloseReason {
    let start = Instant::now();
    loop {
        match client.try_recv_channel() {
            Err(reason) => return reason,
            Ok(Some(_)) => continue,
            Ok(None) => {}
        }
        assert!(start.elapsed() < DEADLINE, "deadline: client channel close");
        client.wait(Duration::from_millis(20));
    }
}

/// As `client_err_channel`, but a frame before the close is a partial-frame
/// failure (used where the contract pins "no partial frame").
fn client_err_channel_strict(client: &mut QuicClient, row: &str) -> CloseReason {
    let start = Instant::now();
    loop {
        match client.try_recv_channel() {
            Err(reason) => return reason,
            Ok(Some(pair)) => panic!("{row}: partial frame {pair:?}"),
            Ok(None) => {}
        }
        assert!(start.elapsed() < DEADLINE, "deadline: {row}");
        client.wait(Duration::from_millis(20));
    }
}

// ---------------------------------------------------------------------------
// HW1 — the public decode is the non-movement rule (B1).
// ---------------------------------------------------------------------------

#[test]
fn public_welcome_decode_is_the_non_movement_rule() {
    // D1: version 4 is refused by the public (`movement = false`) decode.
    let mut d1 = vec![4];
    d1.extend_from_slice(&E1);
    assert_eq!(
        Welcome::decode(&d1),
        Err(HandshakeError::UnsupportedWireVersion),
        "D1 Welcome::decode({:02X?})",
        d1
    );

    // C-D1: version 1, an opaque `[0xFF; 16]` epoch, byte for byte.
    let mut c_d1 = vec![1];
    c_d1.extend_from_slice(&EF);
    assert_eq!(
        Welcome::decode(&c_d1),
        Ok(Welcome {
            wire_version: 1,
            epoch: EF
        }),
        "C-D1 Welcome::decode({:02X?})",
        c_d1
    );
}

// ---------------------------------------------------------------------------
// HW2 — the welcome header must be exactly 17 (B2).
// ---------------------------------------------------------------------------

#[test]
fn welcome_header_must_be_17() {
    // H1: a zero-length header; the client closes with `ProtocolViolation`.
    {
        let raw = raw_server(&[ALPN_LANE0_V1]);
        let mut lane = raw_hello_open(&raw);
        read_opening(&raw, &mut lane.recv);
        raw.write(&mut lane.send, &[0, 0, 0, 0]);
        assert_eq!(
            lane.pending.join().expect("H1 thread").unwrap_err(),
            ConnectError::InvalidWelcome,
            "H1 header {:02X?}",
            [0u8, 0, 0, 0]
        );
        assert_eq!(raw.closed_code(&lane.conn), Some(2), "H1 peer code");
        assert_eq!(
            raw.closed_reason(&lane.conn),
            Some(b"ProtocolViolation".to_vec()),
            "H1 peer reason"
        );
    }

    // H2: header 16, then 16 bytes.
    {
        let raw = raw_server(&[ALPN_LANE0_V1]);
        let mut lane = raw_hello_open(&raw);
        read_opening(&raw, &mut lane.recv);
        // One write: the client refuses the header, so a second write could
        // race the close the case is asserting.
        let mut frame = vec![0, 0, 0, 16];
        frame.extend_from_slice(&[0x5A; 16]);
        raw.write(&mut lane.send, &frame);
        assert_eq!(
            lane.pending.join().expect("H2 thread").unwrap_err(),
            ConnectError::InvalidWelcome,
            "H2 header {:02X?}",
            [0u8, 0, 0, 16]
        );
        assert_eq!(raw.closed_code(&lane.conn), Some(2), "H2 peer code");
    }

    // H3: header 18, then 18 bytes.
    {
        let raw = raw_server(&[ALPN_LANE0_V1]);
        let mut lane = raw_hello_open(&raw);
        read_opening(&raw, &mut lane.recv);
        // One write, as H2: no body write can race the close.
        let mut frame = vec![0, 0, 0, 18];
        frame.extend_from_slice(&[0x5A; 18]);
        raw.write(&mut lane.send, &frame);
        assert_eq!(
            lane.pending.join().expect("H3 thread").unwrap_err(),
            ConnectError::InvalidWelcome,
            "H3 header {:02X?}",
            [0u8, 0, 0, 18]
        );
        assert_eq!(raw.closed_code(&lane.conn), Some(2), "H3 peer code");
    }

    // H4: header 65,536 and nothing more (refused on the header, no body wait).
    {
        let raw = raw_server(&[ALPN_LANE0_V1]);
        let mut lane = raw_hello_open(&raw);
        read_opening(&raw, &mut lane.recv);
        raw.write(&mut lane.send, &[0, 1, 0, 0]);
        assert_eq!(
            lane.pending.join().expect("H4 thread").unwrap_err(),
            ConnectError::InvalidWelcome,
            "H4 header {:02X?}",
            [0u8, 1, 0, 0]
        );
        assert_eq!(raw.closed_code(&lane.conn), Some(2), "H4 peer code");
    }

    // C-H: the exact welcome is accepted; the epoch comes back byte for byte.
    {
        let raw = raw_server(&[ALPN_LANE0_V1]);
        let mut lane = raw_hello_open(&raw);
        read_opening(&raw, &mut lane.recv);
        raw.write(&mut lane.send, &welcome_frame(1, EF));
        let client = lane
            .pending
            .join()
            .expect("C-H thread")
            .expect("C-H connect");
        assert_eq!(
            client.welcome(),
            Welcome {
                wire_version: 1,
                epoch: EF
            },
            "C-H welcome"
        );
        assert_eq!(client.framing(), Framing::V1, "C-H framing");
        assert_eq!(client.close_reason(), None, "C-H close_reason");
    }
}

// ---------------------------------------------------------------------------
// HW3 — the welcome body (B3).
// ---------------------------------------------------------------------------

#[test]
fn welcome_body_refusals() {
    // W1: a 17-byte body cut to 16 bytes then FIN.
    {
        let raw = raw_server(&[ALPN_LANE0_V1]);
        let mut lane = raw_hello_open(&raw);
        read_opening(&raw, &mut lane.recv);
        raw.write(&mut lane.send, &[0, 0, 0, 17]);
        raw.write(&mut lane.send, &[0x5A; 16]);
        raw.finish(&mut lane.send);
        assert_eq!(
            lane.pending.join().expect("W1 thread").unwrap_err(),
            ConnectError::InvalidWelcome,
            "W1 body cut to 16 then FIN"
        );
        assert_eq!(raw.closed_code(&lane.conn), Some(2), "W1 peer code");
    }

    // W2: a 17-byte body cut to 16 bytes then RESET_STREAM.
    {
        let raw = raw_server(&[ALPN_LANE0_V1]);
        let mut lane = raw_hello_open(&raw);
        read_opening(&raw, &mut lane.recv);
        raw.write(&mut lane.send, &[0, 0, 0, 17]);
        raw.write(&mut lane.send, &[0x5A; 16]);
        raw.reset(&mut lane.send);
        assert_eq!(
            lane.pending.join().expect("W2 thread").unwrap_err(),
            ConnectError::InvalidWelcome,
            "W2 body cut to 16 then reset"
        );
        assert_eq!(raw.closed_code(&lane.conn), Some(2), "W2 peer code");
    }

    // W3: versions 0, 3, 4 and 255 (four fresh connections).
    for version in [0u8, 3, 4, 255] {
        let raw = raw_server(&[ALPN_LANE0_V1]);
        let mut lane = raw_hello_open(&raw);
        read_opening(&raw, &mut lane.recv);
        let frame = welcome_frame(version, E1);
        raw.write(&mut lane.send, &frame);
        assert_eq!(
            lane.pending.join().expect("W3 thread").unwrap_err(),
            ConnectError::InvalidWelcome,
            "W3 version {} body {:02X?}",
            version,
            frame
        );
        assert_eq!(
            raw.closed_code(&lane.conn),
            Some(2),
            "W3 peer code {version}"
        );
    }

    // W4: version 2 (legal on `/1`, but not the hello's version 1).
    {
        let raw = raw_server(&[ALPN_LANE0_V1]);
        let mut lane = raw_hello_open(&raw);
        read_opening(&raw, &mut lane.recv);
        raw.write(&mut lane.send, &welcome_frame(2, E1));
        assert_eq!(
            lane.pending.join().expect("W4 thread").unwrap_err(),
            ConnectError::InvalidWelcome,
            "W4 body {:02X?}",
            welcome_frame(2, E1)
        );
        assert_eq!(raw.closed_code(&lane.conn), Some(2), "W4 peer code");
    }

    // C-W: version 1 (the control, shared with C-H).
    {
        let raw = raw_server(&[ALPN_LANE0_V1]);
        let mut lane = raw_hello_open(&raw);
        read_opening(&raw, &mut lane.recv);
        raw.write(&mut lane.send, &welcome_frame(1, EF));
        let client = lane
            .pending
            .join()
            .expect("C-W thread")
            .expect("C-W connect");
        assert_eq!(
            client.welcome(),
            Welcome {
                wire_version: 1,
                epoch: EF
            },
            "C-W welcome"
        );
    }
}

// ---------------------------------------------------------------------------
// HW4 — the `/3` welcome needs version 4 (B4).
// ---------------------------------------------------------------------------

#[test]
fn movement_welcome_needs_version_4() {
    // M1: `W(1, E1)` on a movement connection.
    {
        let raw = raw_server(&[ALPN_LANE0_V3]);
        let mut lane = raw_movement_open(&raw);
        read_opening(&raw, &mut lane.recv);
        raw.write(&mut lane.send, &welcome_frame(1, E1));
        assert_eq!(
            lane.pending.join().expect("M1 thread").unwrap_err(),
            ConnectError::InvalidWelcome,
            "M1 body {:02X?}",
            welcome_frame(1, E1)
        );
        assert_eq!(raw.closed_code(&lane.conn), Some(2), "M1 peer code");
    }

    // M2: `W(2, E1)`.
    {
        let raw = raw_server(&[ALPN_LANE0_V3]);
        let mut lane = raw_movement_open(&raw);
        read_opening(&raw, &mut lane.recv);
        raw.write(&mut lane.send, &welcome_frame(2, E1));
        assert_eq!(
            lane.pending.join().expect("M2 thread").unwrap_err(),
            ConnectError::InvalidWelcome,
            "M2 body {:02X?}",
            welcome_frame(2, E1)
        );
        assert_eq!(raw.closed_code(&lane.conn), Some(2), "M2 peer code");
    }

    // C-M: `W(4, EF)`; the client negotiates `/3` and keeps the opaque epoch.
    {
        let raw = raw_server(&[ALPN_LANE0_V3]);
        let mut lane = raw_movement_open(&raw);
        read_opening(&raw, &mut lane.recv);
        raw.write(&mut lane.send, &welcome_frame(4, EF));
        let client = lane
            .pending
            .join()
            .expect("C-M thread")
            .expect("C-M connect");
        assert!(client.movement(), "C-M movement");
        assert_eq!(client.welcome().epoch, EF, "C-M epoch");
    }
}

// ---------------------------------------------------------------------------
// HW5 — unknown close codes stay raw (B5).
// ---------------------------------------------------------------------------

#[test]
fn unknown_close_codes_stay_raw() {
    // K1: close 10 before the welcome.
    {
        let raw = raw_server(&[ALPN_LANE0_V1]);
        let mut lane = raw_hello_open(&raw);
        read_opening(&raw, &mut lane.recv);
        raw.close(&lane.conn, 10);
        assert_eq!(
            lane.pending.join().expect("K1 thread").unwrap_err(),
            ConnectError::Refused { code: 10 },
            "K1 close 10"
        );
    }

    // K2: close `VarInt::MAX` before the welcome.
    {
        let raw = raw_server(&[ALPN_LANE0_V1]);
        let mut lane = raw_hello_open(&raw);
        read_opening(&raw, &mut lane.recv);
        raw.close_varint(&lane.conn, quinn::VarInt::MAX);
        assert_eq!(
            lane.pending.join().expect("K2 thread").unwrap_err(),
            ConnectError::Refused {
                code: 4_611_686_018_427_387_903
            },
            "K2 close VarInt::MAX"
        );
    }

    // K3: a welcome, one frame, then close 10.
    {
        let raw = raw_server(&[ALPN_LANE0_V1]);
        let mut lane = raw_hello_open(&raw);
        read_opening(&raw, &mut lane.recv);
        raw.write(&mut lane.send, &welcome_frame(1, EF));
        let mut client = lane.pending.join().expect("K3 thread").expect("K3 connect");
        raw.write(&mut lane.send, &[0, 0, 0, 1, 0x7A]);
        assert_eq!(
            client_recv_channel(&mut client),
            (Channel::Lane0, vec![0x7A]),
            "K3 frame"
        );
        raw.close(&lane.conn, 10);
        assert_eq!(
            client_err_channel(&mut client),
            CloseReason::Peer { code: 10 },
            "K3 peer code"
        );
    }

    // K4: as K3, close `VarInt::MAX`.
    {
        let raw = raw_server(&[ALPN_LANE0_V1]);
        let mut lane = raw_hello_open(&raw);
        read_opening(&raw, &mut lane.recv);
        raw.write(&mut lane.send, &welcome_frame(1, EF));
        let mut client = lane.pending.join().expect("K4 thread").expect("K4 connect");
        raw.write(&mut lane.send, &[0, 0, 0, 1, 0x7A]);
        assert_eq!(
            client_recv_channel(&mut client),
            (Channel::Lane0, vec![0x7A]),
            "K4 frame"
        );
        raw.close_varint(&lane.conn, quinn::VarInt::MAX);
        assert_eq!(
            client_err_channel(&mut client),
            CloseReason::Peer {
                code: 4_611_686_018_427_387_903
            },
            "K4 peer code"
        );
    }

    // C-K: close 9 (a known code) is still reported raw, and the mapping table
    // knows 9 but not 10.
    {
        let raw = raw_server(&[ALPN_LANE0_V1]);
        let mut lane = raw_hello_open(&raw);
        read_opening(&raw, &mut lane.recv);
        raw.close(&lane.conn, 9);
        assert_eq!(
            lane.pending.join().expect("C-K thread").unwrap_err(),
            ConnectError::Refused { code: 9 },
            "C-K close 9"
        );
    }
    assert_eq!(
        CloseCode::from_u64(9),
        Some(CloseCode::SessionFenced),
        "C-K from_u64(9)"
    );
    assert_eq!(CloseCode::from_u64(10), None, "C-K from_u64(10)");
}

// ---------------------------------------------------------------------------
// HW6 — a certificate chain is refused (B6).
// ---------------------------------------------------------------------------

#[test]
fn certificate_chain_is_refused() {
    // T1: the pinned leaf plus an intermediate is a pin mismatch.
    {
        let raw = raw_server_chain(
            &[ALPN_LANE0_V1],
            vec![
                CertificateDer::from(SERVER_A_CERT.to_vec()),
                CertificateDer::from(SERVER_B_CERT.to_vec()),
            ],
        );
        let pending = connect_async(
            client_config(ClientLimits::v1()),
            raw.endpoint.local_addr().expect("raw addr"),
            hello(1),
        );
        // Drive the server's accept so it presents the chain; the client
        // refuses it, so the accept's own result is not asserted.
        raw.rt.run(async {
            let incoming = raw.endpoint.accept().await.expect("raw accept");
            let _ = incoming.await;
        });
        assert_eq!(
            pending.join().expect("T1 thread").unwrap_err(),
            ConnectError::PinMismatch,
            "T1 chain refused"
        );
    }

    // C-T: the single pinned certificate connects and reads the welcome.
    {
        let raw = raw_server_chain(
            &[ALPN_LANE0_V1],
            vec![CertificateDer::from(SERVER_A_CERT.to_vec())],
        );
        let mut lane = raw_hello_open(&raw);
        read_opening(&raw, &mut lane.recv);
        raw.write(&mut lane.send, &welcome_frame(1, EF));
        let client = lane
            .pending
            .join()
            .expect("C-T thread")
            .expect("C-T connect");
        assert_eq!(
            client.welcome(),
            Welcome {
                wire_version: 1,
                epoch: EF
            },
            "C-T welcome"
        );
    }
}

// ---------------------------------------------------------------------------
// HW7 — a reset mid-frame is a violation (B7).
// ---------------------------------------------------------------------------

#[test]
fn reset_mid_frame_is_a_violation() {
    // R1: a 5-byte frame cut to 2 bytes, then RESET_STREAM.
    {
        let raw = raw_server(&[ALPN_LANE0_V2]);
        let mut lane = raw_v2_open(&raw);
        read_opening(&raw, &mut lane.recv);
        raw.write(&mut lane.send, &welcome_frame(1, EF));
        let mut client = lane.pending.join().expect("R1 thread").expect("R1 connect");
        assert_eq!(client.framing(), Framing::V2, "R1 framing");
        raw.write(&mut lane.send, &[0, 0, 0, 5, 0x41, 0x42]);
        raw.reset(&mut lane.send);
        assert_eq!(
            client_err_channel_strict(&mut client, "R1"),
            CloseReason::Local(CloseCode::ProtocolViolation),
            "R1 reset mid-frame"
        );
        assert_eq!(raw.closed_code(&lane.conn), Some(2), "R1 peer code");
    }

    // C-R: the full 5-byte frame arrives whole.
    {
        let raw = raw_server(&[ALPN_LANE0_V2]);
        let mut lane = raw_v2_open(&raw);
        read_opening(&raw, &mut lane.recv);
        raw.write(&mut lane.send, &welcome_frame(1, EF));
        let mut client = lane
            .pending
            .join()
            .expect("C-R thread")
            .expect("C-R connect");
        raw.write(&mut lane.send, &[0, 0, 0, 5, 0x41, 0x42, 0x43, 0x44, 0x45]);
        assert_eq!(
            client_recv_channel(&mut client),
            (Channel::Lane0, b"ABCDE".to_vec()),
            "C-R frame"
        );
    }
}

// ---------------------------------------------------------------------------
// HW8 — the datagram envelope (B8).
// ---------------------------------------------------------------------------

#[test]
fn datagram_envelope_refusals() {
    // G1: an empty datagram closes with `ProtocolViolation`.
    {
        let raw = raw_server(&[ALPN_LANE0_V3]);
        let mut lane = raw_movement_open(&raw);
        read_opening(&raw, &mut lane.recv);
        raw.write(&mut lane.send, &welcome_frame(4, EF));
        let mut client = lane.pending.join().expect("G1 thread").expect("G1 connect");
        assert!(client.movement(), "G1 movement");
        let start = Instant::now();
        loop {
            raw.datagram(&lane.conn, &[]);
            client.wait(Duration::from_millis(100));
            match client.try_recv_datagram() {
                Err(CloseReason::Local(CloseCode::ProtocolViolation)) => break,
                Ok(_) => {}
                Err(other) => panic!("G1: unexpected close {other:?}"),
            }
            assert!(start.elapsed() < DEADLINE, "deadline: G1 empty datagram");
        }
        assert_eq!(raw.closed_code(&lane.conn), Some(2), "G1 peer code");
    }

    // G2: a 1,025-byte datagram closes with `FrameTooLarge`.
    {
        let raw = raw_server(&[ALPN_LANE0_V3]);
        let mut lane = raw_movement_open(&raw);
        read_opening(&raw, &mut lane.recv);
        raw.write(&mut lane.send, &welcome_frame(4, EF));
        let mut client = lane.pending.join().expect("G2 thread").expect("G2 connect");
        assert!(client.movement(), "G2 movement");
        let start = Instant::now();
        loop {
            raw.datagram(&lane.conn, &[0x09; 1_025]);
            client.wait(Duration::from_millis(100));
            match client.try_recv_datagram() {
                Err(CloseReason::Local(CloseCode::FrameTooLarge)) => break,
                Ok(_) => {}
                Err(other) => panic!("G2: unexpected close {other:?}"),
            }
            assert!(start.elapsed() < DEADLINE, "deadline: G2 oversize datagram");
        }
        assert_eq!(raw.closed_code(&lane.conn), Some(3), "G2 peer code");
    }

    // C-G: `[7]` and a 1,024-byte payload are both delivered, nothing closes.
    {
        let raw = raw_server(&[ALPN_LANE0_V3]);
        let mut lane = raw_movement_open(&raw);
        read_opening(&raw, &mut lane.recv);
        raw.write(&mut lane.send, &welcome_frame(4, EF));
        let mut client = lane
            .pending
            .join()
            .expect("C-G thread")
            .expect("C-G connect");
        assert!(client.movement(), "C-G movement");
        let mut got7 = false;
        let mut got1024 = false;
        let start = Instant::now();
        while !(got7 && got1024) {
            raw.datagram(&lane.conn, &[7]);
            raw.datagram(&lane.conn, &[0x09; 1_024]);
            client.wait(Duration::from_millis(100));
            match client.try_recv_datagram() {
                Ok(_) => {
                    while let Some(datagram) =
                        client.try_recv_datagram().expect("C-G datagram open")
                    {
                        if datagram.as_slice() == [7u8] {
                            got7 = true;
                        } else if datagram.len() == 1_024
                            && datagram.iter().all(|&byte| byte == 0x09)
                        {
                            got1024 = true;
                        } else {
                            panic!("C-G: unexpected datagram of {} bytes", datagram.len());
                        }
                    }
                }
                Err(reason) => panic!("C-G: closed {reason:?}"),
            }
            assert!(start.elapsed() < DEADLINE, "deadline: C-G datagrams");
        }
        assert_eq!(client.close_reason(), None, "C-G close_reason");
    }
}
