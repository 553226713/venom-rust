use std::time::Duration;
use venom::localization::tr;

use eframe::egui::{self, Align2, Color32, FontId, Rect, vec2};
use venom::{
    playback::{MonotonicClock, PlaybackCommand, PlaybackState},
    runner::{ClusterConnection, ClusterScene, Runner},
};

use super::{runner_scene::RunnerScene, scene_geometry::draw_pattern, video_preview::VideoPreview};

pub struct RunnerPreview {
    runner: Runner<MonotonicClock>,
    cluster: Option<ClusterConnection>,
    video: VideoPreview,
    scene: RunnerScene,
    projectors: super::projector::Projectors,
    staged: Option<(u64, super::projector::Projectors)>,
    open_saved_outputs: bool,
    hide_dashboard: bool,
    heartbeat: Option<(std::path::PathBuf, std::time::Instant)>,
}

impl RunnerPreview {
    pub fn new(
        runner: Runner<MonotonicClock>,
        cluster: Option<ClusterConnection>,
        open_saved_outputs: bool,
        hide_dashboard: bool,
    ) -> Self {
        Self {
            heartbeat: std::env::var_os("VENOM_HEARTBEAT")
                .map(|path| (path.into(), std::time::Instant::now())),
            runner,
            cluster,
            video: VideoPreview::default(),
            scene: RunnerScene::default(),
            projectors: super::projector::Projectors::default(),
            staged: None,
            open_saved_outputs,
            hide_dashboard,
        }
    }

    fn local_controls(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.button(tr("Play")).clicked() {
                self.runner.apply(PlaybackCommand::Play);
            }
            if ui.button(tr("Pause")).clicked() {
                self.runner.apply(PlaybackCommand::Pause);
            }
            if ui.button(tr("Stop")).clicked() {
                self.runner.apply(PlaybackCommand::Stop);
            }
            let mut target = self.runner.snapshot().frame;
            let last_frame = self.runner.show().timeline.last_frame();
            if ui
                .add(egui::Slider::new(&mut target, 0..=last_frame).text(tr("Frame")))
                .changed()
            {
                self.runner.apply(PlaybackCommand::Seek(target));
            }
        });
    }

    fn present_outputs(
        &mut self,
        ui: &mut egui::Ui,
        frame: &eframe::Frame,
        state: PlaybackState,
        scene: &ClusterScene,
    ) {
        self.projectors
            .update(frame, self.runner.id(), &scene.program);
        let ready = self.projectors.prepare(ui.ctx(), scene);
        if let Some(connection) = &self.cluster {
            connection.set_projection_ready(ready);
            self.projectors.black = connection.black();
            self.projectors.program_outputs =
                connection.output_state(self.projectors.status(&scene.program));
            if let Some(path) = std::env::var_os("VENOM_PROGRAM_FILE") {
                self.projectors.program_outputs =
                    venom::local_settings::read(std::path::Path::new(&path))
                        .ok()
                        .flatten()
                        .unwrap_or_default()
            }
        }
        if !ready && !self.hide_dashboard {
            ui.label(
                self.projectors
                    .error()
                    .unwrap_or_else(|| tr("Preparing 3D output…")),
            );
        }
        if self.open_saved_outputs
            && matches!(
                state,
                PlaybackState::Playing
                    | PlaybackState::Paused
                    | PlaybackState::WaitingForGo
                    | PlaybackState::Ended
            )
        {
            self.open_saved_outputs = false;
            self.projectors.open_saved(&scene.program);
        }
        if !self.hide_dashboard {
            self.projectors.controls(ui, frame, &scene.program);
        }
        if let Some(connection) = &self.cluster {
            connection.set_output_error(self.projectors.error());
        }
        self.projectors.present(ui.ctx(), scene);
    }
}

impl eframe::App for RunnerPreview {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        if self.hide_dashboard {
            [0.0; 4]
        } else {
            Color32::from_rgba_unmultiplied(12, 12, 12, 180).to_normalized_gamma_f32()
        }
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some((path, last)) = &mut self.heartbeat
            && last.elapsed() >= Duration::from_secs(2)
        {
            let _ = std::fs::write(path, []);
            *last = std::time::Instant::now();
        }
        // Keep updating deferred output windows while the root is hidden.
        if self.cluster.is_some() {
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
            ctx.request_repaint_after(Duration::from_millis(33));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        if let Some(connection) = &self.cluster
            && let Some((id, scene)) = connection.staged_scene()
        {
            if self.staged.as_ref().is_none_or(|(s, _)| *s != id) {
                self.staged = Some((id, Default::default()));
            }
            let projectors = &mut self.staged.as_mut().unwrap().1;
            projectors.update(frame, self.runner.id(), &scene.program);
            let ready = projectors.prepare(ui.ctx(), &scene);
            connection.prepared_outputs(
                id,
                projectors.status(&scene.program),
                ready,
                projectors.error().map(str::to_owned),
            );
        }
        let cluster = self.cluster.as_ref().map(ClusterConnection::view);
        if let Some((id, _)) = &self.staged
            && cluster.as_ref().and_then(|v| v.session) == Some(*id)
        {
            self.projectors.take_prepared(self.staged.take().unwrap().1);
            self.open_saved_outputs = true;
        }
        if self.hide_dashboard {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Visible(false));
            if let Some(view) = cluster
                && let (Some(snapshot), Some(scene)) = (view.playback, view.scene)
            {
                self.present_outputs(ui, frame, snapshot.state, &scene);
            }
            ui.ctx().request_repaint_after(Duration::from_millis(16));
            return;
        }
        ui.heading(self.runner.id());

        if let Some(view) = &cluster {
            ui.label(if view.connected {
                tr("Director connected")
            } else {
                tr("Waiting for Director")
            });
            ui.ctx().request_repaint_after(Duration::from_millis(16));
            if view.playback.is_none() {
                if let Some(error) = &view.asset_error {
                    ui.label(error);
                }
                return;
            }
        } else {
            self.local_controls(ui);
        }
        let snapshot = cluster
            .as_ref()
            .and_then(|view| view.playback)
            .unwrap_or_else(|| self.runner.snapshot());
        ui.label(tr(&format!("{:?}", snapshot.state)).to_owned());
        if self.cluster.is_none() && snapshot.state == PlaybackState::Playing {
            ui.ctx().request_repaint_after(Duration::from_millis(16));
        }

        if let Some(view) = &cluster
            && let Some(scene) = &view.scene
        {
            ui.label(venom::localization::message(
                "Show frame {frame}",
                &[("frame", &snapshot.frame)],
            ));
            self.present_outputs(ui, frame, snapshot.state, scene);
            self.scene.draw(ui, scene, view.asset_error.as_deref());
            return;
        }
        let hidden = cluster.as_ref().is_some_and(|view| view.hidden);
        if let Some(view) = cluster.filter(|view| view.expects_media) {
            if let Some(frame) = view.video_frame {
                ui.label(venom::localization::message(
                    "Show frame {frame}",
                    &[("frame", &snapshot.frame)],
                ));
                self.video.draw(ui, &frame);
            } else {
                ui.label(
                    view.asset_error
                        .as_deref()
                        .unwrap_or(tr("Preparing media…")),
                );
            }
            return;
        }
        self.video = VideoPreview::default();
        let (rect, _) = ui.allocate_exact_size(
            vec2(ui.available_width(), ui.available_height()),
            egui::Sense::hover(),
        );
        let painter = ui.painter_at(rect);
        if hidden {
            painter.rect_filled(rect, 0.0, Color32::BLACK);
            return;
        }
        draw_pattern(&painter, rect, 1.0);
        let label = Rect::from_center_size(rect.center(), vec2(160.0, 60.0));
        painter.rect_filled(label, 0.0, Color32::BLACK);
        painter.text(
            label.center(),
            Align2::CENTER_CENTER,
            format!("{:06}", snapshot.frame),
            FontId::monospace(38.0),
            Color32::WHITE,
        );
    }
}
