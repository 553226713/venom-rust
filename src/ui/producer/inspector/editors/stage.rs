use std::num::NonZeroU32;

use eframe::egui::{self, Ui};
use venom::{localization::tr, model::Project, producer::ScreenEdit};

use crate::{
    inspector::{
        InspectorAction, InspectorContext, InspectorEdit, PropertyEditor, field, preview, section,
        summary::InspectorSummary,
    },
    selection::{Selection, SelectionTarget},
    theme,
};

#[derive(Default)]
pub struct StageEditor {
    width: u32,
    height: u32,
    original_width: u32,
    original_height: u32,
}

impl PropertyEditor for StageEditor {
    fn supports(&self, selection: &Selection) -> bool {
        matches!(selection.primary(), Some(SelectionTarget::Stage))
    }

    fn summary(&self, selection: &Selection, project: &Project) -> InspectorSummary {
        let _ = selection;
        InspectorSummary {
            kind: tr("STAGE"),
            title: tr("Stage canvas").to_owned(),
            subtitle: format!("{} × {} px", project.stage.width, project.stage.height),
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
        if self.width == 0 {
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
        preview::card(ui, 104.0, |_, painter, rect| {
            let stage = rect;
            painter.rect_filled(stage, 2, egui::Color32::from_rgb(25, 31, 40));
            painter.rect_stroke(
                stage,
                2,
                egui::Stroke::new(1.0, theme::BORDER),
                egui::StrokeKind::Inside,
            );
            painter.text(
                stage.center(),
                egui::Align2::CENTER_CENTER,
                format!("{} × {}", project.stage.width, project.stage.height),
                egui::FontId::monospace(12.0),
                theme::MUTED,
            );
        });
        let header = section::header(ui, "stage-canvas", tr("CANVAS"), true, None);
        if header.open {
            ui.add_enabled_ui(ctx.can_edit, |ui| {
                let mut width = self.width as u64;
                let mut height = self.height as u64;
                field::pair_u64(ui, tr("W"), &mut width, tr("H"), &mut height);
                self.width = width as u32;
                self.height = height as u32;
            });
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
        }
        section::gap(ui);
        ui.horizontal(|ui| {
            ui.label(theme::muted(tr("Projectors")));
            ui.label(theme::mono(project.stage.outputs.len().to_string()));
        });
        ui.horizontal(|ui| {
            ui.label(theme::muted(tr("Scene objects")));
            ui.label(theme::mono(project.scene_objects.len().to_string()));
        });
        ui.horizontal(|ui| {
            ui.label(theme::muted(tr("Projection surfaces")));
            ui.label(theme::mono(project.stage.surfaces.len().to_string()));
        });
    }
}
