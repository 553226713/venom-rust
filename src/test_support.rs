//! Small immutable fixtures shared by unit tests without external files.

/// A minimal current-format dual-output project shared by unit tests.
pub const DUAL_PROJECTION: &str = r#"{
    "format_version": 3,
    "id": "dual-projection-test",
    "name": "Dual Projection Test",
    "frame_rate": { "numerator": 30, "denominator": 1 },
    "assets": [],
    "layers": [{
        "id": "picture",
        "name": "Picture",
        "cues": [
            { "id": "first", "start_frame": 0, "duration_frames": 100, "source_in_frame": 0, "asset_id": null, "output_id": null },
            { "id": "second", "start_frame": 100, "duration_frames": 800, "source_in_frame": 0, "asset_id": null, "output_id": null }
        ]
    }],
    "stage": {
        "width": 3440,
        "height": 1080,
        "outputs": [
            { "id": "left", "x": 0, "y": 0, "width": 1920, "height": 1080 },
            { "id": "right", "x": 1520, "y": 0, "width": 1920, "height": 1080 }
        ]
    }
}"#;
