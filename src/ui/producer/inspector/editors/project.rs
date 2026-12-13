use std::num::NonZeroU32;

use eframe::egui::{self, Ui};
use venom::{
    localization::{message, tr},
    model::Project,
    producer::ScreenEdit,
};

use crate::{
    inspector::{
        InspectorAction, InspectorContext, InspectorEdit, PropertyEditor, field, preview, section,
        summary::InspectorSummary,
    },
    selection::{Selection, SelectionTarget},
    theme,
};

#[derive(Default)]
pub struct ProjectEditor {
    identity: Option<String>,
    name: String,
    width: u32,
    height: u32,
    original_width: u32,
    original_height: u32,
}

impl PropertyEditor for ProjectEditor {
    fn supports(&self, selection: &Selection) -> bool {
        matches!(selection.primary(), Some(SelectionTarget::Project))
    }

    fn summary(&self, selection: &Selection, project: &Project) -> InspectorSummary {
        let _ = selection;
        InspectorSummary {
            kind: tr("PROJECT"),
            title: project.name.clone(),
            subtitle: tr("Programme").to_owned(),
            color: theme::ACCENT,
            badges: Vec::new(),
        }
    }

    fn draw(
        &mut self,
        ui: &mut Ui,
        _selection: &Selection,
        ctx: &InspectorContext<'_>,
        actions: &mut Vec<InspectorAction>,
    ) {
        let project = ctx.project();
        if self.identity.as_deref() != Some(project.id.as_str()) {
            self.identity = Some(project.id.clone());
            self.name = project.name.clone();
            self.width = project.stage.width.get();
            self.height = project.stage.height.get();
            self.original_width = self.width;
            self.original_height = self.height;
        }
        if self.width == self.original_width && self.height == self.original_height {
            self.width = project.stage.width.get();
            self.height = project.stage.height.get();
            self.original_width = self.width;
            self.original_height = self.height;
        }

        preview::card(ui, 74.0, |_, painter, rect| {
            painter.text(
                rect.left_top(),
                egui::Align2::LEFT_TOP,
                tr("Programme"),
                theme::semibold(10.0),
                theme::ACCENT,
            );
            painter.text(
                rect.left_top() + egui::vec2(0.0, 22.0),
                egui::Align2::LEFT_TOP,
                message(
                    "{assets} media · {tracks} tracks · {cues} cues",
                    &[
                        ("assets", &project.assets.len()),
                        ("tracks", &project.layers.len()),
                        (
                            "cues",
                            &project
                                .layers
                                .iter()
                                .map(|layer| layer.cues.len())
                                .sum::<usize>(),
                        ),
                    ],
                ),
                egui::FontId::monospace(11.0),
                theme::TEXT,
            );
            painter.text(
                rect.left_bottom(),
                egui::Align2::LEFT_BOTTOM,
                message(
                    "Stage {width} × {height} px · {duration} frames",
                    &[
                        ("width", &project.stage.width),
                        ("height", &project.stage.height),
                        ("duration", &project.duration_frames()),
                    ],
                ),
                egui::FontId::monospace(10.5),
                theme::MUTED,
            );
        });

        let header = section::header(ui, "project-general", tr("GENERAL"), true, None);
        if header.open {
            ui.add_enabled_ui(ctx.can_edit, |ui| {
                let response = field::text(ui, tr("Project name"), &mut self.name);
                if response.lost_focus() && self.name != project.name {
                    actions.push(InspectorAction::Edit(InspectorEdit::ProjectName(
                        self.name.clone(),
                    )));
                }
            });
            ui.horizontal(|ui| {
                ui.label(theme::muted(tr("Frame rate")));
                ui.label(theme::mono(format!(
                    "{}/{} fps",
                    project.frame_rate.numerator(),
                    project.frame_rate.denominator()
                )));
            });
        }
        section::gap(ui);

        let header = section::header(ui, "project-canvas", tr("STAGE CANVAS"), true, None);
        if header.open {
            ui.add_enabled_ui(ctx.can_edit, |ui| {
                let mut width = self.width as u64;
                let mut height = self.height as u64;
                let (w, h) = field::pair_u64(ui, tr("W"), &mut width, tr("H"), &mut height);
                if w.changed() || h.changed() {
                    self.width = width.min(u32::MAX as u64) as u32;
                    self.height = height.min(u32::MAX as u64) as u32;
                }
            });
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        ctx.can_edit
                            && NonZeroU32::new(self.width).is_some()
                            && NonZeroU32::new(self.height).is_some()
                            && (self.width != project.stage.width.get()
                                || self.height != project.stage.height.get()),
                        egui::Button::new(tr("Apply canvas size")),
                    )
                    .clicked()
                {
                    actions.push(InspectorAction::Edit(InspectorEdit::Screen(Box::new(
                        ScreenEdit::ResizeStage {
                            width: NonZeroU32::new(self.width).unwrap(),
                            height: NonZeroU32::new(self.height).unwrap(),
                        },
                    ))));
                }
                if ui.button(tr("Use current")).clicked() {
                    self.width = project.stage.width.get();
                    self.height = project.stage.height.get();
                }
            });
        }
        section::gap(ui);

        if ctx.show_advanced {
            let header = section::header(ui, "project-advanced", tr("ADVANCED"), false, None);
            if header.open {
                ui.horizontal(|ui| {
                    ui.label(theme::muted(tr("Project ID")));
                    ui.add(egui::Label::new(theme::mono(project.id.clone())).truncate());
                });
                ui.horizontal(|ui| {
                    ui.label(theme::muted(tr("Format")));
                    ui.label(theme::mono(project.format_version.to_string()));
                });
            }
        }
    }
}
