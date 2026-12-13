use super::*;
use eframe::egui_wgpu::{RenderState, wgpu};

#[test]
fn editor_selects_visible_surface_and_updates_bounds_after_camera_move() {
    let ctx = egui::Context::default();
    let instance = wgpu::Instance::default();
    let state = pollster::block_on(RenderState::create(
        &Default::default(),
        &instance,
        None,
        Default::default(),
    ))
    .unwrap();
    gpu_scene::install(&ctx, &state);
    let mut editor = SceneView::default();
    let objects = [SceneObject::new(
        Primitive::TEMPLATES[1].clone(),
        "Plane".into(),
    )];
    let rect = Rect::from_min_size(pos2(0., 0.), vec2(1280., 720.));
    let mut selected = None;
    for step in 0..7 {
        let mut input = egui::RawInput {
            screen_rect: Some(rect),
            ..Default::default()
        };
        if step == 1 || step == 2 {
            input.events.push(egui::Event::PointerMoved(rect.center()));
            input.events.push(egui::Event::PointerButton {
                pos: rect.center(),
                button: egui::PointerButton::Primary,
                pressed: step == 1,
                modifiers: Default::default(),
            });
        }
        if step == 5 {
            editor.camera.yaw += 0.15;
        }
        let mut out = ctx.run_ui(input, |ui| {
            let (_, r) = ui.allocate_exact_size(rect.size(), egui::Sense::click_and_drag());
            editor.paint(ui, r.rect, &objects, selected.as_ref().map(|_| 0));
            if let Some(StageAction::SelectScene(id)) =
                editor.interact(ui, &r, &objects, &[], selected.as_deref(), None, true)
            {
                selected = id;
            }
        });
        out.textures_delta.clear();
        state
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
    }
    assert_eq!(selected.as_deref(), Some(objects[0].id.as_str()));
    assert_eq!(editor.viewport.as_ref().unwrap().surface.size, [1280, 720]);
    assert!(editor.bounds.unwrap().contains(pos2(0.5, 0.5)));
    editor.finish_tool();
    assert!(editor.viewport.is_some());
}

#[test]
fn imported_mesh_is_prepared_once_and_released_when_hidden() {
    use venom::producer::Document;
    let ctx = egui::Context::default();
    let state = pollster::block_on(RenderState::create(
        &Default::default(),
        &wgpu::Instance::default(),
        None,
        Default::default(),
    ))
    .unwrap();
    gpu_scene::install(&ctx, &state);
    let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    std::fs::create_dir(&root).unwrap();
    let mut doc = Document::create(&root.join("gpu.venom.json")).unwrap();
    doc.import_media(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/column.obj"),
    )
    .unwrap();
    let mut object = model_object(&doc.project().assets[0]).unwrap();
    doc.execute(SceneEdit::Add(object.clone())).unwrap();
    let mut models = Models::default();
    let mut scene = gpu_scene::Scene::default();
    let start = std::time::Instant::now();
    while !models.refresh(&doc, &ctx, &mut scene) {
        assert!(start.elapsed().as_secs() < 15);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(models.get(&object).is_some() && scene.contains(&object));
    object.position.x = 2.;
    doc.execute(SceneEdit::Update(object.clone())).unwrap();
    assert!(!models.refresh(&doc, &ctx, &mut scene) && !models.pending());
    object.visible = false;
    doc.execute(SceneEdit::Update(object.clone())).unwrap();
    assert!(models.refresh(&doc, &ctx, &mut scene));
    assert!(!scene.contains(&object));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn stage_tools_share_one_viewport_and_geometry_is_undoable() {
    use venom::producer::Document;
    let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    std::fs::create_dir(&root).unwrap();
    let mut doc = Document::create(&root.join("tools.venom.json")).unwrap();
    doc.execute(SceneEdit::Add(SceneObject::new(
        Primitive::TEMPLATES[1].clone(),
        "Hero".into(),
    )))
    .unwrap();
    let output = ScreenEdit::new_projector(&doc.project().stage);
    let id = output.id.clone();
    doc.edit_screen(ScreenEdit::Add(output)).unwrap();
    let ctx = egui::Context::default();
    let state = pollster::block_on(RenderState::create(
        &Default::default(),
        &wgpu::Instance::default(),
        None,
        Default::default(),
    ))
    .unwrap();
    gpu_scene::install(&ctx, &state);
    let mut view = SceneView::default();
    let mut renderer = StagePreviewRenderer::default();
    let routing = Default::default();
    let mut camera = None;
    // egui Area needs one invisible sizing pass before its content is
    // painted; warm it up so the labels below are found on the first click.
    let mut warmup = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(1280., 720.))),
            ..Default::default()
        },
        |ui| {
            view.draw(
                ui,
                &doc,
                None,
                Some(&id),
                None,
                false,
                true,
                (&mut renderer, vec![]),
                &routing,
                None,
                false,
            );
        },
    );
    warmup.textures_delta.clear();
    for label in [
        "Calibrate",
        "Finish calibration",
        "Geometry adjustment",
        "Done",
        "Hero",
        "demo.png",
    ] {
        let mut action_for_label = None;
        let mut pos = None;
        for step in 0..3 {
            let mut input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(1280., 720.))),
                ..Default::default()
            };
            if step > 0 {
                let pos = pos.unwrap_or_else(|| panic!("missing control {label}"));
                input.events.push(egui::Event::PointerMoved(pos));
                input.events.push(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: step == 1,
                    modifiers: Default::default(),
                });
            }
            let mut action = None;
            let mut out = ctx.run_ui(input, |ui| {
                action = view.draw(
                    ui,
                    &doc,
                    None,
                    Some(&id),
                    None,
                    false,
                    true,
                    (
                        &mut renderer,
                        if label == "demo.png" {
                            vec![PreviewFrame {
                                cue_id: "cue",
                                surface: None,
                                placement: None,
                                name: "demo.png",
                                output: None,
                                gain: 1.,
                                blend_outgoing: false,
                                content: venom::producer::PreviewContent::Transparent,
                            }]
                        } else {
                            vec![]
                        },
                    ),
                    &routing,
                    None,
                    false,
                );
            });
            if let Some(StageAction::Screen(edit)) = action {
                doc.edit_screen(*edit).unwrap();
            } else if action.is_some() {
                action_for_label = action;
            }
            if step == 0 {
                pos = out.shapes.iter().find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == tr(label) => {
                        Some(t.visual_bounding_rect().center())
                    }
                    _ => None,
                });
            }
            out.textures_delta.clear();
            let size = view.viewport.as_ref().unwrap().surface.size;
            assert!(
                (1000..1100).contains(&size[0]) && size[1] > 300,
                "{label} {size:?}"
            );
            assert!(*camera.get_or_insert(view.camera) == view.camera);
        }
        match label {
            "Calibrate" => assert!(view.survey.is_some()),
            "Finish calibration" => assert!(view.survey.is_none()),
            "demo.png" => assert!(
                view.tool == Tool::Placement
                    && matches!(action_for_label, Some(StageAction::Select(Some(_))))
            ),
            "Hero" => assert!(matches!(
                action_for_label,
                Some(StageAction::SelectScene(Some(_)))
            )),
            "Done" => assert!(view.tool == Tool::Select),
            _ => {}
        }
    }
    let calibration = doc
        .project()
        .stage
        .outputs
        .iter()
        .find(|output| output.id == id)
        .unwrap()
        .calibration
        .clone()
        .unwrap();
    doc.edit_screen(ScreenEdit::Calibrate {
        id: id.clone(),
        calibration: Some(calibration.with_mode(venom::model::ScreenWarpMode::Mesh)),
    })
    .unwrap();
    view.open_surfaces();
    assert!(view.tool == Tool::Surfaces);
    view.finish_tool();
    assert!(view.tool == Tool::Select);
    let mode = |doc: &Document| {
        doc.project()
            .stage
            .outputs
            .iter()
            .find(|o| o.id == id)
            .unwrap()
            .calibration
            .as_ref()
            .map(|c| c.mode)
    };
    assert_eq!(mode(&doc), Some(venom::model::ScreenWarpMode::Mesh));
    doc.undo().unwrap();
    assert_eq!(mode(&doc), Some(venom::model::ScreenWarpMode::Corners));
    doc.undo().unwrap();
    assert_eq!(mode(&doc), None);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn inspector_point_selection_opens_geometry_and_keeps_the_handle() {
    use crate::calibration_handle::CalibrationHandle;

    let mut view = SceneView::default();
    assert!(!view.wants_inspector());
    view.select_point("output", CalibrationHandle::Corner(2));
    assert!(view.wants_inspector());
    assert_eq!(
        view.selected_point("output"),
        Some(CalibrationHandle::Corner(2))
    );
    assert_eq!(view.selected_point("other"), None);
}
