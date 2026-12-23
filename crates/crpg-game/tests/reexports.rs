//! T193a G1: the walker's inputs are re-exported, so a caller without a
//! `crpg-data` edge can name them (ADR-0039 A3.3, Reading 17).

use crpg_game::{
    campaign_document_path, CampaignLimits, DataError, CAMPAIGN_LIMITS, ENGINE_VERSION,
};

#[test]
fn walker_inputs_are_reexported() {
    assert_eq!(
        CAMPAIGN_LIMITS,
        CampaignLimits {
            file_bytes: 16_777_216,
            entries: 65_536,
            depth: 128,
            total_bytes: 268_435_456,
        }
    );

    let path = campaign_document_path("creatures/hero.json")
        .unwrap()
        .expect("a campaign document path");
    assert_eq!(path.as_str(), "creatures/hero.json");

    assert!(matches!(campaign_document_path("README.md"), Ok(None)));
    assert!(matches!(
        campaign_document_path("creatures/a b.json"),
        Err(DataError::InvalidPath { .. })
    ));

    assert_eq!(ENGINE_VERSION, env!("CARGO_PKG_VERSION"));
}
