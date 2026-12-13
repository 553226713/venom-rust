mod audio_device;
mod frame_texture;
mod layer_geometry;
mod localized_fonts;
mod output_routing;
mod output_warp;
mod projection;
mod projector;
mod gpu_scene;
mod runner_preview;
mod runner_scene;
mod scene_blend;
mod scene_geometry;
mod shape_mask;
mod test_pattern;
mod video_preview;
mod warp_map;

use std::{error::Error, fs, net::SocketAddr, path::PathBuf};

use venom::{
    model::Show,
    playback::MonotonicClock,
    runner::{ClusterConnection, Runner},
};

use audio_device::AudioDevice;
use output_routing::LOCAL_RUNNER_ID;
use runner_preview::RunnerPreview;

fn main() -> Result<(), Box<dyn Error>> {
    let mut audio_enabled = false;
    let mut open_saved_outputs = false;
    let mut hide_dashboard = false;
    let arguments: Vec<_> = std::env::args()
        .skip(1)
        .filter(|arg| {
            if arg == "--audio" {
                audio_enabled = true;
                false
            } else if arg == "--open-saved-outputs" {
                open_saved_outputs = true;
                false
            } else if arg == "--hide-dashboard" {
                hide_dashboard = true;
                false
            } else {
                true
            }
        })
        .collect();
    let mut args = arguments.into_iter();
    let node_id = args.next().unwrap_or_else(|| LOCAL_RUNNER_ID.into());
    if matches!(node_id.as_str(), "--help" | "-h") {
        println!(
            "venom-runner [NODE_ID] [DIRECTOR_ADDRESS] [CACHE_DIRECTORY] [--audio] [--open-saved-outputs] [--hide-dashboard]"
        );
        return Ok(());
    }
    let address = args
        .next()
        .map(|address| address.parse::<SocketAddr>())
        .transpose()?;
    let cache = args
        .next()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("target/cache"));
    if address.is_some() {
        fs::create_dir_all(&cache)?;
    }

    if audio_enabled && address.is_none() {
        return Err("--audio requires a Director address".into());
    }
    if hide_dashboard && (!open_saved_outputs || address.is_none()) {
        return Err("--hide-dashboard requires a Director address and --open-saved-outputs".into());
    }
    let audio = audio_enabled.then(AudioDevice::open).transpose()?;
    let rate = audio.as_ref().map(AudioDevice::rate);
    let title = format!("Venom Runner · {node_id}");
    let cluster = address
        .map(|address| ClusterConnection::start(address, node_id.clone(), cache, rate))
        .transpose()?;
    let _audio_stream = audio
        .zip(cluster.as_ref())
        .map(|(device, connection)| device.start(connection.audio()))
        .transpose()?;
    let runner = Runner::new(node_id, Show::test_pattern(), MonotonicClock::default());
    let mut options = eframe::NativeOptions::default();
    if hide_dashboard {
        // eframe maps the root once when it paints its first frame.
        options.viewport = options
            .viewport
            .with_inner_size([1.0, 1.0])
            .with_decorations(false)
            .with_transparent(true)
            .with_taskbar(false)
            .with_active(false);
    }
    eframe::run_native(
        &title,
        options,
        Box::new(|context| {
            use venom::localization::{Language, set_language};
            set_language(Language::load().unwrap_or_else(|_| Language::system_default()));
            let mut fonts = eframe::egui::FontDefinitions::default();
            localized_fonts::add_chinese(&mut fonts);
            context.egui_ctx.set_fonts(fonts);
            scene_blend::install(context);
            Ok(Box::new(RunnerPreview::new(
                runner,
                cluster,
                open_saved_outputs,
                hide_dashboard,
            )))
        }),
    )?;
    Ok(())
}
