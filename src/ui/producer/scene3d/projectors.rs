use super::SceneView;
use super::polygon;
use super::projector_gizmo;
use crate::theme;
use eframe::egui::{self, Rect, Stroke, Ui, vec2};
use venom::model::{SceneObject, StageOutput};
impl SceneView {
    pub(super) fn draw_projectors(
        &mut self,
        ui: &Ui,
        rect: Rect,
        objects: &[SceneObject],
        outputs: &[StageOutput],
        selected: Option<&str>,
    ) {
        let painter = ui.painter_at(rect);
        let camera = self.camera;
        let project = |point| camera.project(rect, point);
        for (index, o) in outputs.iter().enumerate() {
            if !o.visible {
                continue;
            }
            let Some(p) = o.projector.as_ref().filter(|p| p.enabled) else {
                continue;
            };
            let color = crate::stage_view::output_color(index);
            let active = selected == Some(o.id.as_str());
            if active && self.survey.is_some() {
                if let Some(pos) = self
                    .survey
                    .as_ref()
                    .and_then(|survey| survey.point())
                    .and_then(project)
                {
                    painter.circle_stroke(pos, 7., Stroke::new(2., egui::Color32::YELLOW));
                }
                for (i, (point, _)) in p.points.iter().enumerate() {
                    if let Some(pos) = project(*point) {
                        painter.circle_filled(pos, 4., color);
                        painter.text(
                            pos + vec2(6., -5.),
                            egui::Align2::LEFT_BOTTOM,
                            (i + 1).to_string(),
                            egui::FontId::monospace(13.),
                            color,
                        );
                    }
                }
            }
            if self.hide_projectors || self.survey.is_some() {
                continue;
            }
            let Some(origin) = project(p.position) else {
                continue;
            };
            let aspect = o.width.get() as f32 / o.height.get() as f32;
            let distance = projector_gizmo::aim_distance(p, objects);
            let corners = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)].map(|(x, y)| {
                let ray = projector_gizmo::image_ray(p, aspect, x, y);
                project(p.position + ray * distance)
            });
            let stroke = Stroke::new(if active { 2. } else { 1. }, color.gamma_multiply(0.7));
            for i in 0..4 {
                if let Some(a) = corners[i] {
                    painter.line_segment([origin, a], stroke);
                    if let Some(b) = corners[(i + 1) % 4] {
                        painter.line_segment([a, b], stroke);
                    }
                }
            }
            painter.circle_filled(origin, 6., color);
            if active {
                painter.circle_stroke(origin, 10., Stroke::new(2., egui::Color32::YELLOW));
                let direction = projector_gizmo::forward(p);
                let aim = p.position + direction * distance;
                if let Some(aim_screen) = project(aim).filter(|point| rect.contains(*point)) {
                    painter.line_segment(
                        [origin, aim_screen],
                        Stroke::new(1., theme::WARNING.gamma_multiply(0.65)),
                    );
                    painter.circle_stroke(aim_screen, 7., Stroke::new(1.5, theme::WARNING));
                    painter.circle_filled(aim_screen, 2., theme::WARNING);
                    let depth = if camera.ortho {
                        camera.distance
                    } else {
                        camera.distance
                            - (camera.orientation().conjugate() * (aim - camera.target)).z
                    };
                    self.aim_handle = Some(projector_gizmo::AimHandle {
                        id: o.id.clone(),
                        screen: aim_screen,
                        target: aim,
                        metres: depth.max(0.001) * 0.9 / rect.height(),
                    });
                    let edge = p.position
                        + direction * distance
                        + projector_gizmo::right(p) * (distance * 0.5 / p.throw_ratio);
                    if let Some(edge_screen) = project(edge).filter(|point| rect.contains(*point)) {
                        painter.rect_stroke(
                            Rect::from_center_size(edge_screen, vec2(10., 10.)),
                            2.,
                            Stroke::new(1.5, theme::WARNING),
                            egui::StrokeKind::Inside,
                        );
                        self.zoom_handle = Some(projector_gizmo::ZoomHandle {
                            id: o.id.clone(),
                            screen: edge_screen,
                            aim_screen,
                            ratio: p.throw_ratio,
                            radius: edge_screen.distance(aim_screen),
                        });
                    }
                }
            }
            if let Some((quad, object, patch)) = projector_gizmo::footprint_on(p, objects, aspect) {
                let points: Vec<_> = quad.iter().filter_map(|point| project(*point)).collect();
                let clip_points: Vec<_> = objects[object].patches()[patch]
                    .iter()
                    .filter_map(|point| project(*point))
                    .collect();
                let clipped = polygon::clip(&points, &clip_points);
                if clipped.len() >= 3 {
                    painter.add(egui::Shape::convex_polygon(
                        clipped,
                        if active {
                            color.gamma_multiply(0.16)
                        } else {
                            egui::Color32::TRANSPARENT
                        },
                        Stroke::new(
                            if active { 1.5 } else { 1.0 },
                            color.gamma_multiply(if active { 1.0 } else { 0.45 }),
                        ),
                    ));
                }
            }
            if !rect.contains(origin) {
                continue;
            }
            let galley = painter.layout_no_wrap(
                o.display_name().to_owned(),
                egui::FontId::proportional(14.),
                color,
            );
            let size = galley.size();
            let left = (origin.x - size.x * 0.5)
                .clamp(rect.left(), (rect.right() - size.x).max(rect.left()));
            let y = if origin.y - 8. - size.y < rect.top() {
                origin.y + 8.
            } else {
                origin.y - 8. - size.y
            };
            let label = Rect::from_min_size(egui::pos2(left, y), size);
            painter.galley(label.min, galley, color);
            self.projector_labels.push((index, label));
        }
    }
}
