use eframe::egui::{self, Color32, vec2};
use venom::localization::tr;
use venom::{
    model::{ColorCorrection, OutputTestPattern, StageOutput},
    runner::{ClusterContent, ClusterScene},
};

use super::{
    frame_texture::FrameTexture,
    layer_geometry::LayerGeometry,
    scene_blend::{BlendImage, SceneBlend, draw_output_finish},
    scene_geometry::fit_stage,
    test_pattern::TestPatternTexture,
};

#[derive(Default)]
pub struct RunnerScene {
    pub projections: std::sync::Arc<std::sync::Mutex<crate::projection::Projections>>,
    blend: SceneBlend,
    textures: Vec<FrameTexture>,
    masks: crate::shape_mask::OutputMask,
    content_pattern: TestPatternTexture,
    test_pattern: TestPatternTexture,
}

impl RunnerScene {
    pub fn draw(&mut self, ui: &mut egui::Ui, scene: &ClusterScene, error: Option<&str>) {
        self.render(ui, scene, None, error);
    }

    pub fn draw_output(&mut self, ui: &mut egui::Ui, scene: &ClusterScene, output: &StageOutput) {
        self.render(ui, scene, Some(output), None);
    }

    fn render(
        &mut self,
        ui: &mut egui::Ui,
        scene: &ClusterScene,
        output: Option<&StageOutput>,
        error: Option<&str>,
    ) {
        let (viewport, _) = ui.allocate_exact_size(ui.available_size(), egui::Sense::hover());
        let painter = ui.painter_at(viewport);
        painter.rect_filled(viewport, 0, Color32::BLACK);
        let (canvas, view, scale) = fit_stage(viewport, &scene.program.stage, output);

        let warp = if let Some(o) = output {
            let Ok(w) = self
                .projections
                .lock()
                .unwrap()
                .warp(o, view, &painter, false)
            else {
                return;
            };
            w
        } else {
            None
        };
        let painter = painter.with_clip_rect(view);
        self.textures
            .resize_with(scene.layers.len(), FrameTexture::default);
        self.blend.trim(scene.layers.len());
        let pending = scene
            .layers
            .iter()
            .any(|layer| matches!(layer.content, ClusterContent::Unavailable));
        let stage = &scene.program.stage;
        let pixels = [stage.width.get() as usize, stage.height.get() as usize];
        let mut layers = scene.layers.iter().enumerate();
        let color = output.map_or_else(ColorCorrection::neutral, |output| output.color);
        while let Some((index, layer)) = layers.next() {
            let geometry =
                LayerGeometry::new(canvas, scale, layer.output.as_ref(), layer.placement);
            if layer.blend_outgoing
                && let Some((_, incoming)) = layers.next()
            {
                self.blend.draw(
                    &painter,
                    [
                        geometry,
                        LayerGeometry::new(
                            canvas,
                            scale,
                            incoming.output.as_ref(),
                            incoming.placement,
                        ),
                    ],
                    index,
                    [blend_image(&layer.content), blend_image(&incoming.content)],
                    [layer.gain, incoming.gain],
                    (
                        [layer.surface.as_ref(), incoming.surface.as_ref()],
                        canvas,
                        pixels,
                    ),
                    warp.as_ref(),
                    color,
                );
                continue;
            }
            if layer.surface.is_some() || warp.as_ref().is_some_and(|w| w.projection.is_some()) {
                self.blend.draw(
                    &painter,
                    [geometry; 2],
                    index,
                    [blend_image(&layer.content), BlendImage::Transparent],
                    [layer.gain, 0.0],
                    ([layer.surface.as_ref(), None], canvas, pixels),
                    warp.as_ref(),
                    color,
                );
                continue;
            }
            let painter = painter.with_clip_rect(geometry.bounds());
            let gain = layer.gain * geometry.opacity;
            match &layer.content {
                ClusterContent::TestPattern => self.content_pattern.draw(
                    &painter,
                    geometry.area,
                    OutputTestPattern::ColorBars,
                    warp.as_ref(),
                    pixels,
                    gain,
                    color,
                ),
                ClusterContent::Frame(frame) => self.textures[index].draw_fitted_warped(
                    &painter,
                    geometry.area,
                    frame,
                    gain,
                    geometry.fit,
                    color,
                    warp.as_ref(),
                ),
                ClusterContent::Unavailable | ClusterContent::Transparent => {}
            }
        }
        if let Some(output) = output {
            if let Some(pattern) = output.test_pattern {
                self.test_pattern.draw(
                    &painter,
                    view,
                    pattern,
                    warp.as_ref(),
                    [output.width.get() as usize, output.height.get() as usize],
                    1.0,
                    color,
                );
            }
            self.masks.draw(
                &painter,
                view,
                &output.masks,
                [output.width.get() as usize, output.height.get() as usize],
            );
            draw_output_finish(&painter, view, output);
        }
        if pending && output.is_none() {
            let message = error.unwrap_or(tr("Preparing programme media…"));
            let label = painter.layout(
                message.to_owned(),
                egui::FontId::proportional(13.0),
                Color32::WHITE,
                (canvas.width() - 20.0).max(1.),
            );
            let rect = egui::Align2::LEFT_BOTTOM
                .anchor_size(canvas.left_bottom() + vec2(9.0, -9.0), label.size());
            painter.rect_filled(rect.expand(5.0), 2.0, Color32::BLACK);
            painter.galley(rect.min, label, Color32::WHITE);
        }
    }
}

fn blend_image(content: &ClusterContent) -> BlendImage {
    match content {
        ClusterContent::TestPattern => BlendImage::Pattern,
        ClusterContent::Frame(frame) => BlendImage::Media(frame.clone()),
        _ => BlendImage::Transparent,
    }
}
