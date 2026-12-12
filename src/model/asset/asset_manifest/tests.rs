use crate::model::{AssetRef, ImageFormat, ManifestAsset, VideoFormat};

use super::AssetManifest;

fn image(id: &str, asset_id: &str) -> ManifestAsset {
    ManifestAsset {
        asset_id: asset_id.into(),
        name: asset_id.into(),
        content: AssetRef::Image {
            id: id.into(),
            format: ImageFormat::Png,
        },
        size_bytes: Some(10),
        metadata: Default::default(),
    }
}

#[test]
fn digest_is_order_independent_and_detects_tampering() {
    let first = image(&"a".repeat(64), "first");
    let second = ManifestAsset {
        asset_id: "video".into(),
        name: "Video".into(),
        content: AssetRef::Media {
            id: "b".repeat(64),
            format: VideoFormat::Mov,
        },
        size_bytes: Some(20),
        metadata: Default::default(),
    };
    let left = AssetManifest::new("show".into(), 3, vec![first.clone(), second.clone()]);
    let right = AssetManifest::new("show".into(), 3, vec![second, first]);

    assert_eq!(left, right);
    assert!(left.is_valid());
    assert_eq!(left.assets.len(), 2);
    assert_eq!(left.by_content_id().len(), 2);

    let mut changed = left.clone();
    changed.assets[0].size_bytes = Some(999);
    assert!(!changed.is_valid());
}

#[test]
fn duplicate_content_has_one_transfer_requirement() {
    let manifest = AssetManifest::new(
        "show".into(),
        1,
        vec![
            image(&"a".repeat(64), "first"),
            image(&"a".repeat(64), "second"),
        ],
    );

    assert_eq!(manifest.assets.len(), 1);
    assert_eq!(manifest.assets[0].asset_id, "first");
}
