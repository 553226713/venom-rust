use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

use eframe::egui::{self, Color32, Key, ViewportBuilder, ViewportCommand, ViewportId, pos2, vec2};
use venom::{model::StageOutput, runner::ClusterScene};

use crate::runner_scene::RunnerScene;

use crate::output_routing::display::Display;

#[derive(Default)]
pub(super) struct OutputWindow {
    renderer: Arc<Mutex<RunnerScene>>,
    closed: Arc<AtomicBool>,
}

impl OutputWindow {
    pub(super) fn closed(&self) -> bool {
        self.closed.load(Ordering::Relaxed)
    }

    pub(super) fn show(
        &self,
        ctx: &egui::Context,
        scene: &Arc<ClusterScene>,
        output: &StageOutput,
        monitor: Option<&Display>,
        index: usize,
    ) {
        let id = ViewportId::from_hash_of(("projector-output", &output.id));
        let mut builder = ViewportBuilder::default()
            .with_title(format!("Venom Output · {}", output.display_name()))
            .with_active(false);
        if let Some(monitor) = monitor {
            let scale = ctx.pixels_per_point();
            let [x, y] = monitor.origin.map(|value| f32::from(value) / scale);
            let [width, height] = monitor.size.map(|value| f32::from(value) / scale);
            builder = builder
                .with_position(pos2(x, y))
                .with_inner_size(vec2(width, height))
                .with_decorations(false)
                .with_resizable(false)
                .with_always_on_top()
                .with_clamp_size_to_monitor_size(false);
        } else {
            let step = (index % 4) as f32;
            builder = builder
                .with_position(pos2(
                    32.0 + (step % 2.0) * 520.0,
                    80.0 + (step / 2.0).floor() * 340.0,
                ))
                .with_inner_size(vec2(480.0, 280.0));
        }
        let windowed = monitor.is_none();
        let renderer = self.renderer.clone();
        let closed = self.closed.clone();
        let scene = scene.clone();
        let output = output.clone();
        ctx.show_viewport_deferred(id, builder, move |ui, _| {
            let ctx = ui.ctx();
            if ctx
                .input(|input| input.viewport().close_requested() || input.key_pressed(Key::Escape))
            {
                closed.store(true, Ordering::Relaxed);
                ctx.send_viewport_cmd(ViewportCommand::Close);
                ctx.request_repaint_of(ViewportId::ROOT);
                return;
            }
            if windowed && ctx.input(|input| input.key_pressed(Key::F11)) {
                let fullscreen = ctx.input(|input| input.viewport().fullscreen.unwrap_or(false));
                ctx.send_viewport_cmd(ViewportCommand::Fullscreen(!fullscreen));
            }
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(Color32::BLACK))
                .show(ui, |ui| {
                    renderer.lock().unwrap().draw_output(ui, &scene, &output)
                });
        });
        ctx.request_repaint_of(id);
    }
}
