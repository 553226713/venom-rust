use std::{
    io,
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::{Duration, Instant},
};

use eframe::egui;
use venom::{
    local_settings,
    localization::tr,
    model::FrameRate,
    playback::{PlaybackCommand, PlaybackState},
    producer::Document,
    protocol::{CommandRequest, NodeAssetState, Request, Response},
};

use super::{dialog::BaseDialog, local_show::LocalShow, theme};

const AUDIO_FILE: &str = "runner-audio.json";

pub struct LivePanel {
    pub open: bool,
    confirm_end: Option<u64>,
    cues: Vec<(u64, u64, String)>,
    locked: bool,
    stale: bool,
    audio: bool,
    autoplay: bool,
    pending_id: Option<String>,
    discover: bool,
    rate: Option<FrameRate>,
    project: String,
    show: Option<LocalShow>,
    starting: Option<Receiver<io::Result<LocalShow>>>,
    update: Option<Receiver<io::Result<Response>>>,
    sending: bool,
    status: Option<Response>,
    poll_at: Instant,
    error: Option<String>,
}

impl Default for LivePanel {
    fn default() -> Self {
        let audio =
            local_settings::file(AUDIO_FILE).and_then(|path| local_settings::read::<bool>(&path));
        Self {
            open: false,
            confirm_end: None,
            cues: vec![],
            locked: false,
            stale: false,
            audio: audio.as_ref().ok().copied().flatten().unwrap_or(true),
            autoplay: false,
            pending_id: None,
            discover: true,
            rate: None,
            project: String::new(),
            show: None,
            starting: None,
            update: None,
            sending: false,
            status: None,
            poll_at: Instant::now(),
            error: audio.err().map(|e| e.to_string()),
        }
    }
}

impl LivePanel {
    pub fn active(&self) -> bool {
        self.show.is_some() || self.starting.is_some()
    }

    fn ready(&self) -> bool {
        let Some(Response::Status {
            pending_at: None,
            nodes,
            ..
        }) = &self.status
        else {
            return false;
        };
        !nodes.is_empty()
            && nodes.iter().filter(|node| !node.optional).all(|node| {
                node.ready
                    && node.online
                    && node.asset_error.is_none()
                    && node.output_error.is_none()
            })
    }

    pub fn can_send(&self) -> bool {
        !self.locked && !self.stale && !self.autoplay && !self.sending && self.ready()
    }

    pub fn take_start_error(&mut self) -> Option<String> {
        if self.active() {
            None
        } else {
            self.error.take()
        }
    }

    pub fn cancel_start(&mut self) {
        if self.autoplay && self.show.is_none() {
            self.detach();
            self.discover = true;
        }
    }

    pub fn state(&self) -> Option<PlaybackState> {
        match &self.status {
            Some(Response::Status { playback, .. }) => Some(playback.state),
            _ => None,
        }
    }

    pub fn start(&mut self, document: &Document, unsaved_routing: bool) {
        if self.active() {
            return;
        }
        if unsaved_routing {
            self.error = Some(tr("Save the project to apply output bindings.").into());
            return;
        }
        self.error = None;
        self.rate = Some(document.project().frame_rate);
        self.project = document.project().name.clone();
        let document = document.clone();
        let audio = self.audio;
        self.launch(move |id| LocalShow::start(document, audio, id));
    }
    pub fn deploy(&mut self, doc: &Document, revision: u64, boundary: bool) {
        self.open = true;
        if self.starting.is_some() {
            return;
        }
        let doc = doc.clone();
        let audio = self.audio;
        let live = self.show.clone();
        self.launch(move |id| LocalShow::deploy(doc, audio, revision, id, live, boundary));
    }
    fn launch(&mut self, task: impl FnOnce(String) -> io::Result<LocalShow> + Send + 'static) {
        self.discover = false;
        self.error = None;
        let id = uuid::Uuid::new_v4().to_string();
        self.pending_id = Some(id.clone());
        match background("local-show", move || task(id)) {
            Ok(starting) => {
                self.starting = Some(starting);
                self.autoplay = true;
            }
            Err(e) => self.error = Some(e.to_string()),
        }
    }

    pub fn command(&mut self, command: PlaybackCommand) {
        if !(self.can_send() || command == PlaybackCommand::Stop && !self.sending && !self.stale) {
            return;
        }
        let Some(Response::Status {
            session,
            revision,
            accepted_sequence,
            ..
        }) = &self.status
        else {
            return;
        };
        let Some(sequence) = accepted_sequence.checked_add(1) else {
            self.error = Some(tr("Director command sequence exhausted").into());
            return;
        };
        self.error = None;
        self.request(Request::Command(CommandRequest {
            session: *session,
            revision: *revision,
            sequence,
            command,
        }));
        if self.sending {
            self.status = None;
        }
    }

    pub fn problem(&self) -> Option<&str> {
        if let Some(error) = &self.error {
            return Some(error);
        }
        let Response::Status { nodes, .. } = self.status.as_ref()? else {
            return None;
        };
        nodes.iter().filter(|node| !node.optional).find_map(|node| {
            if !self.autoplay && !node.online {
                return Some(tr("Runner offline"));
            }
            node.asset_error.as_deref().or(node.output_error.as_deref())
        })
    }

    pub fn summary(&self) -> &str {
        if let Some(error) = self.problem() {
            return error;
        }
        if !self.active() {
            return tr("Off air");
        }
        if self.autoplay {
            return tr("Preparing Runner…");
        }
        if let Some(Response::Status {
            playback,
            pending_at,
            ..
        }) = &self.status
        {
            if pending_at.is_some() {
                return tr("Command scheduled");
            }
            if playback.go_armed {
                return tr("GO armed · advancing at section end");
            }
        }
        match self.state() {
            Some(PlaybackState::Playing) => tr("On air"),
            Some(PlaybackState::Paused) => tr("Paused"),
            Some(PlaybackState::WaitingForGo) => tr("Waiting for GO"),
            Some(PlaybackState::Ended) => tr("Ended"),
            Some(PlaybackState::Stopped) => tr("Stopped"),
            None => tr("Command scheduled"),
        }
    }

    pub fn timecode(&self) -> Option<String> {
        let Response::Status { playback, .. } = self.status.as_ref()? else {
            return None;
        };
        let s = self.rate?.frame_time(playback.frame).as_secs();
        Some(format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60))
    }

    pub fn tick(&mut self, ctx: &egui::Context) {
        self.receive();
        if self.discover && !self.active() && Instant::now() >= self.poll_at {
            self.poll_at = Instant::now() + Duration::from_secs(1);
            self.connect();
        }
        if self.autoplay
            && self.show.is_some()
            && matches!(
                self.status,
                Some(Response::Status {
                    ref nodes,
                    ..
                }) if !nodes.is_empty() && nodes.iter().all(|n|n.optional || n.ready)
            )
        {
            self.autoplay = false;
        }
        if self.active() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if self.show.is_some() && self.update.is_none() && Instant::now() >= self.poll_at {
            self.locked = self.show.as_ref().is_some_and(LocalShow::locked);
            self.request(Request::Status);
        }
    }

    fn connect(&mut self) {
        match LocalShow::connect() {
            Ok(Some(show)) => {
                self.attach(show);
                self.error = None;
            }
            Ok(None) => {}
            Err(e) => self.error = Some(e.to_string()),
        }
    }
    fn attach(&mut self, show: LocalShow) {
        self.cues = show.cues();
        self.locked = show.locked();
        self.rate = Some(show.rate);
        self.project = show.name.clone();
        self.show = Some(show);
        self.poll_at = Instant::now();
        self.discover = true;
    }
    pub fn draw(&mut self, ctx: &egui::Context, unsaved_routing: bool) {
        if !self.open {
            return;
        }
        let modal = BaseDialog::new("live-settings", tr("Live settings"))
            .width(415.0)
            .order(egui::Order::Middle)
            .show_scrollable(ctx, 480.0, |ui| {
                ui.label(tr("Closing the editor keeps live playback running."));
                if let Some(show) = &self.show {
                    let mut locked = self.locked;
                    if ui
                        .checkbox(&mut locked, tr("Live controls locked"))
                        .changed()
                    {
                        match show.set_lock(locked) {
                            Ok(()) => {
                                self.locked = locked;
                                if locked {
                                    self.confirm_end = None;
                                }
                            }
                            Err(e) => self.error = Some(e.to_string()),
                        }
                    }
                }
                if self.stale {
                    ui.colored_label(theme::WARNING, tr("Connection lost · last known status"));
                }
                if let Some(show) = &self.show
                    && self.confirm_end == Some(show.session)
                {
                    ui.colored_label(
                        theme::WARNING,
                        venom::localization::message(
                            "End {project} on {outputs}?",
                            &[
                                ("project", &show.name),
                                ("outputs", &show.outputs.join(" · ")),
                            ],
                        ),
                    );
                    ui.horizontal(|ui| {
                        if ui.button(tr("End live session")).clicked() {
                            self.end_session()
                        }
                        if ui.button(tr("Cancel")).clicked() {
                            self.confirm_end = None;
                        }
                    });
                    return;
                }
                if !self.active() {
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(tr("Reconnect")).clicked() {
                            self.discover = true;
                            self.connect();
                            if self.show.is_none() && self.error.is_none() {
                                self.error = Some(tr("No running show").into());
                            }
                        }
                        if ui
                            .add_enabled(
                                LocalShow::has_saved(),
                                egui::Button::new(tr("Play last deployment")),
                            )
                            .clicked()
                        {
                            self.launch(LocalShow::resume);
                        }
                    });
                } else if self.show.is_some() {
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(tr("Disconnect control")).clicked() {
                            self.detach();
                            self.discover = false;
                        }
                        if ui
                            .add_enabled(
                                !self.locked && !self.sending && !self.stale,
                                egui::Button::new(tr("Stop playback")),
                            )
                            .clicked()
                        {
                            self.command(PlaybackCommand::Stop);
                        }
                        if ui.button(tr("End live session")).clicked() {
                            self.stop();
                        }
                    });
                }
                if ui
                    .add_enabled(
                        !self.active(),
                        egui::Checkbox::new(&mut self.audio, tr("Enable Runner audio")),
                    )
                    .changed()
                {
                    match local_settings::file(AUDIO_FILE)
                        .and_then(|p| local_settings::write(&p, &self.audio))
                    {
                        Ok(()) => self.error = None,
                        Err(e) => {
                            self.audio = !self.audio;
                            self.error = Some(e.to_string());
                        }
                    }
                }
                if unsaved_routing {
                    ui.colored_label(
                        theme::WARNING,
                        tr("Save the project to apply output bindings."),
                    );
                }
                if let Some(error) = self.problem() {
                    ui.colored_label(theme::ERROR, error);
                }
                if !self.active() {
                    return;
                }
                ui.separator();
                ui.label(&self.project);
                if let Some(show) = &self.show {
                    ui.label(venom::localization::message(
                        "Revision {revision} · Session {session}",
                        &[("revision", &show.revision), ("session", &show.session)],
                    ));
                    let mut overrides = show.overrides();
                    for (name, (id, three, pattern)) in show.outputs.iter().zip(&show.sources) {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(format!("{name} · {}", if *three { "3D" } else { "2D" }));
                            if *pattern {
                                let mut active = !overrides.contains(id);
                                if ui.checkbox(&mut active, tr("Test pattern")).changed() {
                                    overrides.retain(|entry| entry != id);
                                    if !active {
                                        overrides.push(id.clone())
                                    }
                                    if let Err(e) = show.set_overrides(&overrides) {
                                        self.error = Some(e.to_string())
                                    }
                                }
                            }
                        });
                    }
                    let black = LocalShow::blackout();
                    if ui
                        .button(if black {
                            tr("Restore picture")
                        } else {
                            tr("Blackout · keep clock running")
                        })
                        .clicked()
                        && let Err(e) = LocalShow::set_blackout(!black)
                    {
                        self.error = Some(e.to_string())
                    }
                    if black {
                        ui.colored_label(theme::WARNING, tr("Blackout · keep clock running"));
                    }
                    if show.switching() {
                        ui.label(tr("Preparing deployment…"));
                        if ui.button(tr("Cancel deployment")).clicked()
                            && let Err(e) = show.cancel_switch()
                        {
                            self.error = Some(e.to_string())
                        }
                    } else if ui.button(tr("Roll back deployment")).clicked()
                        && let Err(e) = show.rollback()
                    {
                        self.error = Some(e.to_string())
                    }
                    if let Some(error) = show.switch_error() {
                        ui.colored_label(theme::ERROR, error);
                    }
                }
                let mut command = None;
                if let (
                    Some(show),
                    Some(Response::Status {
                        playback, nodes, ..
                    }),
                ) = (&self.show, &self.status)
                {
                    ui.label(venom::localization::message(
                        "{state} · Frame {frame}",
                        &[("state", &self.summary()), ("frame", &playback.frame)],
                    ));
                    ui.label(venom::localization::message(
                        "{frames} frames remaining",
                        &[("frames", &show.last_frame.saturating_sub(playback.frame))],
                    ));
                    ui.collapsing(tr("Live cues"), |ui| {
                        let next = self
                            .cues
                            .iter()
                            .find(|(a, _, _)| *a > playback.frame)
                            .map(|c| c.0);
                        for (start, end, label) in &self.cues {
                            let color = if (*start..*end).contains(&playback.frame) {
                                theme::GOOD
                            } else if Some(*start) == next {
                                theme::WARNING
                            } else {
                                theme::MUTED
                            };
                            ui.colored_label(color, format!("{start}–{end} · {label}"));
                        }
                    });
                    if let Some(section) = show
                        .sections
                        .iter()
                        .rev()
                        .find(|s| s.start_frame <= playback.frame)
                    {
                        ui.label(&section.name);
                    }
                    for node in nodes {
                        ui.label(&node.id);
                        if let Some(peaks) = node.peaks {
                            for (channel, peak) in ["L", "R"].into_iter().zip(peaks) {
                                ui.add(
                                    egui::ProgressBar::new(f32::from(peak) / 100.)
                                        .text(format!("{channel} {peak}%")),
                                );
                            }
                        }
                        for output in &node.outputs {
                            ui.label(output);
                        }
                        if node.online
                            && node.outputs.is_empty()
                            && node.id != crate::output_routing::LOCAL_RUNNER_ID
                        {
                            ui.colored_label(
                                theme::WARNING,
                                tr("Assign an output to a display or a virtual screen first"),
                            );
                        }
                        if !node.online {
                            ui.colored_label(theme::WARNING, tr("Runner offline"));
                        }
                        if let Some(snapshot) = node.playback {
                            ui.label(venom::localization::message(
                                "Frame {frame} · offset {delta} · command {sequence}",
                                &[
                                    ("frame", &snapshot.frame),
                                    ("delta", &(snapshot.frame as i128 - playback.frame as i128)),
                                    ("sequence", &node.applied_sequence.unwrap_or_default()),
                                ],
                            ));
                        }
                        if node.ready {
                            ui.colored_label(theme::GOOD, tr("Runner ready"));
                        }
                        if !node.assets.is_empty() {
                            let ready = node
                                .assets
                                .iter()
                                .filter(|asset| asset.state == NodeAssetState::Ready)
                                .count();
                            ui.label(venom::localization::message(
                                "Assets ready: {ready} of {total}",
                                &[("ready", &ready), ("total", &node.assets.len())],
                            ));
                            for asset in &node.assets {
                                let (label, color) = match asset.state {
                                    NodeAssetState::Waiting => (tr("Waiting"), theme::WARNING),
                                    NodeAssetState::Ready => (tr("Ready"), theme::GOOD),
                                    NodeAssetState::Failed => (tr("Failed"), theme::ERROR),
                                };
                                ui.horizontal(|ui| {
                                    if let Some((offset, total)) = asset.transfer {
                                        ui.add(
                                            egui::ProgressBar::new(
                                                offset as f32 / total.max(1) as f32,
                                            )
                                            .desired_width(88.)
                                            .show_percentage(),
                                        );
                                    } else {
                                        ui.colored_label(color, label);
                                    }
                                    ui.label(theme::mono(
                                        asset.content_id.chars().take(12).collect::<String>(),
                                    ));
                                    if let Some(error) = &asset.error {
                                        ui.label(error);
                                    }
                                });
                            }
                            if let Some(digest) = &node.manifest_digest {
                                ui.label(theme::mono(format!(
                                    "{} {}…",
                                    tr("Manifest"),
                                    digest.chars().take(12).collect::<String>()
                                )));
                            }
                        }
                    }
                    ui.add_enabled_ui(self.can_send(), |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for (key, cmd) in [
                                ("Play", PlaybackCommand::Play),
                                ("Pause", PlaybackCommand::Pause),
                                ("GO", PlaybackCommand::Go),
                                ("Return to start", PlaybackCommand::Seek(0)),
                            ] {
                                if ui.button(tr(key)).clicked() {
                                    command = Some(cmd)
                                }
                            }
                        });
                        ui.menu_button(tr("Jump to section"), |ui| {
                            for section in &show.sections {
                                if ui
                                    .button(format!("{} · {}", section.start_frame, section.name))
                                    .clicked()
                                {
                                    command =
                                        Some(PlaybackCommand::JumpSection(section.start_frame));
                                    ui.close();
                                }
                            }
                        });
                    });
                } else {
                    ui.label(self.summary());
                }
                if let Some(command) = command {
                    self.command(command);
                }
            });
        self.open = !modal.closed;
        if modal.closed {
            self.confirm_end = None;
        }
    }

    fn request(&mut self, request: Request) {
        let Some(show) = self.show.clone() else {
            return;
        };
        self.poll_at = Instant::now() + Duration::from_millis(200);
        let sending = matches!(request, Request::Command(_));
        match background("live-control", move || show.send(&request)) {
            Ok(update) => {
                self.sending = sending;
                self.update = Some(update);
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    fn receive(&mut self) {
        if let Some(result) = self.starting.as_ref().and_then(receive) {
            self.starting = None;
            self.pending_id = None;
            match result {
                Ok(show) => {
                    self.attach(show);
                }
                Err(error) => {
                    self.autoplay = false;
                    self.error = Some(error.to_string());
                }
            }
        }
        if let Some(result) = self.update.as_ref().and_then(receive) {
            self.sending = false;
            self.update = None;
            match result {
                Ok(status @ Response::Status { .. }) => {
                    self.error = None;
                    self.stale = false;
                    self.status = Some(status);
                }
                Ok(Response::Scheduled { .. }) => self.poll_at = Instant::now(),
                Ok(_) => self.error = Some(tr("Unexpected Director response").into()),
                Err(error) => {
                    self.stale = true;
                    self.error = Some(error.to_string());
                }
            }
        }
        if let Some(show) = &self.show
            && Instant::now() >= self.poll_at
            && self.update.is_none()
            && let Ok(current) = LocalShow::connect()
            && current.as_ref().map(|s| s.session) != Some(show.session)
        {
            let error = show.failure();
            self.detach();
            self.error = error;
            if let Some(new) = current {
                self.attach(new)
            }
            self.discover = true;
        }
    }
    pub fn stop(&mut self) {
        if self.locked {
            self.open = true;
            return;
        }
        if let Some(show) = &self.show {
            self.open = true;
            self.confirm_end = Some(show.session);
        } else {
            self.end_session()
        }
    }
    fn end_session(&mut self) {
        if let Some(id) = self
            .show
            .as_ref()
            .map(|s| &s.deployment)
            .or(self.pending_id.as_ref())
            && let Err(e) = LocalShow::end(id)
        {
            self.error = Some(e.to_string());
            return;
        }
        self.detach();
        self.poll_at = Instant::now() + Duration::from_millis(600);
        self.discover = true;
    }
    fn detach(&mut self) {
        self.pending_id = None;
        self.starting = None;
        self.autoplay = false;
        self.confirm_end = None;
        self.stale = false;
        self.show = None;
        self.sending = false;
        self.update = None;
        self.status = None;
        self.error = None;
    }
}

fn background<T: Send + 'static>(
    name: &str,
    work: impl FnOnce() -> io::Result<T> + Send + 'static,
) -> io::Result<Receiver<io::Result<T>>> {
    let (send, receive) = mpsc::channel();
    thread::Builder::new().name(name.into()).spawn(move || {
        let _ = send.send(work());
    })?;
    Ok(receive)
}

fn receive<T>(receiver: &Receiver<io::Result<T>>) -> Option<io::Result<T>> {
    match receiver.try_recv() {
        Ok(result) => Some(result),
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => {
            Some(Err(io::Error::other(tr("Live playback worker stopped"))))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancelling_start_discards_late_worker_result() {
        let (sender, receiver) = mpsc::channel();
        let mut live = LivePanel {
            starting: Some(receiver),
            autoplay: true,
            ..Default::default()
        };
        live.cancel_start();
        assert!(!live.active());
        assert!(!live.autoplay);
        assert!(!live.can_send());
        assert!(sender.send(Err(io::Error::other("late result"))).is_err());
    }
}
