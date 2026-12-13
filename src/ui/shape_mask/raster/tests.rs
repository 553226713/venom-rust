use venom::model::{BezierNode, Outline};

use super::*;

#[test]
fn rasterizes_holes_antialiases_boundaries_and_feathers_edges() {
    let rectangle = |start, end| {
        [[start, start], [end, start], [end, end], [start, end]]
            .into_iter()
            .map(BezierNode::corner)
            .collect()
    };
    let mut shape = ProjectionShape {
        id: "arch".into(),
        name: "Arch".into(),
        outline: Outline {
            contours: vec![rectangle(23, 180), rectangle(74, 126)],
        },
        feather: 0,
        locked: false,
        keep_inside: false,
        visible: true,
    };
    let size = [40, 40];
    let get = |raster: &[u8], x, y: usize| raster[y * 40 + x];
    let hard = rasterize(&shape, size, [200.0; 2], size);
    assert_eq!(get(&hard, 2, 20), 0);
    assert_eq!(get(&hard, 20, 20), 0);
    assert_eq!(get(&hard, 8, 20), 255);
    assert!((1..255).contains(&get(&hard, 4, 20)));
    shape.feather = 6;
    let soft = rasterize(&shape, size, [200.0; 2], size);
    assert!((1..255).contains(&get(&soft, 2, 20)));
}

#[test]
fn editor_raster_size_preserves_aspect_ratio_and_never_upscales() {
    assert_eq!(resolution([3840, 2160], 512), [512, 288]);
    assert_eq!(resolution([3840, 2160], 1024), [1024, 576]);
    assert_eq!(resolution([360, 640], 512), [288, 512]);
    assert_eq!(resolution([160, 90], 512), [160, 90]);
    assert_eq!(resolution([1, 4096], 512), [1, 512]);
}
