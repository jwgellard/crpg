//! host basics (F0d-1).

use super::*;

#[test]
fn constants_reference_the_net_policy() {
    assert_eq!(MAX_MAPPED_PER_PEER, 1024);
    assert_eq!(MAX_CONTROLLED_PER_PEER, 1024);
    assert_eq!(MAX_GRANT_IDENTITIES, 1024);
    assert_eq!(MAX_PEERS, 8);
}

#[test]
fn protocol_selection_bytes() {
    assert_eq!(ProtocolSelection::V1.as_u8(), 1);
    assert_eq!(ProtocolSelection::V2.as_u8(), 2);
    assert_eq!(ProtocolSelection::from_u8(1), Some(ProtocolSelection::V1));
    assert_eq!(ProtocolSelection::from_u8(2), Some(ProtocolSelection::V2));
    assert_eq!(ProtocolSelection::from_u8(0), None);
    assert_eq!(ProtocolSelection::from_u8(3), None);
}

#[test]
fn errors_display_variant_and_location_only() {
    assert_eq!(HostError::Closed.to_string(), "Closed at host/admission");
    assert_eq!(
        HostError::InvalidPageLimit { limit: 9 }.to_string(),
        "InvalidPageLimit at host/admission"
    );
    assert_eq!(
        HostError::Invariant("x").to_string(),
        "Invariant at host/admission"
    );
    assert!(std::error::Error::source(&HostError::QueueFull).is_none());
}

#[test]
fn codec_map_is_identity() {
    let pairs = [
        (CodecError::FrameTooLarge, RejectionCode::FrameTooLarge),
        (
            CodecError::UnsupportedVersion,
            RejectionCode::UnsupportedVersion,
        ),
        (CodecError::WrongDirection, RejectionCode::WrongDirection),
        (CodecError::UnknownMessage, RejectionCode::UnknownMessage),
        (CodecError::Malformed, RejectionCode::Malformed),
        (CodecError::LimitExceeded, RejectionCode::LimitExceeded),
    ];
    for (error, code) in pairs {
        assert_eq!(map_codec(error), code);
    }
}
