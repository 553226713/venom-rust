use eframe::egui::{Pos2, Rect};
use venom::model::{CalibrationPoint, StageOutput};

use super::calibration_handle::CalibrationHandle;

pub struct CalibrationDrag {
    original: StageOutput,
    handle: CalibrationHandle,
    view: Rect,
    tangent: Option<(usize, f32)>,
    offset: eframe::egui::Vec2,
}

#[cfg(test)]
mod tests;

impl CalibrationDrag {
    pub fn new(original: StageOutput, handle: CalibrationHandle, view: Rect, origin: Pos2) -> Self {
        Self {
            tangent: None,
            offset: handle.position_for(view, &original) - origin,
            original,
            handle,
            view,
        }
    }

    pub fn tangent(mut self, axis: usize, sign: f32, end: Pos2, origin: Pos2) -> Self {
        self.tangent = Some((axis, sign));
        self.offset = end - origin;
        self
    }

    pub fn snap(
        &self,
        pointer: Pos2,
        canvas: Rect,
        scale: f32,
        stage: &venom::model::Stage,
    ) -> (Pos2, Vec<[Pos2; 2]>) {
        if self.tangent.is_some() {
            return (pointer, Vec::new());
        }
        let raw = pointer + self.offset;
        let mut next = raw;
        let mut guides = Vec::new();
        let targets = std::iter::once(canvas).chain(
            stage
                .outputs
                .iter()
                .filter(|screen| screen.id != self.original.id)
                .map(|screen| super::scene_geometry::output_rect(canvas, scale, screen)),
        );
        for axis in 0..2 {
            if let Some(value) = targets
                .clone()
                .flat_map(|r| [r.min[axis], r.center()[axis], r.max[axis]])
                .filter(|v| (raw[axis] - v).abs() <= 6.0)
                .min_by(|a, b| (raw[axis] - a).abs().total_cmp(&(raw[axis] - b).abs()))
            {
                next[axis] = value;
                let mut line = [canvas.min, canvas.max];
                for point in &mut line {
                    point[axis] = value;
                }
                guides.push(line);
            }
        }
        (next - self.offset, guides)
    }

    pub fn update(&self, pointer: Pos2) -> StageOutput {
        let pointer = pointer + self.offset;
        let point = CalibrationPoint::new(
            ((pointer.x - self.view.left()) / self.view.width()).clamp(-0.5, 1.5),
            ((pointer.y - self.view.top()) / self.view.height()).clamp(-0.5, 1.5),
        );
        let mut output = self.original.clone();
        if let Some(calibration) = output.calibration.as_mut() {
            match self.handle {
                CalibrationHandle::Corner(index) => {
                    if let Some(corner) = calibration.corners.get_mut(index) {
                        *corner = point;
                    }
                }
                CalibrationHandle::Mesh { row, col } => {
                    if let Some(mesh) = calibration.mesh_mut() {
                        if let Some((axis, sign)) = self.tangent {
                            if let (Some(anchor), Some(mut pair)) =
                                (mesh.point(row, col), mesh.handles(row, col))
                            {
                                pair[axis] = CalibrationPoint::new(
                                    (point.x - anchor.x) * sign,
                                    (point.y - anchor.y) * sign,
                                );
                                mesh.set_handles(row, col, Some(pair));
                            }
                        } else {
                            mesh.set_point(row, col, point);
                        }
                    }
                    calibration.sync_corners_from_mesh();
                }
            }
        }
        output
    }

    pub fn handle(&self) -> CalibrationHandle {
        self.handle
    }
}
