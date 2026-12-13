use super::SceneView;
use eframe::egui::{self, Rect, Stroke, Ui, vec2};
use glam::vec3;
use venom::model::StageOutput;
impl SceneView {
    pub(super) fn draw_projectors(
        &mut self,
        ui: &Ui,
        rect: Rect,
        outputs: &[StageOutput],
        selected: Option<&str>,
    ) {
        let painter = ui.painter_at(rect);
        let camera = self.camera;
        let project = |point| camera.project(rect, point);
        for (index, o) in outputs.iter().enumerate() {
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
            let inverse = p
                .matrix(o.width.get() as f32 / o.height.get() as f32)
                .inverse();
            let distance = p.position.distance(self.camera.target).max(0.5);
            let corners = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)].map(|(x, y)| {
                let near = inverse.project_point3(vec3(x, y, 0.));
                project(p.position + (near - p.position) * (distance / 0.05))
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
