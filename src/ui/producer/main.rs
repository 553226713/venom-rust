mod app;
#[path = "../audio_device.rs"]
mod audio_device;
mod batch_drag;
mod binding_save;
mod calibration_drag;
mod calibration_handle;
mod calibration_nudge;
mod clipboard_target;
mod crop_handle;
mod cue_drag;
mod cue_marquee;
mod cut_drag;
#[path = "../dialog/mod.rs"]
mod dialog;
mod file_picker;
#[path = "../frame_texture.rs"]
mod frame_texture;
mod home;
mod inspector;
#[path = "../layer_geometry.rs"]
mod layer_geometry;
mod layout_calibration;
mod layout_canvas;
mod layout_routing;
mod layout_screens;
mod live_panel;
mod local_show;
#[path = "../localized_fonts.rs"]
mod localized_fonts;
mod marker_rename;
mod media_drop;
mod media_drop_zone;
mod media_import_job;
mod media_import_progress;
mod media_library;
#[path = "../output_routing/mod.rs"]
mod output_routing;
#[path = "../output_warp.rs"]
mod output_warp;
mod pending_action;
mod picker_kind;
mod placement_drag;
mod preview_sound;
mod publication_center;
mod recent_project;
mod recent_projects;
mod ribbon;
#[path = "../scene_blend/mod.rs"]
mod scene_blend;
#[path = "../scene_geometry.rs"]
mod scene_geometry;
mod screen_drag;
mod screen_properties;
mod selection;
mod settings_category;
mod settings_dialog;
mod shape_editor;
#[path = "../shape_mask/mod.rs"]
mod shape_mask;
mod stage_action;
mod stage_placement;
mod stage_preview;
mod stage_setup;
mod stage_view;
mod stage_viewport;
#[path = "../test_pattern.rs"]
mod test_pattern;
mod theme;
mod timeline_annotations;
mod timeline_command;
mod timeline_dock;
mod timeline_interaction;
mod timeline_menus;
mod timeline_navigation;
mod timeline_selection;
mod timeline_snap;
mod timeline_tool;
mod timeline_view;
mod timeline_window;
mod track_header;
mod track_rename;
mod track_rows;
#[path = "../warp_map.rs"]
mod warp_map;

use std::{error::Error, path::PathBuf};

use eframe::egui;

use app::ProducerApp;

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args_os().skip(1);
    let path = args.next();
    if path
        .as_deref()
        .is_some_and(|arg| arg == "--help" || arg == "-h")
    {
        println!("venom-producer [PROJECT.venom.json]");
        return Ok(());
    }
    if args.next().is_some() {
        return Err("Usage: venom-producer [PROJECT.venom.json]".into());
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1240.0, 780.0])
            .with_min_inner_size([870.0, 590.0])
            .with_maximized(true),
        ..Default::default()
    };
    eframe::run_native(
        "Venom Producer",
        options,
        Box::new(move |context| {
            scene_blend::install(context);
            theme::install(&context.egui_ctx);
            Ok(Box::new(ProducerApp::new(
                path.map(PathBuf::from),
                &context.egui_ctx,
            )))
        }),
    )?;
    Ok(())
}
