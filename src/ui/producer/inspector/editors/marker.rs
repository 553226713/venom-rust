use eframe::egui::{self, Ui};
use venom::{
    localization::{message, tr},
    model::{Project, TimelineMarker},
    producer::TimelineAnnotation,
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
pub struct MarkerEditor {
    identity: Option<String>,
}

impl MarkerEditor {
    fn target<'a>(
        &self,
        selection: &Selection,
        project: &'a Project,
    ) -> Option<&'a TimelineMarker> {
        let Some(SelectionTarget::Marker(id)) = selection.primary() else {
            return None;
        };
        project
            .timeline_settings
            .markers
            .iter()
            .find(|marker| &marker.id == id)
    }
}

impl PropertyEditor for MarkerEditor {
    fn supports(&self, selection: &Selection) -> bool {
        matches!(selection.primary(), Some(SelectionTarget::Marker(_)))
    }

    fn summary(&self, selection: &Selection, project: &Project) -> InspectorSummary {
        let Some(marker) = self.target(selection, project) else {
            return InspectorSummary::missing();
        };
        InspectorSummary {
            kind: tr("MARKER"),
            title: marker.name.clone(),
            subtitle: message("Frame {frame}", &[("frame", &marker.frame)]),
            color: theme::WARNING,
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
        let Some(marker) = self.target(selection, project).cloned() else {
            return;
        };
        if self.identity.as_deref() != Some(marker.id.as_str()) {
            self.identity = Some(marker.id.clone());
        }
        preview::card(ui, 58.0, |_, painter, rect| {
            let x = rect.left()
                + rect.width() * (marker.frame as f32 / project.duration_frames().max(1) as f32);
            painter.line_segment(
                [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
                egui::Stroke::new(2.0, theme::WARNING),
            );
            painter.text(
                rect.left_bottom(),
                egui::Align2::LEFT_BOTTOM,
                message("Frame {frame}", &[("frame", &marker.frame)]),
                egui::FontId::monospace(10.5),
                theme::MUTED,
            );
        });
        let header = section::header(ui, "marker-general", tr("MARKER"), true, None);
        if header.open {
            let mut name = marker.name.clone();
            let mut frame = marker.frame;
            ui.add_enabled_ui(ctx.can_edit, |ui| {
                if field::text(ui, tr("Name"), &mut name).changed()
                    && name != marker.name
                    && !name.trim().is_empty()
                {
                    actions.push(InspectorAction::Edit(InspectorEdit::Marker(
                        TimelineAnnotation::RenameMarker {
                            id: marker.id.clone(),
                            name: name.clone(),
                        },
                    )));
                }
                if field::number_u64(ui, tr("Frame"), &mut frame).changed() && frame != marker.frame
                {
                    actions.push(InspectorAction::Edit(InspectorEdit::Marker(
                        TimelineAnnotation::MoveMarker {
                            id: marker.id.clone(),
                            frame,
                        },
                    )));
                }
            });
            if ui
                .add_enabled(ctx.can_edit, egui::Button::new(tr("Delete")))
                .clicked()
            {
                actions.push(InspectorAction::Edit(InspectorEdit::Marker(
                    TimelineAnnotation::RemoveMarker(marker.id.clone()),
                )));
            }
        }
    }
}
