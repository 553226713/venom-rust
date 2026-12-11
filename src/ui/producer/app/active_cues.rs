use eframe::egui;
use venom::localization::tr;
use venom::producer::Document;

use crate::{theme, timeline_view::TimelineView};

pub(super) fn active_cues(
    ui: &mut egui::Ui,
    document: &Document,
    timeline: &TimelineView,
    playhead: u64,
) {
    let project = document.project();
    let draft = timeline.draft(project);
    let frame = draft.as_ref().map_or(playhead, |(_, frame)| *frame);
    let drafts = draft
        .as_ref()
        .map_or(&[][..], |(drafts, _)| drafts.as_slice());
    let solo = timeline.solo();
    ui.horizontal(|ui| {
        ui.label(theme::title(tr("Active cues")));
        ui.label(theme::mono(venom::localization::message(
            "Frame {frame}",
            &[("frame", &frame)],
        )));
    });
    let tracks: Vec<_> = project.visible_layers(solo).collect();
    let mut samples = project.scene_at(frame, drafts, solo).peekable();
    if samples.peek().is_none() {
        ui.label(theme::muted(tr("No cue at this frame")));
    }
    for sample in samples {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            let media = project
                .asset_for(sample.cue)
                .map_or_else(|| tr("Test pattern").into(), |asset| asset.display_name());
            ui.add(
                egui::Label::new(egui::RichText::new(media.as_ref()).font(theme::semibold(13.0)))
                    .truncate(),
            )
            .on_hover_text(media);
            ui.label(theme::muted(format!(
                "{} · {}",
                tracks[sample.track_index].name,
                sample
                    .output
                    .map_or(tr("Full stage"), venom::model::StageOutput::display_name),
            )));
            if let Some(source) = sample.source_frame {
                ui.label(theme::mono(venom::localization::message(
                    "Source frame {source}",
                    &[("source", &source)],
                )));
                if sample.gain < 1.0 {
                    ui.label(theme::muted(format!("{:.0}% opacity", sample.gain * 100.0)));
                }
            } else {
                ui.label(theme::muted(tr("Source ended")));
            }
        });
    }
}
