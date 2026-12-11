use eframe::egui;
use venom::localization::tr;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum TimelineTool {
    #[default]
    Select,
    Razor,
    Slip,
    Ripple,
    Roll,
    SelectForward,
}

impl TimelineTool {
    pub fn controls(&mut self, ui: &mut egui::Ui) {
        egui::ComboBox::from_id_salt("timeline-edit-tool")
            .selected_text(self.label())
            .show_ui(ui, |ui| {
                for tool in [
                    Self::Select,
                    Self::Razor,
                    Self::Slip,
                    Self::Ripple,
                    Self::Roll,
                    Self::SelectForward,
                ] {
                    ui.selectable_value(self, tool, tool.label())
                        .on_hover_text(tool.hint());
                }
            })
            .response
            .on_hover_text(self.hint());
    }

    fn label(self) -> &'static str {
        match self {
            Self::Select => tr("Select"),
            Self::Razor => tr("Razor"),
            Self::Slip => tr("Slip"),
            Self::Ripple => tr("Ripple"),
            Self::Roll => tr("Roll"),
            Self::SelectForward => tr("Select forward"),
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Self::Select => tr("Select, move or trim cues"),
            Self::Razor => tr("Click inside a cue to split it at that frame"),
            Self::Ripple => tr("Drag a cue edge to trim it and move later cues on this track"),
            Self::Roll => tr("Drag the cut between two touching cues"),
            Self::Slip => tr("Drag a video cue to change its source in-point in place"),
            Self::SelectForward => {
                tr("Select cues starting here or later. Hold Shift for this track only.")
            }
        }
    }
}
