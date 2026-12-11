use eframe::egui;
use venom::localization::tr;

use venom::{playback::PlaybackCommand, producer::ShowClipboard};

use super::ProducerApp;
use crate::clipboard_target::ClipboardTarget;

const PASTE_TIMEOUT: Duration = Duration::from_secs(2);

impl ProducerApp {
    pub(super) fn copy_to_clipboard(&mut self, ctx: &egui::Context, id: &str, media: bool) {
        let Some(document) = &self.document else {
            return;
        };
        let result = if media {
            ShowClipboard::copy_media(document, id)
        } else {
            ShowClipboard::copy_cue(document, id)
        };
        self.status = Some(result.map(|text| {
            ctx.copy_text(text);
            if media {
                tr("Media copied")
            } else {
                tr("Cue copied")
            }
            .into()
        }));
    }

    pub(super) fn request_paste(&mut self, ctx: &egui::Context, target: ClipboardTarget) {
        self.clipboard_target = Some((Instant::now() + PASTE_TIMEOUT, target));
        ctx.memory_mut(|memory| {
            if let Some(focused) = memory.focused() {
                memory.surrender_focus(focused);
            }
        });
        ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
        ctx.request_repaint();
    }

    pub(super) fn handle_clipboard(&mut self, ctx: &egui::Context) {
        if self.job.is_some()
            || self.picker.is_some()
            || self.confirmation.is_some()
            || self.document.is_none()
        {
            self.clipboard_target = None;
            return;
        }
        if self.clipboard_target.is_none()
            && (!self.ribbon.show_timeline
                || ctx.text_edit_focused()
                || self.timeline_view.is_renaming_track())
        {
            return;
        }

        let (copy, paste) = ctx.input(|input| {
            let copy = input
                .events
                .iter()
                .any(|event| matches!(event, egui::Event::Copy));
            let paste = input.events.iter().find_map(|event| match event {
                egui::Event::Paste(text) => Some(text.clone()),
                _ => None,
            });
            (copy, paste)
        });
        let requested = match &self.clipboard_target {
            Some((deadline, _)) if paste.is_none() && Instant::now() < *deadline => {
                ctx.request_repaint_after(deadline.saturating_duration_since(Instant::now()));
                return;
            }
            _ => self.clipboard_target.take().map(|(_, target)| target),
        };
        if copy && let Some(id) = self.timeline_view.selected().map(str::to_owned) {
            self.copy_to_clipboard(ctx, &id, false);
        }
        match (paste, requested) {
            (Some(text), Some(target)) => self.paste_from_clipboard(ctx, &text, target),
            (Some(text), None) if ShowClipboard::is_show_data(&text) => {
                let document = self.document.as_ref().unwrap();
                let target = ClipboardTarget::Timeline {
                    track: self.timeline_view.active_track(document.project()),
                    frame: self.position.frame,
                };
                self.paste_from_clipboard(ctx, &text, target);
            }
            (None, Some(_)) => {
                self.status = Some(Err(std::io::Error::other(tr(
                    "Copy a Venom cue or media item first",
                ))))
            }
            _ => {}
        }
    }

    fn paste_from_clipboard(&mut self, ctx: &egui::Context, text: &str, target: ClipboardTarget) {
        let clipboard = match ShowClipboard::parse(text) {
            Ok(clipboard) => clipboard,
            Err(error) => {
                self.status = Some(Err(error));
                return;
            }
        };
        match target {
            ClipboardTarget::MediaLibrary => self.edit_media(ctx, move |document| {
                document.paste_media(&clipboard)?;
                Ok(tr("Media ready in the library").into())
            }),
            ClipboardTarget::Timeline { track, frame } => {
                self.preview_command(PlaybackCommand::Pause);
                let id = uuid::Uuid::new_v4().to_string();
                let selected = id.clone();
                self.edit_media(ctx, move |document| {
                    document.paste_cue(&clipboard, track.as_deref(), frame, id)?;
                    Ok(tr("Cue pasted").into())
                });
                if self.job.is_some() {
                    self.after_cue_edit = Some((selected, frame));
                }
            }
        }
    }
}
use std::time::{Duration, Instant};
