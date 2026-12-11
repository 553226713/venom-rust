use eframe::egui;
use venom::localization::tr;
use venom::{
    model::MediaCue,
    producer::{CueAction, CueEdit},
};

use super::{cue_effects_inspector::CueEffectsInspector, theme};

#[derive(Default)]
pub struct CueInspector {
    effects: CueEffectsInspector,
    original: Option<MediaCue>,
    start: String,
    duration: String,
    source_in: String,
    error: Option<&'static str>,
}

impl CueInspector {
    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        cue: &MediaCue,
        name: &str,
        editable: bool,
        video: bool,
    ) -> Option<CueEdit> {
        if self.original.as_ref() != Some(cue) {
            self.start = cue.start_frame.to_string();
            self.duration = cue.duration_frames.to_string();
            self.source_in = cue.source_in_frame.to_string();
            self.effects.reset(cue.effects);
            self.original = Some(cue.clone());
            self.error = None;
        }
        ui.label(theme::title(tr("Selected cue")));
        ui.add(egui::Label::new(name).truncate())
            .on_hover_text(name);
        let mut edited = None;
        ui.add_enabled_ui(editable, |ui| {
            field(ui, tr("Start frame"), &mut self.start);
            field(ui, tr("Duration in frames"), &mut self.duration);
            field(ui, tr("Source in frame"), &mut self.source_in);
            let changed = self.start != cue.start_frame.to_string()
                || self.duration != cue.duration_frames.to_string()
                || self.source_in != cue.source_in_frame.to_string();
            if ui
                .add_enabled(changed, egui::Button::new(tr("Apply")))
                .clicked()
            {
                match (
                    self.start.trim().parse(),
                    self.duration.trim().parse(),
                    self.source_in.trim().parse(),
                ) {
                    (Ok(start), Ok(duration), Ok(source_in)) if duration > 0 => {
                        self.error = None;
                        edited = Some(CueEdit {
                            cue_id: cue.id.clone(),
                            action: CueAction::SetRange {
                                start,
                                duration,
                                source_in,
                            },
                        });
                    }
                    _ => {
                        self.error = Some(tr(
                            "Enter whole frame numbers and a duration greater than zero.",
                        ))
                    }
                }
            }
        });
        if let Some(error) = self.error {
            ui.colored_label(theme::ERROR, error);
        }
        self.effects.draw(ui, cue, editable, video).or(edited)
    }
}

fn field(ui: &mut egui::Ui, label: &str, value: &mut String) {
    let description = ui.label(theme::muted(label));
    ui.add(egui::TextEdit::singleline(value).desired_width(ui.available_width()))
        .labelled_by(description.id);
}
