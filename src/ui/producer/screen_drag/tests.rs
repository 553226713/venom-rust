use super::*;

fn output(id: &str, x: u32, width: u32) -> StageOutput {
    StageOutput {
        calibration: None,
        test_pattern: None,
        masks: Vec::new(),
        edge_blend: Default::default(),
        black_level: Default::default(),
        color: Default::default(),
        rotation: Default::default(),
        id: id.into(),
        name: None,
        x,
        y: 10,
        width: NonZeroU32::new(width).unwrap(),
        height: NonZeroU32::new(20).unwrap(),
    }
}

#[test]
fn drag_snaps_without_moving_fixed_edges_and_clamps_to_stage() {
    let original = output("left", 20, 30);
    let stage = Stage {
        surfaces: Vec::new(),
        width: NonZeroU32::new(100).unwrap(),
        height: NonZeroU32::new(50).unwrap(),
        outputs: vec![original.clone(), output("right", 75, 25)],
    };
    let mut drag = ScreenDrag {
        original,
        handle: CropHandle::MOVE,
        scale: 2.0,
    };
    let delta = Vec2::new(46.0, 0.0);
    assert_eq!(drag.crop(&stage, delta, true).x, 45);
    assert_eq!(drag.crop(&stage, delta, false).x, 43);
    drag.handle = CropHandle { x: 1, y: 0 };
    let resized = drag.crop(&stage, Vec2::new(46.0, 500.0), true);
    assert_eq!((resized.x, resized.y, resized.width.get()), (20, 10, 55));
    let limit = drag.crop(&stage, Vec2::new(500.0, 0.0), false);
    assert_eq!(limit.width.get(), 80);
    assert_eq!(
        drag.crop(&stage, Vec2::new(-500.0, 0.0), false).width.get(),
        1
    );
    assert!(stage.contains(&limit));
}
