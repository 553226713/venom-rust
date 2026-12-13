use super::survey::Survey;
use super::{SceneView, StageAction, Tool, projector_gizmo};
use crate::theme;
use eframe::egui::{self, Rect, Stroke, vec2};
use venom::{
    localization::tr,
    model::StageOutput,
    producer::{Document, ScreenEdit},
};

impl SceneView {
    /// Draws the contextual projector toolbar as a floating overlay so showing
    /// it never changes the canvas layout.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn floating_toolbar(
        &mut self,
        ui: &egui::Ui,
        rect: Rect,
        document: &Document,
        outputs: &[StageOutput],
        selected_output: Option<&str>,
        selected_cue: Option<&str>,
        editable: bool,
    ) -> (Option<StageAction>, Option<Rect>) {
        if self.dialog_open
            || self.survey.is_some()
            || (self.tool == Tool::Select && selected_output.is_none())
        {
            return (None, None);
        }
        let mut action = None;
        let area = egui::Area::new(ui.make_persistent_id("projector-toolbar"))
            // The stage canvas sits inside the central panel margin; move up
            // by that margin so the strip touches the panel above it.
            .fixed_pos(rect.left_top() - vec2(0.0, f32::from(theme::STAGE_MARGIN)))
            .order(egui::Order::Foreground)
            .movable(false)
            .show(ui.ctx(), |ui| {
                ui.set_width(rect.width().max(180.0));
                egui::Frame::new()
                    .fill(theme::BAR)
                    .stroke(Stroke::new(1.0, theme::BORDER))
                    .corner_radius(egui::CornerRadius {
                        nw: 0,
                        ne: 0,
                        sw: 6,
                        se: 6,
                    })
                    .inner_margin(egui::Margin {
                        left: 8,
                        right: 8,
                        top: 5,
                        bottom: 5,
                    })
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            let placing_projector = matches!(self.tool, Tool::PlaceProjector(_));
                            if self.tool != Tool::Select {
                                if ui.button(tr("Done")).clicked() {
                                    self.finish_tool();
                                    return;
                                }
                                if placing_projector {
                                    ui.label(tr(
                                        "Drag on the screen to set coverage (fits the projector aspect; click = full surface)",
                                    ));
                                } else {
                                    self.framing.toolbar(ui);
                                }
                            }
                            if let Some(o) = outputs.iter().find(|o| {
                                Some(o.id.as_str()) == self.tool.output().or(selected_output)
                            }) {
                                if self.tool == Tool::Select
                                    && editable
                                    && o.projector.as_ref().is_some_and(|p| p.enabled)
                                    && ui.button(tr("Calibrate")).clicked()
                                {
                                    self.finish_tool();
                                    self.survey = Some(Survey::new(o));
                                    action = Some(StageAction::Projector(o.id.clone()));
                                }
                                if matches!(self.tool, Tool::Select | Tool::Lens(_)) {
                                    if ui.button(tr("Projector preview")).clicked() {
                                        action =
                                            Some(StageAction::ToggleProjectorPreview(o.id.clone()));
                                    }
                                    if self.tool == Tool::Select
                                        && editable
                                        && o.projector.as_ref().is_some_and(|p| p.enabled)
                                        && ui.button(tr("Auto place")).clicked()
                                    {
                                        self.finish_tool();
                                        self.tool = Tool::PlaceProjector(o.id.clone());
                                        action = Some(StageAction::Projector(o.id.clone()));
                                    }
                                    if self.tool == Tool::Select
                                        && editable
                                        && o.projector.as_ref().is_some_and(|p| p.enabled)
                                        && ui.button(tr("Aim at view")).clicked()
                                    {
                                        let mut output = o.clone();
                                        if let Some(projector) = &mut output.projector {
                                            projector.rotation = projector_gizmo::look_rotation(
                                                projector.position,
                                                self.camera.target,
                                            );
                                        }
                                        action = Some(StageAction::Screen(Box::new(
                                            ScreenEdit::Update(output),
                                        )));
                                    }
                                    if ui
                                        .add_enabled(
                                            editable || o.calibration.is_some(),
                                            egui::Button::new(tr("Geometry adjustment")),
                                        )
                                        .clicked()
                                    {
                                        self.finish_tool();
                                        self.tool = Tool::Geometry(o.id.clone());
                                        if o.calibration.is_none() {
                                            action = Some(StageAction::Screen(Box::new(
                                                ScreenEdit::Calibrate {
                                                    id: o.id.clone(),
                                                    calibration: Some(
                                                        venom::model::ScreenCalibration::identity(),
                                                    ),
                                                },
                                            )));
                                        } else {
                                            action = Some(StageAction::Projector(o.id.clone()));
                                        }
                                    }
                                }
                            }
                            if matches!(self.tool, Tool::Masks(_) | Tool::Surfaces) {
                                let output = self
                                    .tool
                                    .output()
                                    .and_then(|id| outputs.iter().find(|output| output.id == id));
                                if let Some(edit) =
                                    self.shape_tools(ui, document, output, selected_cue, editable)
                                {
                                    action = Some(edit);
                                }
                            }
                        });
                    });
            });
        (action, Some(area.response.rect))
    }
}
