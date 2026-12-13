use std::time::Duration;

use eframe::egui::{self, Align2, Color32, FontId, Rect, vec2};
use venom::{
    localization::tr,
    model::{ColorCorrection, OutputTestPattern, StageOutput},
    producer::{CueDraft, Document, Preview, PreviewContent, PreviewFrame},
};

use super::{
    frame_texture::FrameTexture,
    layer_geometry::LayerGeometry,
    scene_blend::{
        BlendImage, draw_output_finish,
        stage_projection::{ProjectorTexture, StageProjectionRenderer},
    },
    scene_geometry::output_rect,
    theme,
};

/// Shared renderer for the scene and its editing tools.
#[derive(Default)]
pub struct StagePreviewRenderer {
    projections: crate::projection::Projections,
    projection: StageProjectionRenderer,
    preview: Preview,
    views: std::collections::HashMap<Option<String>, super::output_textures::OutputTextures>,
}

impl StagePreviewRenderer {
    pub fn reset_media(&mut self) {
        *self = Self::default();
    }

    pub fn prepare_outputs(
        &mut self,
        ctx: &egui::Context,
        document: &Document,
        draft: Option<&venom::model::StageOutput>,
    ) {
        let project = document.project();
        if project
            .stage
            .outputs
            .iter()
            .any(|o| o.projector.as_ref().is_some_and(|p| p.enabled))
        {
            let path = document.path().to_owned();
            let assets: Vec<_> = project
                .assets
                .iter()
                .filter(|a| matches!(a.content.extension(), Some("glb" | "obj")))
                .cloned()
                .collect();
            let mut outputs = std::borrow::Cow::Borrowed(project.stage.outputs.as_slice());
            if let Some(draft) = draft
                && let Some(i) = outputs.iter().position(|o| o.id == draft.id)
            {
                outputs.to_mut()[i] = draft.clone();
            }
            self.projections.update(
                ctx,
                &outputs,
                &project.scene_objects,
                |id| project.asset(id).map(|a| a.content.clone()),
                move |id| {
                    venom::model::MeshModel::load(
                        &path,
                        assets
                            .iter()
                            .find(|a| a.id == id)
                            .ok_or_else(|| std::io::Error::other(id.to_owned()))?,
                    )
                    .map(std::sync::Arc::new)
                },
            );
        } else {
            self.projections = Default::default();
        }
    }

    pub fn frames<'a>(
        &mut self,
        document: &'a Document,
        frame: u64,
        drafts: &[CueDraft<'a>],
        solo: Option<&str>,
    ) -> Vec<PreviewFrame<'a>> {
        self.views.retain(|id, _| {
            id.as_ref()
                .is_none_or(|id| document.project().stage.outputs.iter().any(|o| o.id == *id))
        });
        self.preview.frames(document, frame, drafts, solo)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        painter: &egui::Painter,
        canvas: Rect,
        scale: f32,
        frames: &[PreviewFrame<'_>],
        output: Option<&StageOutput>,
        stage_pixels: [usize; 2],
        mask_draft: bool,
    ) {
        if !frames.is_empty()
            || output.is_none()
            || output.is_some_and(|o| o.test_pattern.is_some())
        {
            painter.rect_filled(
                output.map_or(canvas, |o| output_rect(canvas, scale, o)),
                0,
                Color32::BLACK,
            );
        }
        let warp = if let Some(o) = output {
            let Ok(w) = self
                .projections
                .warp(o, output_rect(canvas, scale, o), painter, true)
            else {
                return;
            };
            w
        } else {
            None
        };
        self.render(
            painter,
            canvas,
            scale,
            frames,
            output,
            stage_pixels,
            mask_draft,
            warp,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_scene(
        &mut self,
        painter: &egui::Painter,
        rect: Rect,
        frames: &[PreviewFrame<'_>],
        pixels: [usize; 2],
        map: eframe::egui_wgpu::wgpu::TextureView,
        world: eframe::egui_wgpu::wgpu::TextureView,
        outputs: &[StageOutput],
    ) {
        if self.projections.building() {
            painter
                .ctx()
                .request_repaint_after(Duration::from_millis(50));
        }
        if frames.iter().any(|frame| {
            matches!(
                &frame.content,
                PreviewContent::Loading | PreviewContent::Unavailable(_)
            )
        }) {
            painter
                .ctx()
                .request_repaint_after(Duration::from_millis(20));
        }
        let ready: Vec<_> = outputs
            .iter()
            .filter(|output| output.visible && output.projector.as_ref().is_some_and(|p| p.enabled))
            .filter_map(|output| {
                let (warp, weight) = self.projections.views(&output.id);
                let weight = weight?;
                Some((output.clone(), ProjectorTexture { warp, weight }))
            })
            .collect();
        if !ready.is_empty()
            && self
                .projection
                .draw(painter, rect, frames, &ready, world, pixels)
        {
            return;
        }
        if outputs
            .iter()
            .any(|output| output.visible && output.projector.as_ref().is_some_and(|p| p.enabled))
        {
            painter
                .ctx()
                .request_repaint_after(Duration::from_millis(50));
            // Never fall back to the raw stage image while a projector is
            // enabled: the scene must only show the composer's final output.
            return;
        }
        let scale = rect.width() / pixels[0] as f32;
        let canvas = Rect::from_min_size(rect.min, vec2(rect.width(), scale * pixels[1] as f32));
        self.render(
            painter,
            canvas,
            scale,
            frames,
            None,
            pixels,
            false,
            Some(crate::output_warp::OutputWarp::projected(rect, map)),
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn render(
        &mut self,
        painter: &egui::Painter,
        canvas: Rect,
        scale: f32,
        frames: &[PreviewFrame<'_>],
        output: Option<&StageOutput>,
        stage_pixels: [usize; 2],
        mask_draft: bool,
        warp: Option<crate::output_warp::OutputWarp>,
    ) {
        let view_cache = self.views.entry(output.map(|o| o.id.clone())).or_default();
        view_cache
            .textures
            .resize_with(frames.len(), FrameTexture::default);
        view_cache.blend.trim(frames.len());
        let mut notification = None;
        for frame in frames {
            match &frame.content {
                PreviewContent::Loading => {
                    painter
                        .ctx()
                        .request_repaint_after(Duration::from_millis(20));
                    notification.get_or_insert_with(|| {
                        (
                            venom::localization::message(
                                "Decoding {name}",
                                &[("name", &frame.name)],
                            ),
                            theme::MUTED,
                        )
                    });
                }
                PreviewContent::Unavailable(error) => {
                    notification = Some((format!("{} · {error}", frame.name), theme::ERROR));
                }
                _ => {}
            }
        }
        let mut active = frames.iter().enumerate();
        let color = output.map_or_else(ColorCorrection::neutral, |output| output.color);
        while let Some((index, frame)) = active.next() {
            let geometry = LayerGeometry::new(canvas, scale, frame.output, frame.placement);
            if frame.blend_outgoing
                && let Some((_, incoming)) = active.next()
            {
                view_cache.blend.draw(
                    painter,
                    [
                        geometry,
                        LayerGeometry::new(canvas, scale, incoming.output, incoming.placement),
                    ],
                    index,
                    [blend_image(&frame.content), blend_image(&incoming.content)],
                    [frame.gain, incoming.gain],
                    ([frame.surface, incoming.surface], canvas, stage_pixels),
                    warp.as_ref(),
                    color,
                );
                continue;
            }
            if frame.surface.is_some() || warp.as_ref().is_some_and(|w| w.projection.is_some()) {
                view_cache.blend.draw(
                    painter,
                    [geometry; 2],
                    index,
                    [blend_image(&frame.content), BlendImage::Transparent],
                    [frame.gain, 0.0],
                    ([frame.surface, None], canvas, stage_pixels),
                    warp.as_ref(),
                    color,
                );
                continue;
            }
            let painter = painter.with_clip_rect(geometry.bounds());
            let gain = frame.gain * geometry.opacity;
            match &frame.content {
                PreviewContent::Pattern => view_cache.content_pattern.draw(
                    &painter,
                    geometry.area,
                    OutputTestPattern::ColorBars,
                    warp.as_ref(),
                    output_pixels(output, stage_pixels),
                    gain,
                    color,
                ),
                PreviewContent::Media(media) => view_cache.textures[index].draw_fitted_warped(
                    &painter,
                    geometry.area,
                    media,
                    gain,
                    geometry.fit,
                    color,
                    warp.as_ref(),
                ),
                _ => {}
            }
        }
        if let Some(output) = output {
            let pixels = output_pixels(Some(output), stage_pixels);
            let view = output_rect(canvas, scale, output);
            if let Some(pattern) = output.test_pattern {
                view_cache.calibration_pattern.draw(
                    painter,
                    view,
                    pattern,
                    warp.as_ref(),
                    pixels,
                    1.0,
                    color,
                );
            }
            if mask_draft {
                view_cache.masks.draw_at(
                    painter,
                    view,
                    &output.masks,
                    pixels,
                    crate::shape_mask::resolution(pixels, 512),
                );
            } else {
                view_cache.masks.draw(painter, view, &output.masks, pixels);
            }
            draw_output_finish(painter, view, output);
        }
        if output.is_none_or(|o| o.test_pattern.is_none()) {
            let view = painter.clip_rect();
            if frames.is_empty() {
                painter.text(
                    view.center(),
                    Align2::CENTER_CENTER,
                    tr("No cue at this frame"),
                    theme::semibold(14.0),
                    theme::MUTED,
                );
            } else if let Some((message, color)) = notification {
                let text = painter.layout(
                    message,
                    FontId::proportional(12.0),
                    color,
                    (view.width() - 28.0).max(1.0),
                );
                let rect = Align2::LEFT_BOTTOM
                    .anchor_size(view.left_bottom() + vec2(9.0, -9.0), text.size());
                painter.rect_filled(rect.expand(5.0), 3, theme::PANEL);
                painter.galley(rect.min, text, color);
            }
        }
    }
}

fn output_pixels(output: Option<&StageOutput>, stage: [usize; 2]) -> [usize; 2] {
    output.map_or(stage, |output| {
        [output.width.get() as usize, output.height.get() as usize]
    })
}

fn blend_image(content: &PreviewContent) -> BlendImage {
    match content {
        PreviewContent::Pattern => BlendImage::Pattern,
        PreviewContent::Media(frame) => BlendImage::Media(frame.clone()),
        _ => BlendImage::Transparent,
    }
}
