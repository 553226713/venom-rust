use super::camera::Camera;
use super::projector_gizmo;
use super::{SceneObject, theme};
use eframe::egui::{self, FontId, Rect, Stroke, vec2};
use glam::Vec3;
use venom::{localization::message, model::StageOutput};

/// A coverage rectangle being dragged on a scene object. The rectangle is
/// stored in the patch's normalized UV space so the projector can be placed
/// from it.
pub(super) struct CoverageDrag {
    pub output: String,
    pub object: usize,
    pub patch: usize,
    pub start: [f32; 2],
    pub current: [f32; 2],
}

impl CoverageDrag {
    pub fn rect(&self) -> [f32; 4] {
        [
            self.start[0].min(self.current[0]),
            self.start[1].min(self.current[1]),
            self.start[0].max(self.current[0]),
            self.start[1].max(self.current[1]),
        ]
    }

    /// A press without a meaningful drag keeps the old full-surface behavior.
    pub fn is_click(&self) -> bool {
        let [u0, v0, u1, v1] = self.rect();
        u1 - u0 < 0.02 && v1 - v0 < 0.02
    }

    /// Fits the projector's aspect inside the dragged rectangle and centres
    /// it, so the image never spills outside the drawn coverage.
    pub fn snapped_rect(&self, patch: &[Vec3; 4], aspect: f32) -> [f32; 4] {
        let [u0, v0, u1, v1] = self.rect();
        let patch_width = (patch[1] - patch[0]).length();
        let patch_height = (patch[3] - patch[0]).length();
        if patch_width < 1e-6 || patch_height < 1e-6 || aspect < 1e-6 {
            return [u0, v0, u1, v1];
        }
        let world_width = (u1 - u0) * patch_width;
        let world_height = (v1 - v0) * patch_height;
        if world_width < 1e-6 || world_height < 1e-6 {
            return [u0, v0, u1, v1];
        }
        let (image_width, image_height) = if world_width / world_height > aspect {
            (world_height * aspect, world_height)
        } else {
            (world_width, world_width / aspect)
        };
        let width = image_width / patch_width;
        let height = image_height / patch_height;
        let center_u = (u0 + u1) * 0.5;
        let center_v = (v0 + v1) * 0.5;
        [
            center_u - width * 0.5,
            center_v - height * 0.5,
            center_u + width * 0.5,
            center_v + height * 0.5,
        ]
    }
}

/// Nearest visible surface patch hit by a world-space ray.
pub(super) fn raycast(
    objects: &[SceneObject],
    origin: Vec3,
    direction: Vec3,
) -> Option<(usize, usize, Vec3)> {
    let mut best: Option<(f32, usize, usize, Vec3)> = None;
    for (object_index, object) in objects.iter().enumerate() {
        if !object.visible {
            continue;
        }
        for (patch_index, patch) in object.patches().iter().enumerate() {
            for triangle in [(0, 1, 2), (0, 2, 3)] {
                let (a, b, c) = (patch[triangle.0], patch[triangle.1], patch[triangle.2]);
                let Some(distance) = projector_gizmo::ray_triangle(origin, direction, a, b, c)
                else {
                    continue;
                };
                if best.is_none_or(|(nearest, ..)| distance < nearest) {
                    best = Some((
                        distance,
                        object_index,
                        patch_index,
                        origin + direction * distance,
                    ));
                }
            }
        }
    }
    best.map(|(_, object, patch, point)| (object, patch, point))
}

/// Normalized UV of a point on a planar quad patch.
pub(super) fn uv_on_patch(patch: &[Vec3; 4], point: Vec3) -> Option<[f32; 2]> {
    let right = patch[1] - patch[0];
    let up = patch[3] - patch[0];
    let right_len = right.length_squared();
    let up_len = up.length_squared();
    if right_len < 1e-12 || up_len < 1e-12 {
        return None;
    }
    let offset = point - patch[0];
    Some([
        (offset.dot(right) / right_len).clamp(0., 1.),
        (offset.dot(up) / up_len).clamp(0., 1.),
    ])
}

/// Intersection of a ray with the plane of a patch.
pub(super) fn plane_hit(patch: &[Vec3; 4], origin: Vec3, direction: Vec3) -> Option<Vec3> {
    let normal = (patch[1] - patch[0]).cross(patch[3] - patch[0]);
    let denominator = direction.dot(normal);
    if denominator.abs() < 1e-6 {
        return None;
    }
    let distance = (patch[0] - origin).dot(normal) / denominator;
    (distance > 0.).then_some(origin + direction * distance)
}

/// Draws the coverage rectangle and a ghost of the resulting projector
/// footprint while the user drags.
pub(super) fn draw_overlay(
    ui: &egui::Ui,
    rect: Rect,
    objects: &[SceneObject],
    outputs: &[StageOutput],
    drag: &CoverageDrag,
    camera: Camera,
) {
    let Some(object) = objects.get(drag.object) else {
        return;
    };
    let patches = object.patches();
    let Some(patch) = patches.get(drag.patch) else {
        return;
    };
    let Some(output) = outputs.iter().find(|output| output.id == drag.output) else {
        return;
    };
    let aspect = output.width.get() as f32 / output.height.get() as f32;
    let region = drag.snapped_rect(patch, aspect);
    let quad = projector_gizmo::region_quad(patch, region);
    let painter = ui.painter_at(rect);
    let points: Vec<_> = quad
        .iter()
        .filter_map(|point| camera.project(rect, *point))
        .collect();
    if points.len() == 4 {
        painter.add(egui::Shape::convex_polygon(
            points,
            theme::ACCENT.gamma_multiply(0.20),
            Stroke::new(2., theme::ACCENT),
        ));
    }
    let raw = drag.rect();
    if raw != region {
        let raw: Vec<_> = projector_gizmo::region_quad(patch, raw)
            .iter()
            .filter_map(|point| camera.project(rect, *point))
            .collect();
        if raw.len() == 4 {
            painter.add(egui::Shape::closed_line(
                raw,
                Stroke::new(1., theme::MUTED.gamma_multiply(0.6)),
            ));
        }
    }
    if let Some(center) = camera.project(rect, quad.iter().sum::<Vec3>() * 0.25) {
        let [u0, v0, u1, v1] = region;
        let (start, end) = if u1 - u0 >= v1 - v0 {
            (u0, u1)
        } else {
            (v0, v1)
        };
        let start = (start * 100.).round() as i32;
        let end = (end * 100.).round() as i32;
        let text = message(
            "Coverage {start}%–{end}%",
            &[("start", &start), ("end", &end)],
        );
        let galley = painter.layout_no_wrap(text, FontId::proportional(12.), theme::TEXT);
        let label = Rect::from_center_size(center + vec2(0., -12.), galley.size() + vec2(10., 4.));
        painter.rect_filled(label, 3., theme::BACKGROUND.gamma_multiply(0.85));
        painter.galley(label.center() - galley.size() * 0.5, galley, theme::TEXT);
    }
    if let Some(placed) = projector_gizmo::place_region(output, patch, region, camera.eye())
        && let Some(projector) = placed.projector.as_ref()
        && let Some((footprint, ..)) = projector_gizmo::footprint_on(projector, objects, aspect)
    {
        let points: Vec<_> = footprint
            .iter()
            .filter_map(|point| camera.project(rect, *point))
            .collect();
        let clip_points: Vec<_> = patch
            .iter()
            .filter_map(|point| camera.project(rect, *point))
            .collect();
        let clipped = super::polygon::clip(&points, &clip_points);
        if clipped.len() >= 3 {
            painter.add(egui::Shape::convex_polygon(
                clipped,
                theme::WARNING.gamma_multiply(0.10),
                Stroke::new(1.5, theme::WARNING),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::vec3;

    #[test]
    fn plane_uv_and_regions_follow_patch_corners() {
        let patch = [
            vec3(-2., 0., 0.),
            vec3(2., 0., 0.),
            vec3(2., 2., 0.),
            vec3(-2., 2., 0.),
        ];
        let uv = uv_on_patch(&patch, vec3(0., 1., 0.)).unwrap();
        assert!((uv[0] - 0.5).abs() < 1e-6 && (uv[1] - 0.5).abs() < 1e-6);
        let quad = projector_gizmo::region_quad(&patch, [0., 0., 0.5, 1.]);
        assert!((quad[1].x + 0.).abs() < 1e-6);
        assert!((quad[3].x + 2.).abs() < 1e-6);
    }

    #[test]
    fn snapped_coverage_stays_inside_the_dragged_rectangle() {
        let patch = [
            vec3(-4., 0., 0.),
            vec3(4., 0., 0.),
            vec3(4., 2.25, 0.),
            vec3(-4., 2.25, 0.),
        ];
        let drag = CoverageDrag {
            output: "output".into(),
            object: 0,
            patch: 0,
            start: [0., 0.],
            current: [0.55, 1.],
        };
        let region = drag.snapped_rect(&patch, 16. / 9.);
        assert!((region[0] - 0.025).abs() < 1e-5, "{region:?}");
        assert!((region[2] - 0.525).abs() < 1e-5, "{region:?}");
        assert!((region[1]).abs() < 1e-5 && (region[3] - 1.).abs() < 1e-5);
    }
}
