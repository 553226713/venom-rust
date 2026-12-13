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
mod layout_routing;

#[path = "../gpu_scene/mod.rs"]
mod gpu_scene;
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
mod output_textures;
#[path = "../output_warp.rs"]
mod output_warp;
mod pending_action;
mod picker_kind;
mod placement_drag;
mod preview_sound;
#[path = "../projection/mod.rs"]
mod projection;
mod publication_center;
mod recent_project;
mod recent_projects;
mod ribbon;
mod scene3d;
#[path = "../scene_blend/mod.rs"]
mod scene_blend;
#[path = "../scene_geometry.rs"]
mod scene_geometry;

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
    venom::localization::set_language(
        venom::localization::Language::load()
            .unwrap_or_else(|_| venom::localization::Language::system_default()),
    );
    if path
        .as_deref()
        .is_some_and(|a| a == "--remote-status" || a == "--publish-active")
    {
        println!(
            "{}",
            local_show::Devices::load()?.publish(if path.unwrap() == "--remote-status" {
                "status"
            } else {
                "publish"
            })?
        );
        return Ok(());
    }
    if path
        .as_deref()
        .is_some_and(|a| a == "--host" || a == "--login")
    {
        return Ok(local_show::Devices::host(path.unwrap() == "--login")?);
    }
    if path.as_deref().is_some_and(|arg| arg == "--web-control") {
        println!("{}", local_show::Devices::load()?.web_link()?);
        std::thread::sleep(std::time::Duration::from_secs(8 * 3600));
        return Ok(());
    }
    if path.as_deref().is_some_and(|arg| arg == "--run-deployed") {
        local_show::LocalShow::test_start()?;
        return Ok(());
    }
    if path.as_deref().is_some_and(|arg| arg == "--local-service") {
        let id = args.next().ok_or("Missing session")?;
        return Ok(local_show::serve(&id.to_string_lossy())?);
    }
    if path
        .as_deref()
        .is_some_and(|arg| arg == "--help" || arg == "-h")
    {
        println!(
            "venom-producer [PROJECT.venom.json | --host | --login | --remote-status | --publish-active | --run-deployed | --web-control]"
        );
        return Ok(());
    }
    if args.next().is_some() {
        return Err(
            "Usage: venom-producer [PROJECT.venom.json | --host | --login | --remote-status | --publish-active | --run-deployed | --web-control]".into(),
        );
    }
    local_show::Devices::load()?.ensure_host()?;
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
