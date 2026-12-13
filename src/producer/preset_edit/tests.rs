use super::*;
use crate::{
    model::{OutputRotation, OutputTestPattern},
    producer::{Document, ScreenEdit},
};

fn example() -> Project {
    serde_json::from_str(crate::test_support::DUAL_PROJECTION).unwrap()
}

#[test]
fn preset_roundtrip_preserves_patterns_and_undo_restores_all_outputs() {
    let mut project = example();
    let a = &mut project.stage.outputs[0];
    a.test_pattern = Some(OutputTestPattern::Grid);
    a.color.temperature = 3200;
    a.black_level.blue = 0.03;
    a.rotation = OutputRotation::Clockwise90;
    let path = std::env::temp_dir().join(format!("{}.venom.json", uuid::Uuid::new_v4()));
    let file = path.with_extension("calibration.json");
    project_file::create(&path, &project).unwrap();
    let mut doc = Document::open(&path).unwrap();
    doc.execute(PresetEdit::Save(" Test ".into())).unwrap();
    assert!(doc.execute(PresetEdit::Save("Test".into())).is_err());
    doc.save().unwrap();
    let mut doc = Document::open(&path).unwrap();
    let preset = &doc.project().calibration_presets[0];
    assert!(preset.stage.outputs[0].test_pattern.is_none());
    project_file::export_preset(&file, preset).unwrap();
    assert!(project_file::export_preset(&file, preset).is_err());
    doc.execute(PresetEdit::Delete("Test".into())).unwrap();
    let mut next = doc.project().stage.outputs[0].clone();
    next.color.temperature = 9200;
    next.test_pattern = None;
    doc.edit_screen(ScreenEdit::Update(next)).unwrap();
    let before = doc.project().stage.clone();
    doc.execute(PresetEdit::Import(
        project_file::load_preset(&file).unwrap(),
    ))
    .unwrap();
    assert_eq!(doc.project().stage, before);
    doc.execute(PresetEdit::Apply("Test".into())).unwrap();
    project.stage.outputs[0].test_pattern = None;
    assert_eq!(doc.project().stage, project.stage);
    doc.undo();
    assert_eq!(doc.project().stage, before);
    doc.redo();
    assert_eq!(doc.project().stage, project.stage);
    std::fs::write(&file, b"{}").unwrap();
    assert!(project_file::load_preset(&file).is_err());
    std::fs::remove_file(file).unwrap();
    std::fs::remove_file(path).unwrap();
}

#[test]
fn unique_names_remap_the_blend_pair_after_reordering() {
    let mut p = example();
    ScreenEdit::PairBlend {
        id: "left".into(),
        peer: Some("right".into()),
    }
    .apply(&mut p)
    .unwrap();
    let mut preset = CalibrationPreset::capture("A", &p.stage);
    for o in &mut p.stage.outputs {
        o.name = Some(o.id.clone());
        o.id = format!("new-{}", o.id);
    }
    p.stage.outputs.reverse();
    let result = preset.resolve(&p.stage).unwrap();
    assert_eq!(result[0].blend_partner.as_deref(), Some("new-left"));
    assert_eq!(result[1].blend_partner.as_deref(), Some("new-right"));
    assert_eq!(result[0].x, 1520);
    p.stage.outputs[0].name = Some("left".into());
    assert!(preset.resolve(&p.stage).is_err());
    preset.stage.outputs[0].edge_blend.right = 1.0;
    assert!(project_file::validate_preset(&preset).is_err());
}
