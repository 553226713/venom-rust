use eframe::egui::{self, Key, Ui};
use venom::{
    localization::{message, tr},
    model::{
        MAX_GRID_SIZE, MIN_GRID_SIZE, MeshInterpolation, PRESET_GRID_SIZE, ScreenCalibration,
        ScreenWarpMode,
    },
};

use crate::{
    calibration_handle::CalibrationHandle,
    inspector::{InspectorAction, field},
    theme,
};

#[derive(Default)]
pub struct MeshGridEditor {
    custom: Option<CustomGrid>,
}

#[derive(Default)]
struct CustomGrid {
    output: String,
    rows: String,
    cols: String,
    focus: bool,
    error: Option<String>,
}

impl MeshGridEditor {
    pub fn reset(&mut self) {
        self.custom = None;
    }

    pub fn draw(
        &mut self,
        ui: &mut Ui,
        calibration: &mut ScreenCalibration,
        can_edit: bool,
        output_id: &str,
        selected: Option<CalibrationHandle>,
        actions: &mut Vec<InspectorAction>,
    ) -> bool {
        if calibration.mode != ScreenWarpMode::Mesh {
            return false;
        }
        let (mut rows, mut cols, mut interpolation) = calibration
            .mesh
            .as_ref()
            .map_or((3, 3, MeshInterpolation::Bilinear), |mesh| {
                (mesh.rows, mesh.cols, mesh.interpolation)
            });
        let before = (rows, cols);
        let mut custom_requested = false;
        ui.add_enabled_ui(can_edit, |ui| {
            ui.horizontal(|ui| {
                ui.label(theme::muted(tr("Rows")));
                egui::ComboBox::from_id_salt("output-mesh-rows")
                    .selected_text(rows.to_string())
                    .show_ui(ui, |ui| {
                        for option in 2..=PRESET_GRID_SIZE {
                            ui.selectable_value(&mut rows, option, option.to_string());
                        }
                        ui.separator();
                        if ui.selectable_label(false, tr("Custom…")).clicked() {
                            custom_requested = true;
                        }
                    });
                ui.label(theme::muted(tr("Columns")));
                egui::ComboBox::from_id_salt("output-mesh-columns")
                    .selected_text(cols.to_string())
                    .show_ui(ui, |ui| {
                        for option in 2..=PRESET_GRID_SIZE {
                            ui.selectable_value(&mut cols, option, option.to_string());
                        }
                        ui.separator();
                        if ui.selectable_label(false, tr("Custom…")).clicked() {
                            custom_requested = true;
                        }
                    });
            });
        });
        ui.add_enabled_ui(can_edit, |ui| {
            if ui.button(tr("Custom grid…")).clicked() {
                custom_requested = true;
            }
        });

        let mut changed = false;
        if (rows, cols) != before {
            calibration.resize_mesh(rows, cols);
            changed = true;
        }
        if custom_requested {
            self.custom = Some(CustomGrid {
                output: output_id.to_owned(),
                rows: rows.to_string(),
                cols: cols.to_string(),
                focus: true,
                error: None,
            });
        }
        let mut pending = None;
        let mut close_custom = false;
        if let Some(custom) = self
            .custom
            .as_mut()
            .filter(|custom| custom.output == output_id)
        {
            ui.add_enabled_ui(can_edit, |ui| {
                ui.horizontal(|ui| {
                    ui.label(theme::muted(tr("Custom grid")));
                    let rows_response = ui.add(
                        egui::TextEdit::singleline(&mut custom.rows)
                            .desired_width(44.0)
                            .hint_text("2–64"),
                    );
                    if custom.focus {
                        rows_response.request_focus();
                        custom.focus = false;
                    }
                    ui.label("×");
                    let cols_response = ui.add(
                        egui::TextEdit::singleline(&mut custom.cols)
                            .desired_width(44.0)
                            .hint_text("2–64"),
                    );
                    let enter = ui.input(|i| i.key_pressed(Key::Enter))
                        && (rows_response.has_focus() || cols_response.has_focus());
                    let submit =
                        (enter || rows_response.lost_focus() || cols_response.lost_focus())
                            && !ui.input(|i| i.key_pressed(Key::Escape));
                    if submit {
                        match (
                            custom.rows.trim().parse::<u8>(),
                            custom.cols.trim().parse::<u8>(),
                        ) {
                            (Ok(new_rows), Ok(new_cols))
                                if (MIN_GRID_SIZE..=MAX_GRID_SIZE).contains(&new_rows)
                                    && (MIN_GRID_SIZE..=MAX_GRID_SIZE).contains(&new_cols) =>
                            {
                                custom.error = None;
                                pending = Some((new_rows, new_cols));
                            }
                            _ => {
                                custom.error = Some(message(
                                    "Enter rows and columns from {min} to {max}",
                                    &[("min", &MIN_GRID_SIZE), ("max", &MAX_GRID_SIZE)],
                                ));
                                custom.focus = true;
                            }
                        }
                    }
                    if ui.input(|i| i.key_pressed(Key::Escape)) {
                        close_custom = true;
                    }
                });
                if let Some(error) = &custom.error {
                    ui.colored_label(theme::ERROR, error);
                }
            });
        }
        if close_custom {
            self.custom = None;
        }
        if let Some((new_rows, new_cols)) = pending
            && (new_rows, new_cols) != (rows, cols)
        {
            calibration.resize_mesh(new_rows, new_cols);
            changed = true;
        }

        let previous = interpolation;
        ui.add_enabled_ui(can_edit, |ui| {
            field::segmented(
                ui,
                &mut interpolation,
                &[
                    (MeshInterpolation::Bilinear, tr("Linear")),
                    (MeshInterpolation::Cubic, tr("Smooth")),
                    (MeshInterpolation::Bezier, tr("Bézier")),
                ],
            );
        });
        if interpolation != previous
            && let Some(mesh) = calibration.mesh.as_mut()
        {
            mesh.interpolation = interpolation;
            changed = true;
        }
        ui.label(theme::muted(tr(
            "Linear keeps each cell flat. Smooth uses a cubic lattice for continuous curves between control points.",
        )));
        ui.horizontal(|ui| {
            ui.label(theme::muted(tr("Point")));
            if ui
                .small_button("◀")
                .on_hover_text(tr("Previous point"))
                .clicked()
                && let Some(handle) = CalibrationHandle::cycle(selected, calibration, true)
            {
                actions.push(InspectorAction::SelectPoint {
                    output: output_id.to_owned(),
                    handle,
                });
            }
            match selected {
                Some(CalibrationHandle::Mesh { row, col }) => {
                    ui.label(message(
                        "Point · row {row}, column {col}",
                        &[("row", &(row + 1)), ("col", &(col + 1))],
                    ));
                }
                _ => {
                    ui.label(theme::muted(tr("None")));
                }
            }
            if ui
                .small_button("▶")
                .on_hover_text(tr("Next point"))
                .clicked()
                && let Some(handle) = CalibrationHandle::cycle(selected, calibration, false)
            {
                actions.push(InspectorAction::SelectPoint {
                    output: output_id.to_owned(),
                    handle,
                });
            }
        });
        if let Some(CalibrationHandle::Mesh { row, col }) = selected
            && let Some(mesh) = calibration.mesh.as_mut()
            && let Some(mut point) = mesh.point(row, col)
        {
            ui.add_enabled_ui(can_edit, |ui| {
                let old = point;
                field::pair_f32(ui, "X", &mut point.x, "Y", &mut point.y);
                if point != old {
                    changed |= mesh.set_point(row, col, point);
                }
                if interpolation == MeshInterpolation::Bezier
                    && let Some(mut pair) = mesh.handles(row, col)
                {
                    let before = pair;
                    for (label, h) in [tr("Horizontal tangent"), tr("Vertical tangent")]
                        .into_iter()
                        .zip(&mut pair)
                    {
                        ui.label(label);
                        field::pair_f32(ui, "ΔX", &mut h.x, "ΔY", &mut h.y);
                    }
                    if pair != before {
                        mesh.set_handles(row, col, Some(pair));
                        changed = true;
                    }
                    if ui.button(tr("Auto tangents")).clicked() {
                        mesh.set_handles(row, col, None);
                        changed = true;
                    }
                }
                ui.label(tr("Source grid"));
                ui.horizontal_wrapped(|ui| {
                    for (axis, index) in [col, row].into_iter().enumerate() {
                        let mut value = mesh.source_line(axis, index);
                        let inner =
                            index > 0 && index + 1 < usize::from([mesh.cols, mesh.rows][axis]);
                        let range = if inner {
                            mesh.source_line(axis, index - 1) + 0.0011
                                ..=mesh.source_line(axis, index + 1) - 0.0011
                        } else {
                            0.0..=1.0
                        };
                        if ui
                            .add_enabled(
                                inner,
                                egui::DragValue::new(&mut value)
                                    .prefix(["U ", "V "][axis])
                                    .speed(0.001)
                                    .fixed_decimals(4)
                                    .range(range),
                            )
                            .changed()
                        {
                            changed |= mesh.set_source_line(axis, index, value);
                        }
                    }
                    if ui.button(tr("Even spacing")).clicked() {
                        mesh.source_axes = Default::default();
                        changed = true;
                    }
                });
            });
        } else {
            ui.label(theme::muted(tr(
                "Select a point in Layout. Tab cycles points. Alt bypasses snapping.",
            )));
        }
        changed
    }
}
