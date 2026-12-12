use eframe::egui::{self, Ui};
use venom::{
    localization::{message, tr},
    model::{Project, SectionEnd, ShowSection},
    playback::PlaybackCommand,
    producer::SectionEdit,
};

use crate::{
    inspector::{
        InspectorAction, InspectorContext, InspectorEdit, PropertyEditor, field, section,
        summary::InspectorSummary,
    },
    selection::{Selection, SelectionTarget},
    theme,
};

#[derive(Default)]
pub struct SectionEditor {
    identity: Option<String>,
    original: Option<ShowSection>,
    draft: Option<ShowSection>,
}

impl SectionEditor {
    fn target<'a>(&self, selection: &Selection, project: &'a Project) -> Option<&'a ShowSection> {
        let Some(SelectionTarget::Section(id)) = selection.primary() else {
            return None;
        };
        project
            .timeline_settings
            .sections
            .iter()
            .find(|section| &section.id == id)
    }
}

impl PropertyEditor for SectionEditor {
    fn supports(&self, selection: &Selection) -> bool {
        matches!(selection.primary(), Some(SelectionTarget::Section(_)))
    }

    fn summary(&self, selection: &Selection, project: &Project) -> InspectorSummary {
        let Some(section) = self.target(selection, project) else {
            return InspectorSummary::missing();
        };
        InspectorSummary {
            kind: tr("SECTION"),
            title: section.name.clone(),
            subtitle: message("Starts at {frame}", &[("frame", &section.start_frame)]),
            color: theme::ACCENT,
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
        if self.identity.as_deref() != Some(current.id.as_str())
            || self.original.as_ref() != Some(&current)
        {
            self.identity = Some(current.id.clone());
            self.original = Some(current.clone());
            self.draft = Some(current.clone());
        }
        let Some(draft) = self.draft.as_mut() else {
            return;
        };

        let header = section::header(ui, "section-general", tr("SECTION"), true, None);
        if header.open {
            ui.add_enabled_ui(ctx.can_edit, |ui| {
                field::text(ui, tr("Name"), &mut draft.name);
                field::number_u64(ui, tr("Start frame"), &mut draft.start_frame);
                ui.horizontal(|ui| {
                    ui.label(theme::muted(tr("At section end")));
                    egui::ComboBox::from_id_salt(("section-end", &current.id))
                        .selected_text(end_label(draft.end))
                        .show_ui(ui, |ui| {
                            for end in [
                                SectionEnd::Continue,
                                SectionEnd::WaitForGo,
                                SectionEnd::LoopUntilGo,
                            ] {
                                ui.selectable_value(&mut draft.end, end, end_label(end));
                            }
                        });
                });
            });
            let changed = self.original.as_ref() != Some(&*draft);
            ui.horizontal_wrapped(|ui| {
                if ui.button(tr("Jump to section")).clicked() {
                    actions.push(InspectorAction::Playback(PlaybackCommand::JumpSection(
                        draft.start_frame,
                    )));
                }
                if ui.button(tr("Preview GO")).clicked() {
                    actions.push(InspectorAction::Playback(PlaybackCommand::Go));
                }
            });
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        ctx.can_edit && changed,
                        egui::Button::new(tr("Apply section")),
                    )
                    .clicked()
                {
                    actions.push(InspectorAction::Edit(InspectorEdit::Section(
                        SectionEdit::Update(draft.clone()),
                    )));
                }
                if ui
                    .add_enabled(ctx.can_edit, egui::Button::new(tr("Delete section")))
                    .clicked()
                {
                    actions.push(InspectorAction::Edit(InspectorEdit::Section(
                        SectionEdit::Delete(draft.id.clone()),
                    )));
                }
            });
        }
    }
}

fn end_label(end: SectionEnd) -> &'static str {
    match end {
        SectionEnd::Continue => tr("Continue"),
        SectionEnd::WaitForGo => tr("Wait for GO"),
        SectionEnd::LoopUntilGo => tr("Loop until GO"),
    }
}
