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
    output_warp::OutputWarp,
    scene_blend::{BlendImage, SceneBlend, draw_output_finish},
    scene_geometry::output_rect,
    test_pattern::TestPatternTexture,
    theme,
};

/// Shared media renderer for Preview, Layout, projection-surface editing and
/// mask previews. Keeping the texture caches here makes every editor view use
/// the same warp, test-pattern and output-processing evaluation.
#[derive(Default)]
pub struct StagePreviewRenderer {
    preview: Preview,
    blend: SceneBlend,
    textures: Vec<FrameTexture>,
    content_pattern: TestPatternTexture,
    calibration_pattern: TestPatternTexture,
    masks: crate::shape_mask::OutputMask,
}

impl StagePreviewRenderer {
    pub fn reset_media(&mut self) {
        *self = Self::default();
    }

    pub fn frames<'a>(
        &mut self,
        document: &'a Document,
        frame: u64,
        drafts: &[CueDraft<'a>],
        solo: Option<&str>,
    ) -> Vec<PreviewFrame<'a>> {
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
        clear: bool,
        status: bool,
        draw_masks: bool,
    ) {
        if clear {
            painter.rect_filled(canvas, 0, Color32::BLACK);
        }
        let warp = output.and_then(|output| {
            let view = output_rect(canvas, scale, output);
            OutputWarp::new(output, view)
        });
        self.textures
            .resize_with(frames.len(), FrameTexture::default);
        self.blend.trim(frames.len());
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
                self.blend.draw(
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
            if let Some(shape) = frame.surface {
                self.blend.draw(
                    painter,
                    [geometry; 2],
                    index,
                    [blend_image(&frame.content), BlendImage::Transparent],
                    [frame.gain, 0.0],
                    ([Some(shape), None], canvas, stage_pixels),
                    warp.as_ref(),
                    color,
                );
                continue;
            }
            let painter = painter.with_clip_rect(geometry.bounds());
            let gain = frame.gain * geometry.opacity;
            match &frame.content {
                PreviewContent::Pattern => self.content_pattern.draw(
                    &painter,
                    geometry.area,
                    OutputTestPattern::ColorBars,
                    warp.as_ref(),
                    output_pixels(output, stage_pixels),
                    gain,
                    color,
                ),
                PreviewContent::Media(media) => self.textures[index].draw_fitted_warped(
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
                self.calibration_pattern.draw(
                    painter,
                    view,
                    pattern,
                    warp.as_ref(),
                    pixels,
                    1.0,
                    color,
                );
            }
            if draw_masks {
                self.masks.draw(painter, view, &output.masks, pixels);
            }
            draw_output_finish(painter, view, output);
        }
        if status {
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
