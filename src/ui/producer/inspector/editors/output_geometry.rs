use eframe::egui::{self, Ui};
use venom::{
    localization::tr,
    model::{CalibrationError, MeshInterpolation, MeshWarp, ScreenCalibration, ScreenWarpMode},
};

use crate::{
    calibration_handle::CalibrationHandle,
    inspector::{InspectorAction, field, section},
    theme,
};

use super::output_mesh::MeshGridEditor;

#[derive(Default)]
pub(super) struct GeometryEditor {
    clipboard: Option<ScreenCalibration>,
    mesh: MeshGridEditor,
}

impl GeometryEditor {
    pub fn reset(&mut self) {
        self.clipboard = None;
        self.mesh.reset();
    }

    /// Draws the GEOMETRY section of the output inspector. Returns whether the
    /// calibration was edited.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        ui: &mut Ui,
        calibration: &mut Option<ScreenCalibration>,
        can_edit: bool,
        output_id: &str,
        point: Option<CalibrationHandle>,
        error: &mut Option<CalibrationError>,
        actions: &mut Vec<InspectorAction>,
    ) -> bool {
        let header = section::header(ui, "output-geometry", tr("GEOMETRY"), true, None);
        if !header.open {
            return false;
        }
        let mut changed = false;
        let mut mode = calibration.as_ref().map(|value| value.mode);
        let previous = mode;
        ui.add_enabled_ui(can_edit, |ui| {
            field::segmented(
                ui,
                &mut mode,
                &[
                    (None, tr("Off")),
                    (Some(ScreenWarpMode::Corners), tr("Corners")),
                    (Some(ScreenWarpMode::Mesh), tr("Mesh")),
                ],
            );
        });
        if mode != previous {
            *calibration = mode.map(|next_mode| match calibration.take() {
                Some(value) => value.with_mode(next_mode),
                None => match next_mode {
                    ScreenWarpMode::Corners => ScreenCalibration::identity(),
                    ScreenWarpMode::Mesh => ScreenCalibration::from_mesh(MeshWarp::identity(3, 3)),
                },
            });
            changed = true;
        }

        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    calibration.is_some(),
                    egui::Button::new(tr("Copy calibration")),
                )
                .clicked()
            {
                self.clipboard = calibration.clone().map(|mut value| {
                    if value.mode == ScreenWarpMode::Corners {
                        value.mesh = None;
                    }
                    value
                });
            }
            if ui
                .add_enabled(
                    can_edit && self.clipboard.is_some(),
                    egui::Button::new(tr("Paste calibration")),
                )
                .clicked()
            {
                *calibration = self.clipboard.clone();
                changed = true;
            }
            if let Some(value) = &self.clipboard {
                ui.label(theme::muted(match value.mode {
                    ScreenWarpMode::Corners => tr("Corners"),
                    ScreenWarpMode::Mesh => tr("Mesh"),
                }));
            }
        });

        if calibration.is_some() {
            ui.horizontal(|ui| {
                let label = calibration
                    .as_ref()
                    .map_or(tr("Off"), |value| match value.mode {
                        ScreenWarpMode::Corners => tr("Four-corner warp"),
                        ScreenWarpMode::Mesh => tr("Mesh warp"),
                    });
                ui.label(theme::muted(label));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_enabled(can_edit, egui::Button::new(tr("Reset")))
                        .clicked()
                        && let Some(value) = calibration.as_mut()
                    {
                        *value = match value.mode {
                            ScreenWarpMode::Corners => ScreenCalibration::identity(),
                            ScreenWarpMode::Mesh => {
                                let (rows, cols, interpolation) = value
                                    .mesh
                                    .as_ref()
                                    .map_or((3, 3, MeshInterpolation::Bilinear), |mesh| {
                                        (mesh.rows, mesh.cols, mesh.interpolation)
                                    });
                                ScreenCalibration::from_mesh(
                                    MeshWarp::identity(rows, cols)
                                        .with_interpolation(interpolation),
                                )
                            }
                        };
                        changed = true;
                    }
                });
            });
        }

        if let Some(value) = calibration.as_mut() {
            match value.mode {
                ScreenWarpMode::Corners => {
                    ui.label(theme::muted(tr("Normalized output coordinates (0–1)")));
                    ui.label(theme::muted(tr(
                        "Click a corner label to select that point in geometry adjustment.",
                    )));
                    ui.add_enabled_ui(can_edit, |ui| {
                        for (index, name) in ["TL", "TR", "BR", "BL"].into_iter().enumerate() {
                            let handle = CalibrationHandle::Corner(index);
                            let selected = point == Some(handle);
                            let point = &mut value.corners[index];
                            let before = (point.x, point.y);
                            ui.horizontal(|ui| {
                                let label = egui::Button::selectable(selected, theme::mono(name));
                                if ui.add_sized([30.0, 24.0], label).clicked() {
                                    actions.push(InspectorAction::SelectPoint {
                                        output: output_id.to_owned(),
                                        handle,
                                    });
                                }
                                field::pair_f32(ui, "X", &mut point.x, "Y", &mut point.y);
                            });
                            changed |= before != (point.x, point.y);
                        }
                    });
                }
                ScreenWarpMode::Mesh => {
                    changed |= self
                        .mesh
                        .draw(ui, value, can_edit, output_id, point, actions);
                }
            }
            if value.mode == ScreenWarpMode::Mesh {
                value.sync_corners_from_mesh();
            }
            if let Err(value) = value.validate_geometry() {
                ui.colored_label(theme::ERROR, tr(value.message()));
            } else if let Some(value) = *error {
                ui.colored_label(theme::ERROR, tr(value.message()));
            } else if value.is_identity() {
                ui.label(theme::muted(tr("Enabled with no distortion")));
            }
        } else {
            ui.label(theme::muted(tr(
                "Direct crop keeps the output unchanged. Choose Corners or Mesh to calibrate geometry.",
            )));
        }
        changed
    }
}
