use std::{fs, num::NonZeroU32};

use crate::{
    model::FrameRate,
    producer::{CueAction, CueEdit, Document},
    project_file,
};

use super::ShowClipboard;

#[test]
fn transfers_a_cue_and_its_asset_across_rates_and_reuses_the_imported_asset() {
    let dir = std::env::temp_dir().join(format!("venom-clipboard-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(dir.join("source")).unwrap();
    fs::create_dir_all(dir.join("target")).unwrap();
    let source_path = dir.join("source/show.venom.json");
    let target_path = dir.join("target/show.venom.json");
    let image_path = dir.join("source/lobby.png");
    image::RgbaImage::from_pixel(1, 1, image::Rgba([20, 40, 60, 255]))
        .save(&image_path)
        .unwrap();

    let mut source = Document::create(&source_path).unwrap();
    source.import_media(&image_path).unwrap();
    let asset_id = source.project().assets[0].id.clone();
    source
        .place_media(&asset_id, None, 0, "cue".into())
        .unwrap();
    source
        .edit_cue(&CueEdit {
            cue_id: "cue".into(),
            action: CueAction::SetRange {
                start: 20,
                duration: 30,
                source_in: 15,
            },
        })
        .unwrap();
    let payload = ShowClipboard::parse(&ShowClipboard::copy_cue(&source, "cue").unwrap()).unwrap();

    Document::create(&target_path).unwrap();
    let mut program = project_file::load(&target_path).unwrap();
    program.frame_rate = FrameRate::new(NonZeroU32::new(24).unwrap(), NonZeroU32::MIN);
    project_file::save(&target_path, &program).unwrap();
    let mut target = Document::open(&target_path).unwrap();
    target.paste_cue(&payload, None, 45, "copy".into()).unwrap();
    let imported_id = target.project().assets[0].id.clone();
    let cue = target.project().cue("copy").unwrap();
    assert_eq!(
        (
            cue.start_frame,
            cue.duration_frames.get(),
            cue.source_in_frame
        ),
        (45, 24, 12)
    );
    assert_eq!(cue.asset_id.as_deref(), Some(imported_id.as_str()));
    assert_ne!(imported_id, asset_id);

    let content =
        ShowClipboard::parse(&ShowClipboard::copy_media(&source, &asset_id).unwrap()).unwrap();
    assert_eq!(target.paste_media(&content).unwrap(), imported_id);
    let baseline = target.project().clone();
    assert!(
        target
            .paste_cue(&payload, None, 50, "overlap".into())
            .is_err()
    );
    assert_eq!(target.project(), &baseline);
    target.undo();
    assert!(target.project().cue("copy").is_none());
    target.redo();
    assert_eq!(target.project(), &baseline);
    target.save().unwrap();
    let mut reopened = Document::open(&target_path).unwrap();
    reopened.validate().unwrap();
    assert_eq!(reopened.project(), &baseline);
    assert_eq!(source.project().cue("cue").unwrap().start_frame, 20);
    fs::remove_dir_all(dir).unwrap();
}
