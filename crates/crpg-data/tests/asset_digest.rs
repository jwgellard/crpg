#![forbid(unsafe_code)]
use crpg_data::{
    asset_digest, assets_lock_digest, write_assets_lock, AssetRecord, AssetsLock, Digest,
};
use std::collections::BTreeMap;

#[test]
fn known_digests() {
    assert_eq!(
        asset_digest(b"").to_string(),
        "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262"
    );
    assert_eq!(
        asset_digest(b"abc").to_string(),
        "6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85"
    );
    assert_eq!(
        asset_digest(b"barrel").to_string(),
        "1efd64360d2c07cf28d5e39f5601fa441bcc958d1108407bff8ba7c56bcb1b56"
    );
}

#[test]
fn same_hash_as_the_lock_digest() {
    let empty = AssetsLock {
        assets: BTreeMap::new(),
        note: None,
    };
    assert_eq!(
        assets_lock_digest(&empty).unwrap(),
        asset_digest(&write_assets_lock(&empty).unwrap())
    );

    let mut assets = BTreeMap::new();
    assets.insert(
        "assets/models/barrel.glb".parse().unwrap(),
        AssetRecord {
            hash: asset_digest(b"barrel"),
            import: BTreeMap::new(),
        },
    );
    let one = AssetsLock { assets, note: None };
    assert_eq!(
        assets_lock_digest(&one).unwrap(),
        asset_digest(&write_assets_lock(&one).unwrap())
    );
    assert_eq!(
        asset_digest(b"barrel"),
        "1efd64360d2c07cf28d5e39f5601fa441bcc958d1108407bff8ba7c56bcb1b56"
            .parse::<Digest>()
            .unwrap()
    );
}
