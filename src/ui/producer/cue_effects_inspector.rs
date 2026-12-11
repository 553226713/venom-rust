use eframe::egui;
use venom::localization::tr;
use venom::{
    model::{CueEffects, MediaCue, MediaEnd},
    producer::{CueAction, CueEdit},
};

#[derive(Default)]
pub struct CueEffectsInspector {
    settings: CueEffects,
}

impl CueEffectsInspector {
    pub fn reset(&mut self, settings: CueEffects) {
        self.settings = settings;
    }

    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        cue: &MediaCue,
        editable: bool,
        video: bool,
    ) -> Option<CueEdit> {
        let mut edit = None;
        let panel = egui::CollapsingHeader::new("Playback effects").show(ui, |ui| {
            ui.add_enabled_ui(editable, |ui| {
                frame_field(ui, tr("Fade in"), &mut self.settings.fade_in_frames);
                frame_field(ui, tr("Fade out"), &mut self.settings.fade_out_frames);
                frame_field(ui, tr("Crossfade in"), &mut self.settings.crossfade_frames)
                    .on_hover_text(tr("Dissolve at the cut from the touching cue on the same track and output. Use at least 2 frames."));
                if self.settings.crossfade_frames == 1 {
                    ui.weak(tr("Crossfade needs at least 2 frames."));
                }
                if video {
                    ui.label(tr("At source end"));
                    let previous = self.settings.media_end;
                    egui::ComboBox::from_id_salt("cue-media-end")
                        .selected_text(end_label(previous))
                        .show_ui(ui, |ui| {
                            for mode in [MediaEnd::Fit, MediaEnd::Stop, MediaEnd::Loop, MediaEnd::Hold] {
                                ui.selectable_value(&mut self.settings.media_end, mode, end_label(mode));
                            }
                        });
                    if self.settings.media_end != previous {
                        self.settings.loop_in_frame = None;
                    }
                }
                if ui.add_enabled(self.settings != cue.effects, egui::Button::new(tr("Apply effects"))).clicked() {
                    edit = Some(CueEdit { cue_id: cue.id.clone(), action: CueAction::SetEffects(self.settings) });
                }
            });
        });
        if panel.header_response.clicked()
            && let Some(body) = panel.body_response
        {
            body.scroll_to_me(Some(egui::Align::Max));
        }
        edit
    }
}

fn frame_field(ui: &mut egui::Ui, label: &str, value: &mut u64) -> egui::Response {
    ui.horizontal(|ui| {
        let label = ui.label(label);
        ui.add(egui::DragValue::new(value).suffix(" fr"))
            .labelled_by(label.id)
    })
    .inner
}

fn end_label(mode: MediaEnd) -> &'static str {
    match mode {
        MediaEnd::Fit => tr("Fit source range"),
        MediaEnd::Stop => tr("Stop"),
        MediaEnd::Loop => tr("Loop"),
        MediaEnd::Hold => tr("Hold last frame"),
    }
}
