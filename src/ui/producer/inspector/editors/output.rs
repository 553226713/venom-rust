use eframe::egui::{self, Ui};
use venom::{
    localization::{message, tr},
    model::{
        BlackLevel, BlendEdge, CalibrationError, ColorCorrection, EdgeBlend, MeshInterpolation,
        MeshWarp, OutputRotation, OutputTestPattern, Project, ScreenCalibration, ScreenWarpMode,
        StageOutput,
    },
    producer::ScreenEdit,
};

use crate::{
    dialog::{ConfirmAction, ConfirmDialog},
    inspector::{
        InspectorAction, InspectorContext, InspectorEdit, PropertyEditor, field, preview, section,
        summary::InspectorSummary,
    },
    selection::{Selection, SelectionTarget},
    stage_view, theme,
};

use super::output_mesh::MeshGridEditor;

#[derive(Default)]
pub struct OutputEditor {
    identity: Option<String>,
    confirm_delete: bool,
    mesh: MeshGridEditor,
    presets: super::output_presets::PresetEditor,
    color_match: super::output_color::ColorEditor,
    blend: super::output_blend::BlendEditor,
    clipboard: Option<ScreenCalibration>,
    geometry_error: Option<CalibrationError>,
}

impl OutputEditor {
    fn target<'a>(&self, selection: &Selection, project: &'a Project) -> Option<&'a StageOutput> {
        let Some(SelectionTarget::Output(id)) = selection.primary() else {
            return None;
        };
        project.stage.outputs.iter().find(|output| &output.id == id)
    }
}

impl PropertyEditor for OutputEditor {
    fn supports(&self, selection: &Selection) -> bool {
        matches!(selection.primary(), Some(SelectionTarget::Output(_)))
    }

    fn summary(&self, selection: &Selection, project: &Project) -> InspectorSummary {
        let Some(output) = self.target(selection, project) else {
            return InspectorSummary::missing();
        };
        let index = project
            .stage
            .outputs
            .iter()
            .position(|item| item.id == output.id)
            .unwrap_or(0);
        let color = stage_view::output_color(index);
        InspectorSummary {
            kind: tr("PROJECTOR"),
            title: output.display_name().to_owned(),
            subtitle: format!("{} × {} px", output.width, output.height),
            color,
            badges: Vec::new(),
        }
    }

    fn draw(
        &mut self,
        ui: &mut Ui,
        selection: &Selection,
        ctx: &InspectorContext<'_>,
        actions: &mut Vec<InspectorAction>,
    ) {
        let project = ctx.project();
        let Some(current) = self.target(selection, project).cloned() else {
            return;
        };
        if self.identity.as_deref() != Some(current.id.as_str()) {
            self.identity = Some(current.id.clone());
            self.confirm_delete = false;
            self.mesh.reset();
            self.color_match = Default::default();
            self.blend = Default::default();
            self.geometry_error = None;
        }
        if ui
            .data_mut(|d| {
                d.remove_temp::<bool>(egui::Id::unique(("request-delete-projector", &current.id)))
            })
            .is_some()
        {
            self.confirm_delete = true;
        }
        let mut edited = current.clone();
        let mut changed = false;
        let index = project
            .stage
            .outputs
            .iter()
            .position(|item| item.id == current.id)
            .unwrap_or(0);
        let color = stage_view::output_color(index);
        preview::output(ui, &project.stage, &edited, color);
        self.presets.draw(ui, ctx, actions);
        changed |= super::projector::draw(ui, &mut edited, ctx.can_edit);

        let header = section::header(ui, "output-identity", tr("IDENTITY"), true, None);
        if header.open {
            let mut name = edited.display_name().to_owned();
            ui.add_enabled_ui(ctx.can_edit, |ui| {
                let response = field::text(ui, tr("Name"), &mut name);
                if response.changed() {
                    let trimmed = name.trim();
                    let next =
                        (!trimmed.is_empty() && trimmed != edited.id).then(|| trimmed.to_owned());
                    if edited.name != next {
                        edited.name = next;
                        changed = true;
                    }
                }
            });
        }
        section::gap(ui);

        let projected = edited.projector.as_ref().is_some_and(|p| p.enabled);
        let header = section::header(
            ui,
            "output-crop",
            if projected {
                tr("Output resolution")
            } else {
                tr("CROP")
            },
            true,
            None,
        );
        if header.open {
            if !projected {
                ui.add_enabled_ui(ctx.can_edit, |ui| {
                    let mut x = edited.x as u64;
                    let mut y = edited.y as u64;
                    let (rx, ry) = field::pair_u64(ui, "X", &mut x, "Y", &mut y);
                    if rx.changed() || ry.changed() {
                        edited.x = x.min(u32::MAX as u64) as u32;
                        edited.y = y.min(u32::MAX as u64) as u32;
                        changed = true;
                    }
                });
            }
            ui.add_enabled_ui(ctx.can_edit, |ui| {
                let before = (edited.width, edited.height);
                field::pair_nonzero(ui, tr("W"), &mut edited.width, tr("H"), &mut edited.height);
                changed |= before != (edited.width, edited.height);
            });
            ui.add_enabled_ui(ctx.can_edit, |ui| {
                if ui.button(tr("Use full canvas")).clicked() {
                    let next = (0, 0, project.stage.width, project.stage.height);
                    if (edited.x, edited.y, edited.width, edited.height) != next {
                        (edited.x, edited.y, edited.width, edited.height) = next;
                        changed = true;
                    }
                }
            });
        }
        section::gap(ui);

        let header = section::header(ui, "output-target", tr("OUTPUT"), true, None);
        if header.open {
            let routing = ctx.routing;
            routing.show_errors(ui);
            let mut target = routing.binding(&edited.id);
            let before = target.clone();
            routing.choose_target(ui, &edited.id, &mut target);
            if target != before {
                actions.push(InspectorAction::SetOutputTarget {
                    id: edited.id.clone(),
                    target,
                });
            }
        }
        section::gap(ui);

        let header = section::header(ui, "output-geometry", tr("GEOMETRY"), true, None);
        if header.open {
            let mut mode = edited
                .calibration
                .as_ref()
                .map(|calibration| calibration.mode);
            let previous = mode;
            ui.add_enabled_ui(ctx.can_edit, |ui| {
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
                edited.calibration = match mode {
                    None => None,
                    Some(next_mode) => Some(match edited.calibration.take() {
                        Some(calibration) => calibration.with_mode(next_mode),
                        None => match next_mode {
                            ScreenWarpMode::Corners => ScreenCalibration::identity(),
                            ScreenWarpMode::Mesh => {
                                ScreenCalibration::from_mesh(MeshWarp::identity(3, 3))
                            }
                        },
                    }),
                };
                changed = true;
            }

            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        edited.calibration.is_some(),
                        egui::Button::new(tr("Copy calibration")),
                    )
                    .clicked()
                {
                    self.clipboard = edited.calibration.clone().map(|mut cal| {
                        if cal.mode == ScreenWarpMode::Corners {
                            cal.mesh = None;
                        }
                        cal
                    });
                }
                if ui
                    .add_enabled(
                        ctx.can_edit && self.clipboard.is_some(),
                        egui::Button::new(tr("Paste calibration")),
                    )
                    .clicked()
                {
                    edited.calibration = self.clipboard.clone();
                    changed = true;
                }
                if let Some(cal) = &self.clipboard {
                    ui.label(theme::muted(match cal.mode {
                        ScreenWarpMode::Corners => tr("Corners"),
                        ScreenWarpMode::Mesh => tr("Mesh"),
                    }));
                }
            });
            if edited.calibration.is_some() {
                ui.horizontal(|ui| {
                    let label =
                        edited
                            .calibration
                            .as_ref()
                            .map_or(tr("Off"), |cal| match cal.mode {
                                ScreenWarpMode::Corners => tr("Four-corner warp"),
                                ScreenWarpMode::Mesh => tr("Mesh warp"),
                            });
                    ui.label(theme::muted(label));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add_enabled(ctx.can_edit, egui::Button::new(tr("Reset")))
                            .clicked()
                            && let Some(calibration) = edited.calibration.as_mut()
                        {
                            *calibration = match calibration.mode {
                                ScreenWarpMode::Corners => ScreenCalibration::identity(),
                                ScreenWarpMode::Mesh => {
                                    let (rows, cols, interpolation) = calibration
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

            if let Some(calibration) = edited.calibration.as_mut() {
                match calibration.mode {
                    ScreenWarpMode::Corners => {
                        ui.label(theme::muted(tr("Normalized output coordinates (0–1)")));
                        ui.add_enabled_ui(ctx.can_edit, |ui| {
                            for (index, label) in ["TL", "TR", "BR", "BL"].into_iter().enumerate() {
                                let point = &mut calibration.corners[index];
                                let mut label = theme::mono(label);
                                if selection.point()
                                    == Some(crate::calibration_handle::CalibrationHandle::Corner(
                                        index,
                                    ))
                                {
                                    label = label.color(theme::WARNING);
                                }
                                let before = (point.x, point.y);
                                ui.horizontal(|ui| {
                                    ui.add_sized([22.0, 24.0], egui::Label::new(label));
                                    field::pair_f32(ui, "X", &mut point.x, "Y", &mut point.y);
                                });
                                changed |= before != (point.x, point.y);
                            }
                        });
                    }
                    ScreenWarpMode::Mesh => {
                        changed |= self.mesh.draw(
                            ui,
                            calibration,
                            ctx.can_edit,
                            &edited.id,
                            selection.point(),
                        );
                    }
                }
                if calibration.mode == ScreenWarpMode::Mesh {
                    calibration.sync_corners_from_mesh();
                }
                if let Err(error) = calibration.validate_geometry() {
                    ui.colored_label(theme::ERROR, tr(error.message()));
                } else if let Some(error) = self.geometry_error {
                    ui.colored_label(theme::ERROR, tr(error.message()));
                } else if calibration.is_identity() {
                    ui.label(theme::muted(tr("Enabled with no distortion")));
                }
            } else {
                ui.label(theme::muted(tr(
                    "Direct crop keeps the output unchanged. Choose Corners or Mesh to calibrate geometry.",
                )));
            }
        }
        section::gap(ui);

        let header = section::header(
            ui,
            "output-test-pattern",
            tr("CALIBRATION TEST PATTERN"),
            true,
            None,
        );
        if header.open {
            let before = edited.test_pattern;
            ui.add_enabled_ui(ctx.can_edit, |ui| {
                egui::ComboBox::from_id_salt("output-test-pattern")
                    .selected_text(test_pattern_label(edited.test_pattern))
                    .show_ui(ui, |ui| {
                        for option in test_pattern_options() {
                            ui.selectable_value(
                                &mut edited.test_pattern,
                                option,
                                test_pattern_label(option),
                            );
                        }
                    });
            });
            changed |= before != edited.test_pattern;
            ui.label(theme::muted(tr(
                "The calibration test pattern replaces this output while you align geometry, blend and color. It follows the full output chain and is saved with the show; turn it off before playback.",
            )));
        }
        section::gap(ui);

        let header = section::header(ui, "output-edge-blend", tr("EDGE BLEND"), true, None);
        if header.open {
            changed |= self.blend.draw(ui, ctx, &mut edited, actions);
            ui.horizontal(|ui| {
                ui.label(theme::muted(tr(
                    "Overlap feathering on the projector output",
                )));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_enabled(ctx.can_edit, egui::Button::new(tr("Reset")))
                        .clicked()
                    {
                        let next = EdgeBlend::neutral();
                        changed |= edited.edge_blend != next;
                        edited.edge_blend = next;
                    }
                });
            });
            if ctx.can_edit {
                ui.horizontal_wrapped(|ui| {
                    if ui.button(tr("Clear")).clicked() {
                        let mut next = edited.edge_blend;
                        for edge in BlendEdge::ALL {
                            next.set_width(edge, 0.0);
                        }
                        changed |= edited.edge_blend != next;
                        edited.edge_blend = next;
                    }
                    for percent in [10.0, 15.0] {
                        if ui
                            .button(message("All {percent}%", &[("percent", &percent)]))
                            .clicked()
                        {
                            let mut next = edited.edge_blend;
                            for edge in BlendEdge::ALL {
                                next.set_width(edge, percent / 100.0);
                            }
                            changed |= edited.edge_blend != next;
                            edited.edge_blend = next;
                        }
                    }
                });
            }
            for edge in BlendEdge::ALL {
                let before = edited.edge_blend.width(edge);
                let mut percent = before * 100.0;
                ui.add_enabled_ui(ctx.can_edit, |ui| {
                    ui.add(
                        egui::Slider::new(&mut percent, 0.0..=50.0)
                            .clamping(egui::SliderClamping::Edits)
                            .text(edge_label(edge))
                            .suffix("%")
                            .max_decimals(3),
                    );
                });
                if percent != before * 100.0 {
                    edited.edge_blend.set_width(edge, percent / 100.0);
                    changed = true;
                }
            }
            let before = edited.edge_blend.gamma;
            ui.add_enabled_ui(ctx.can_edit, |ui| {
                ui.add(
                    egui::Slider::new(&mut edited.edge_blend.gamma, 1.0..=4.0)
                        .clamping(egui::SliderClamping::Edits)
                        .text(tr("Blend curve"))
                        .max_decimals(2),
                );
            });
            changed |= edited.edge_blend.gamma != before;
            if ctx.show_advanced {
                egui::CollapsingHeader::new(tr("Per-edge curve"))
                    .id_salt("output-per-edge-gamma")
                    .show(ui, |ui| {
                        for edge in BlendEdge::ALL {
                            let mut override_gamma = edited.edge_blend.gammas()[edge.index()];
                            let before = edited.edge_blend.gamma_for(edge);
                            ui.add_enabled_ui(ctx.can_edit, |ui| {
                                ui.add(
                                    egui::Slider::new(&mut override_gamma, 1.0..=4.0)
                                        .clamping(egui::SliderClamping::Edits)
                                        .text(edge_label(edge))
                                        .max_decimals(2),
                                );
                            });
                            if override_gamma != before {
                                edited.edge_blend.set_gamma(edge, Some(override_gamma));
                                changed = true;
                            }
                        }
                    });
            }
            ui.label(theme::muted(tr(
                "Use matching widths on adjacent outputs. The two S-curves cross at 50% in the overlap.",
            )));
            if !edited.edge_blend.validate() {
                ui.colored_label(theme::ERROR, tr("Edge blend values are out of range"));
            }
        }
        section::gap(ui);

        let header = section::header(ui, "output-black-level", tr("BLACK LEVEL LIFT"), true, None);
        if header.open {
            ui.horizontal(|ui| {
                ui.label(theme::muted(tr(
                    "Match projector black outside the overlap",
                )));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_enabled(ctx.can_edit, egui::Button::new(tr("Reset")))
                        .clicked()
                    {
                        let next = BlackLevel::neutral();
                        changed |= edited.black_level != next;
                        edited.black_level = next;
                    }
                });
            });
            if ui
                .add_enabled(ctx.can_edit, egui::Button::new(tr("Select test pattern…")))
                .clicked()
            {
                section::reveal(ui, "output-test-pattern");
                ui.ctx().request_repaint();
            }
            for (label, value) in [
                (tr("Red"), &mut edited.black_level.red),
                (tr("Green"), &mut edited.black_level.green),
                (tr("Blue"), &mut edited.black_level.blue),
            ] {
                let before = *value;
                let mut percent = *value * 100.0;
                ui.add_enabled_ui(ctx.can_edit, |ui| {
                    ui.add(
                        egui::Slider::new(&mut percent, 0.0..=10.0)
                            .text(label)
                            .suffix("%")
                            .fixed_decimals(1),
                    );
                });
                if (percent / 100.0 - before).abs() > f32::EPSILON {
                    *value = percent / 100.0;
                    changed = true;
                }
            }
            let before = edited.black_level.feather;
            let mut percent = before * 100.0;
            ui.add_enabled_ui(ctx.can_edit, |ui| {
                ui.add(
                    egui::Slider::new(&mut percent, 0.0..=100.0)
                        .text(tr("Feather"))
                        .suffix("%")
                        .fixed_decimals(0),
                );
            });
            if (percent / 100.0 - before).abs() > f32::EPSILON {
                edited.black_level.feather = percent / 100.0;
                changed = true;
            }
            changed |= super::output_black::draw(ui, &mut edited, ctx.can_edit);
            if !edited.black_level.validate() {
                ui.colored_label(theme::ERROR, tr("Black level values are out of range"));
            }
        }
        section::gap(ui);

        let header = section::header(ui, "output-color", tr("COLOR CORRECTION"), true, None);
        if header.open {
            changed |= self.color_match.draw(ui, ctx, &mut edited, actions);
            ui.horizontal(|ui| {
                ui.label(theme::muted(tr("Linear-light output correction")));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_enabled(ctx.can_edit, egui::Button::new(tr("Reset")))
                        .clicked()
                    {
                        let next = ColorCorrection::neutral();
                        changed |= edited.color != next;
                        edited.color = next;
                    }
                });
            });
            if ctx.can_edit {
                ui.horizontal_wrapped(|ui| {
                    for (label, value) in [
                        (tr("Neutral"), ColorCorrection::neutral()),
                        (
                            tr("Punch"),
                            ColorCorrection {
                                brightness: 1.05,
                                contrast: 1.12,
                                gamma: 1.05,
                                ..edited.color
                            },
                        ),
                        (
                            tr("Soft"),
                            ColorCorrection {
                                brightness: 0.96,
                                contrast: 0.92,
                                gamma: 1.18,
                                ..edited.color
                            },
                        ),
                    ] {
                        if ui.button(label).clicked() {
                            changed |= edited.color != value;
                            edited.color = value;
                        }
                    }
                });
            }
            let before = edited.color;
            let mut brightness = before.brightness * 100.0;
            let mut contrast = before.contrast * 100.0;
            ui.add_enabled_ui(ctx.can_edit, |ui| {
                ui.add(
                    egui::Slider::new(&mut brightness, 0.0..=200.0)
                        .text(tr("Brightness"))
                        .suffix("%")
                        .fixed_decimals(0),
                );
                ui.add(
                    egui::Slider::new(&mut contrast, 0.0..=200.0)
                        .text(tr("Contrast"))
                        .suffix("%")
                        .fixed_decimals(0),
                );
                ui.add(
                    egui::Slider::new(&mut edited.color.gamma, 0.2..=5.0)
                        .text(tr("Gamma"))
                        .fixed_decimals(2),
                );
            });
            if (brightness / 100.0 - before.brightness).abs() > f32::EPSILON {
                edited.color.brightness = brightness / 100.0;
                changed = true;
            }
            if (contrast / 100.0 - before.contrast).abs() > f32::EPSILON {
                edited.color.contrast = contrast / 100.0;
                changed = true;
            }
            changed |= edited.color.gamma != before.gamma;
            if !edited.color.validate() {
                ui.colored_label(theme::ERROR, tr("Color correction values are out of range"));
            }
        }
        section::gap(ui);

        let header = section::header(ui, "output-rotation", tr("ROTATION"), true, None);
        if header.open {
            let before = edited.rotation;
            ui.add_enabled_ui(ctx.can_edit, |ui| {
                field::segmented(
                    ui,
                    &mut edited.rotation,
                    &[
                        (OutputRotation::None, "0°"),
                        (OutputRotation::Clockwise90, "90°"),
                        (OutputRotation::Degrees180, "180°"),
                        (OutputRotation::Clockwise270, "270°"),
                    ],
                );
            });
            changed |= edited.rotation != before;
            ui.label(theme::muted(tr(
                "Rotation applies before geometry, so the physical edge blend stays on the projector edge.",
            )));
        }
        section::gap(ui);

        let header = section::header(ui, "output-masks", tr("MASKS"), true, None);
        if header.open {
            ui.horizontal(|ui| {
                ui.label(theme::muted(message(
                    "{count} mask(s)",
                    &[("count", &edited.masks.len())],
                )));
                if ui.button(tr("Edit masks…")).clicked() {
                    actions.push(InspectorAction::EditMasks(edited.id.clone()));
                }
            });
        }

        if changed {
            let calibration_check = if edited.calibration != current.calibration {
                edited
                    .calibration
                    .as_ref()
                    .map_or(Ok(()), ScreenCalibration::validate)
            } else {
                Ok(())
            };
            let valid = calibration_check.is_ok()
                && edited.edge_blend.validate()
                && edited.black_level.validate()
                && edited.color.validate();
            if valid {
                self.geometry_error = None;
                actions.push(InspectorAction::Edit(InspectorEdit::Screen(Box::new(
                    ScreenEdit::Update(edited.clone()),
                ))));
            } else if let Err(error) = calibration_check {
                self.geometry_error = Some(error);
            }
        }

        section::gap(ui);
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("Projector view")).clicked() {
                actions.push(InspectorAction::PreviewOutput(edited.id.clone()));
            }
            if ui
                .add_enabled(ctx.can_edit, egui::Button::new(tr("Duplicate")))
                .clicked()
            {
                actions.push(InspectorAction::Edit(InspectorEdit::Screen(Box::new(
                    ScreenEdit::Duplicate(edited.id.clone()),
                ))));
            }
            if ui
                .add_enabled(ctx.can_edit, egui::Button::new(tr("Delete…")))
                .clicked()
            {
                self.confirm_delete = true;
            }
        });
        if self.confirm_delete && ctx.can_edit {
            let references = project
                .layers
                .iter()
                .flat_map(|layer| &layer.cues)
                .filter(|cue| cue.output_id.as_deref() == Some(edited.id.as_str()))
                .count();
            let choice = ConfirmDialog::new(
                ("delete-output", edited.id.clone()),
                tr("Delete projector"),
                message(
                    "Delete {name}? {count} cue(s) will move to the full stage.",
                    &[("name", &edited.display_name()), ("count", &references)],
                ),
            )
            .primary(tr("Delete"))
            .cancel(tr("Cancel"))
            .danger()
            .show(ui.ctx());
            match choice {
                Some(ConfirmAction::Primary) => {
                    actions.push(InspectorAction::Edit(InspectorEdit::Screen(Box::new(
                        ScreenEdit::Delete {
                            id: edited.id.clone(),
                            move_cues_to_stage: true,
                        },
                    ))));
                    self.confirm_delete = false;
                }
                Some(ConfirmAction::Cancelled | ConfirmAction::Dismissed) => {
                    self.confirm_delete = false;
                }
                Some(ConfirmAction::Secondary) | None => {}
            }
        }

        if ctx.show_advanced {
            section::gap(ui);
            let header = section::header(ui, "output-advanced", tr("ADVANCED"), false, None);
            if header.open {
                ui.horizontal(|ui| {
                    ui.label(theme::muted(tr("ID")));
                    ui.add(egui::Label::new(theme::mono(edited.id.clone())).truncate());
                });
            }
        }
    }
}

fn test_pattern_options() -> [Option<OutputTestPattern>; 9] {
    [
        None,
        Some(OutputTestPattern::Grid),
        Some(OutputTestPattern::Crosshair),
        Some(OutputTestPattern::ColorBars),
        Some(OutputTestPattern::GraySteps),
        Some(OutputTestPattern::GrayGradient),
        Some(OutputTestPattern::Checkerboard),
        Some(OutputTestPattern::White),
        Some(OutputTestPattern::Black),
    ]
}

fn test_pattern_label(pattern: Option<OutputTestPattern>) -> String {
    match pattern {
        None => tr("Off").to_owned(),
        Some(OutputTestPattern::Grid) => tr("Alignment grid").to_owned(),
        Some(OutputTestPattern::Crosshair) => tr("Center crosshair").to_owned(),
        Some(OutputTestPattern::ColorBars) => tr("SMPTE color bars").to_owned(),
        Some(OutputTestPattern::GraySteps) => tr("Gray steps").to_owned(),
        Some(OutputTestPattern::GrayGradient) => tr("Gray gradient").to_owned(),
        Some(OutputTestPattern::Checkerboard) => tr("Checkerboard").to_owned(),
        Some(OutputTestPattern::Black) => tr("Full black").to_owned(),
        Some(OutputTestPattern::White) => tr("Full white").to_owned(),
    }
}

pub(super) fn edge_label(edge: BlendEdge) -> &'static str {
    match edge {
        BlendEdge::Left => tr("Left edge"),
        BlendEdge::Right => tr("Right edge"),
        BlendEdge::Top => tr("Top edge"),
        BlendEdge::Bottom => tr("Bottom edge"),
    }
}
