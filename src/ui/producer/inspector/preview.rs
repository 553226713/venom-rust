use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Ui, vec2};

use venom::localization::tr;
use venom::model::{MediaCue, ProjectLayer, ProjectionShape, Stage, StageOutput};

use crate::theme;

pub fn card(ui: &mut Ui, height: f32, draw: impl FnOnce(&mut Ui, &egui::Painter, Rect)) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6, theme::CARD);
    painter.rect_stroke(
        rect,
        6,
        Stroke::new(1.0, theme::BORDER),
        egui::StrokeKind::Inside,
    );
    draw(ui, &painter, rect.shrink(8.0));
}

pub fn cue(ui: &mut Ui, cue: &MediaCue, name: &str, video: bool, duration: u64) {
    card(ui, 82.0, |_, painter, rect| {
        let badge = if video { tr("VIDEO") } else { tr("IMAGE") };
        painter.text(
            rect.left_top(),
            Align2::LEFT_TOP,
            badge,
            theme::semibold(9.5),
            theme::ACCENT,
        );
        painter.text(
            rect.left_top() + vec2(42.0, 0.0),
            Align2::LEFT_TOP,
            name,
            FontId::proportional(12.0),
            theme::TEXT,
        );
        let bar = Rect::from_min_size(
            Pos2::new(rect.left(), rect.bottom() - 15.0),
            vec2(rect.width(), 6.0),
        );
        painter.rect_filled(bar, 3, theme::BAR);
        let total = duration.max(1) as f32;
        let left = bar.left() + bar.width() * cue.start_frame as f32 / total;
        let right = bar.left() + bar.width() * cue.end_frame() as f32 / total;
        painter.rect_filled(
            Rect::from_min_max(
                Pos2::new(left, bar.top()),
                Pos2::new(right.max(left + 12.0).min(bar.right()), bar.bottom()),
            ),
            3,
            theme::ACCENT,
        );
        painter.text(
            rect.left_bottom() + vec2(0.0, 4.0),
            Align2::LEFT_BOTTOM,
            venom::localization::message(
                "{start} – {end} fr",
                &[("start", &cue.start_frame), ("end", &cue.end_frame())],
            ),
            FontId::monospace(10.5),
            theme::MUTED,
        );
    });
}

pub fn output(ui: &mut Ui, stage: &Stage, output: &StageOutput, color: Color32) {
    card(ui, 104.0, |_, painter, rect| {
        let crop = if output.projector.as_ref().is_some_and(|p| p.enabled) {
            fit_rect(rect, output.width.get() as f32, output.height.get() as f32)
        } else {
            let stage_rect = fit_rect(rect, stage.width.get() as f32, stage.height.get() as f32);
            painter.rect_filled(stage_rect, 2, Color32::from_rgb(25, 31, 40));
            painter.rect_stroke(
                stage_rect,
                2,
                Stroke::new(1.0, theme::BORDER),
                egui::StrokeKind::Inside,
            );
            let crop = Rect::from_min_max(
                Pos2::new(
                    stage_rect.left()
                        + stage_rect.width() * output.x as f32 / stage.width.get() as f32,
                    stage_rect.top()
                        + stage_rect.height() * output.y as f32 / stage.height.get() as f32,
                ),
                Pos2::new(
                    stage_rect.left()
                        + stage_rect.width() * (output.x + output.width.get()) as f32
                            / stage.width.get() as f32,
                    stage_rect.top()
                        + stage_rect.height() * (output.y + output.height.get()) as f32
                            / stage.height.get() as f32,
                ),
            );
            crop
        };
        painter.rect_filled(crop, 1, color.linear_multiply(0.28));
        painter.rect_stroke(crop, 1, Stroke::new(2.0, color), egui::StrokeKind::Inside);
        if let Some(calibration) = output.calibration.as_ref() {
            let points: Vec<_> = calibration
                .corners
                .iter()
                .map(|point| {
                    Pos2::new(
                        crop.left() + crop.width() * point.x,
                        crop.top() + crop.height() * point.y,
                    )
                })
                .collect();
            painter.add(egui::Shape::closed_line(points, Stroke::new(1.5, color)));
        }
        painter.text(
            rect.left_bottom() + vec2(0.0, 4.0),
            Align2::LEFT_BOTTOM,
            format!("{} × {} px", output.width, output.height),
            FontId::monospace(10.5),
            theme::MUTED,
        );
    });
}

pub fn mask(ui: &mut Ui, shape: &ProjectionShape, output: &StageOutput, color: Color32) {
    card(ui, 104.0, |_, painter, rect| {
        let raster = fit_rect(rect, output.width.get() as f32, output.height.get() as f32);
        painter.rect_filled(raster, 2, Color32::from_rgb(25, 31, 40));
        painter.rect_stroke(
            raster,
            2,
            Stroke::new(1.0, theme::BORDER),
            egui::StrokeKind::Inside,
        );
        let units = ProjectionShape::OUTPUT_UNITS;
        for path in shape.outline.flattened(2.0) {
            let points: Vec<_> = path
                .iter()
                .map(|point| {
                    Pos2::new(
                        raster.left() + raster.width() * (point[0] / units) as f32,
                        raster.top() + raster.height() * (point[1] / units) as f32,
                    )
                })
                .collect();
            if points.len() >= 2 {
                painter.add(egui::Shape::closed_line(points, Stroke::new(1.5, color)));
            }
        }
        painter.text(
            rect.left_bottom() + vec2(0.0, 4.0),
            Align2::LEFT_BOTTOM,
            venom::localization::message(
                "{count} node(s)",
                &[(
                    "count",
                    &shape.outline.contours.iter().map(Vec::len).sum::<usize>(),
                )],
            ),
            FontId::monospace(10.5),
            theme::MUTED,
        );
    });
}

pub fn surface(ui: &mut Ui, shape: &ProjectionShape, stage: &Stage) {
    card(ui, 104.0, |_, painter, rect| {
        let stage_rect = fit_rect(rect, stage.width.get() as f32, stage.height.get() as f32);
        painter.rect_filled(stage_rect, 2, Color32::from_rgb(25, 31, 40));
        painter.rect_stroke(
            stage_rect,
            2,
            Stroke::new(1.0, theme::BORDER),
            egui::StrokeKind::Inside,
        );
        for path in shape.outline.flattened(2.0) {
            let points: Vec<_> = path
                .iter()
                .map(|point| {
                    Pos2::new(
                        stage_rect.left()
                            + stage_rect.width()
                                * (point[0]
                                    / ProjectionShape::STAGE_UNITS_PER_PIXEL
                                    / stage.width.get() as f64)
                                    as f32,
                        stage_rect.top()
                            + stage_rect.height()
                                * (point[1]
                                    / ProjectionShape::STAGE_UNITS_PER_PIXEL
                                    / stage.height.get() as f64)
                                    as f32,
                    )
                })
                .collect();
            if points.len() >= 2 {
                painter.add(egui::Shape::closed_line(
                    points,
                    Stroke::new(1.5, theme::ACCENT),
                ));
            }
        }
        painter.text(
            rect.left_bottom() + vec2(0.0, 4.0),
            Align2::LEFT_BOTTOM,
            venom::localization::message(
                "{count} node(s)",
                &[(
                    "count",
                    &shape.outline.contours.iter().map(Vec::len).sum::<usize>(),
                )],
            ),
            FontId::monospace(10.5),
            theme::MUTED,
        );
    });
}

pub fn track(ui: &mut Ui, track: &ProjectLayer, project: &venom::model::Project) {
    card(ui, 62.0, |_, painter, rect| {
        let duration = project.duration_frames().max(1) as f32;
        for cue in &track.cues {
            let left = rect.left() + rect.width() * cue.start_frame as f32 / duration;
            let right = rect.left() + rect.width() * cue.end_frame() as f32 / duration;
            let bar = Rect::from_min_max(
                Pos2::new(left, rect.top() + 8.0),
                Pos2::new(right.max(left + 3.0), rect.bottom() - 18.0),
            );
            painter.rect_filled(bar, 2, theme::ACCENT.linear_multiply(0.55));
        }
        painter.text(
            rect.left_bottom() + vec2(0.0, 4.0),
            Align2::LEFT_BOTTOM,
            venom::localization::message(
                "{count} cue(s) · {duration} fr",
                &[
                    ("count", &track.cues.len()),
                    ("duration", &project.duration_frames()),
                ],
            ),
            FontId::monospace(10.5),
            theme::MUTED,
        );
    });
}

fn fit_rect(area: Rect, width: f32, height: f32) -> Rect {
    let scale = (area.width() / width).min(area.height() / height);
    Rect::from_center_size(area.center(), vec2(width * scale, height * scale))
}
