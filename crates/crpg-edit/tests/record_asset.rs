//! T103b `tests/record_asset.rs`: `EditCommand::RecordAsset` (ADR-0038 A3, A6):
//! the value cap, the lock-path exemption, the two-lock mutation and the
//! assets-lock path refusal.

mod support;

use crpg_data::{
    assets_lock_digest, write_assets_lock, write_campaign_lock, AssetRecord, AssetsLock,
    CampaignLock, DataValue, Digest, PointerEditError,
};
use crpg_edit::{ChangeKind, EditCommand, EditError, EditLimit, EditTarget};
use std::collections::BTreeMap;
use support::*;

/// `P` in the contract.
const P: &str = "assets/models/goblin.glb";
const ASSETS_LOCK: &str = "assets/assets.lock";
const CAMPAIGN_LOCK: &str = "campaign.lock";

/// `R` in the contract: digest `[7; 32]` and no import settings.
fn record() -> AssetRecord {
    AssetRecord {
        hash: Digest::from_bytes([7; 32]),
        import: BTreeMap::new(),
    }
}

/// The assets lock the contract's first `Some(R)` write must produce.
fn recorded_lock() -> AssetsLock {
    AssetsLock {
        assets: BTreeMap::from([(sp(P), record())]),
        note: None,
    }
}

fn record_command(record: Option<AssetRecord>) -> EditCommand {
    EditCommand::RecordAsset {
        path: sp(P),
        record,
    }
}

#[test]
fn records_entry_and_digest() {
    let mut doc = open();
    let receipt = doc
        .apply(record_command(Some(record())))
        .expect("recording an asset applies");

    assert_eq!(receipt.revision, 1);
    assert_eq!(
        receipt.changes,
        vec![
            change(ASSETS_LOCK, ChangeKind::Modified),
            change(CAMPAIGN_LOCK, ChangeKind::Modified),
        ]
    );
    assert_eq!(receipt.diagnostics, Vec::new());

    let lock = recorded_lock();
    assert_eq!(
        doc.canonical_files()[&sp(ASSETS_LOCK)],
        write_assets_lock(&lock).expect("the expected assets lock writes")
    );
    let campaign_lock = CampaignLock {
        packages: Vec::new(),
        assets_lock: assets_lock_digest(&lock).expect("the expected digest computes"),
        note: None,
    };
    assert_eq!(
        doc.canonical_files()[&sp(CAMPAIGN_LOCK)],
        write_campaign_lock(&campaign_lock).expect("the expected campaign lock writes")
    );
    assert_eq!(doc.undo_depth(), 1);

    let after = doc.canonical_files().clone();
    doc.undo().expect("one undo entry restores both locks");
    assert_eq!(doc.canonical_files(), &fixture_files());
    doc.redo().expect("redo re-applies both locks");
    assert_eq!(doc.canonical_files(), &after);
}

#[test]
fn forget_and_absent() {
    let mut doc = open();
    doc.apply(record_command(Some(record())))
        .expect("recording an asset applies");

    let receipt = doc
        .apply(record_command(None))
        .expect("forgetting a recorded asset applies");
    assert_eq!(receipt.revision, 2);
    assert_eq!(
        receipt.changes,
        vec![
            change(ASSETS_LOCK, ChangeKind::Modified),
            change(CAMPAIGN_LOCK, ChangeKind::Modified),
        ]
    );
    // Both locks are byte-identical to the fixture again; the campaign lock
    // carries the empty assets lock's digest, `957bc137…44fb`.
    assert_eq!(doc.canonical_files(), &fixture_files());
    let campaign_lock = std::str::from_utf8(&doc.canonical_files()[&sp(CAMPAIGN_LOCK)])
        .expect("canonical bytes are UTF-8");
    assert!(campaign_lock.contains(
        "\"assets_lock\": \"957bc137f1abb3cde6cee277d10c099b1dcd2f8814a5fd0e29b1df3506ee44fb\""
    ));

    // Control: forgetting an entry that is not there writes nothing.
    let mut doc = open();
    let receipt = doc
        .apply(record_command(None))
        .expect("forgetting an absent entry is a no-op");
    assert_eq!(receipt.changes, Vec::new());
    assert_eq!(receipt.revision, 0);
    assert_eq!(doc.undo_depth(), 0);
    assert_eq!(doc.canonical_files(), &fixture_files());
}

#[test]
fn refusals() {
    // B-R4: the assets lock's own local invariants refuse a path outside
    // `assets/`, reported against the assets lock.
    let mut doc = open();
    let before = snapshot(&doc);
    let error = doc
        .apply(EditCommand::RecordAsset {
            path: sp("models/x.glb"),
            record: Some(record()),
        })
        .expect_err("a path outside assets/ is refused");
    match &error {
        EditError::Pointer {
            index,
            path,
            error: PointerEditError::Document { .. },
        } => {
            assert_eq!(*index, 0);
            assert_eq!(path, &sp(ASSETS_LOCK));
        }
        other => panic!("expected a lock-local document refusal, got {other:?}"),
    }
    assert_unchanged(&before, &doc);

    // B-R1: the record's canonical text exceeds `MAX_VALUE_BYTES`.
    let huge = AssetRecord {
        hash: Digest::from_bytes([7; 32]),
        import: BTreeMap::from([("x".to_owned(), DataValue::Text("a".repeat(1_048_576)))]),
    };
    let mut doc = open();
    let before = snapshot(&doc);
    let error = doc
        .apply(record_command(Some(huge)))
        .expect_err("an oversized record is refused");
    assert_eq!(
        error,
        EditError::InputTooLarge {
            index: 0,
            limit: EditLimit::Value,
        }
    );
    assert_unchanged(&before, &doc);

    // B-R2: every other command keeps its refusal on `campaign.lock`.
    let mut doc = open();
    let before = snapshot(&doc);
    let error = doc
        .apply_batch(vec![
            record_command(Some(record())),
            EditCommand::SetValue {
                target: EditTarget::Document(sp(CAMPAIGN_LOCK)),
                pointer: "/assets_lock".to_owned(),
                value: json_str("00"),
            },
        ])
        .expect_err("a direct lock write is protected");
    assert_eq!(
        error,
        EditError::Protected {
            index: 1,
            path: sp(CAMPAIGN_LOCK),
            pointer: String::new(),
        }
    );
    assert_unchanged(&before, &doc);
}
