use eframe::egui::{Pos2, Rect};
use venom::model::{CalibrationPoint, StageOutput};

use super::calibration_handle::CalibrationHandle;

pub struct CalibrationDrag {
    original: StageOutput,
    handle: CalibrationHandle,
    view: Rect,
    offset: eframe::egui::Vec2,
}

#[cfg(test)]
mod tests;

impl CalibrationDrag {
    pub fn new(original: StageOutput, handle: CalibrationHandle, view: Rect, origin: Pos2) -> Self {
        Self {
            offset: origin - handle.position_for(view, &original),
            original,
            handle,
            view,
        }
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
                        mesh.set_point(row, col, point);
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
