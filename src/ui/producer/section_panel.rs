use eframe::egui;
use venom::localization::tr;
use venom::{
    model::{Project, SectionEnd, ShowSection},
    playback::PlaybackCommand,
    producer::SectionEdit,
};

#[derive(Default)]
pub struct SectionPanel {
    pub open: bool,
    draft: Option<ShowSection>,
}

impl SectionPanel {
    pub fn inspect(&mut self, section: &ShowSection) {
        self.draft = Some(section.clone());
        self.open = true;
    }

    pub fn show(
        &mut self,
        ctx: &egui::Context,
        project: &Project,
        playhead: u64,
        error: &mut Option<String>,
    ) -> (Option<SectionEdit>, Option<PlaybackCommand>) {
        let (mut edit, mut preview) = (None, None);
        let duration = project.duration_frames();
        egui::Window::new(tr("Programme sections"))
            .open(&mut self.open)
            .default_width(435.0)
            .anchor(egui::Align2::CENTER_TOP, [-115.0, 155.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            playhead < duration,
                            egui::Button::new(tr("Add at playhead")),
                        )
                        .clicked()
                    {
                        *error = None;
                        edit = Some(SectionEdit::Add(playhead));
                    }
                    if ui
                        .add_enabled(duration > 0, egui::Button::new(tr("Preview GO")))
                        .clicked()
                    {
                        preview = Some(PlaybackCommand::Go);
                    }
                });
                if project.timeline_settings.sections.is_empty() {
                    ui.label(tr("Add a section at the start of each part of the show."));
                }
                egui::ScrollArea::vertical()
                    .max_height(245.0)
                    .show(ui, |ui| {
                        for section in &project.timeline_settings.sections {
                            ui.horizontal(|ui| {
                                ui.monospace(format!("{:>6}", section.start_frame));
                                if ui
                                    .selectable_label(
                                        self.draft
                                            .as_ref()
                                            .is_some_and(|draft| draft.id == section.id),
                                        &section.name,
                                    )
                                    .clicked()
                                {
                                    self.draft = Some(section.clone());
                                    *error = None;
                                }
                                ui.weak(end_label(section.end));
                                if ui
                                    .add_enabled(
                                        section.start_frame < duration,
                                        egui::Button::new(tr("Jump")),
                                    )
                                    .clicked()
                                {
                                    preview =
                                        Some(PlaybackCommand::JumpSection(section.start_frame));
                                }
                            });
                        }
                    });
                if let Some(draft) = self.draft.as_mut()
                    && let Some(original) = project
                        .timeline_settings
                        .sections
                        .iter()
                        .find(|section| section.id == draft.id)
                {
                    ui.separator();
                    ui.horizontal(|ui| {
                        let label = ui.label(tr("Name"));
                        ui.text_edit_singleline(&mut draft.name)
                            .labelled_by(label.id);
                    });
                    ui.horizontal(|ui| {
                        let label = ui.label(tr("Start frame"));
                        ui.add(egui::DragValue::new(&mut draft.start_frame))
                            .labelled_by(label.id);
                    });
                    ui.horizontal(|ui| {
                        ui.label(tr("At section end"));
                        egui::ComboBox::from_id_salt("section-end")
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
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(draft != original, egui::Button::new(tr("Apply section")))
                            .clicked()
                        {
                            *error = None;
                            edit = Some(SectionEdit::Update(draft.clone()));
                        }
                        if ui.button(tr("Delete section")).clicked() {
                            edit = Some(SectionEdit::Delete(draft.id.clone()));
                            *error = None;
                        }
                    });
                }
                if let Some(message) = error {
                    ui.colored_label(super::theme::ERROR, message);
                }
            });
        (edit, preview)
    }
}

fn end_label(end: SectionEnd) -> &'static str {
    match end {
        SectionEnd::Continue => tr("Continue"),
        SectionEnd::WaitForGo => tr("Wait for GO"),
        SectionEnd::LoopUntilGo => tr("Loop until GO"),
    }
}
