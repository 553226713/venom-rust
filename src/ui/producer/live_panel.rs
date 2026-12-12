use std::{
    io,
    net::SocketAddr,
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::{Duration, Instant},
};
use venom::localization::tr;

use eframe::egui;
use venom::{
    playback::{PlaybackCommand, PlaybackState},
    producer::Document,
    protocol::{CommandRequest, NodeAssetState, Request, Response, exchange},
};

use super::{local_show::LocalShow, theme};

pub struct LivePanel {
    pub open: bool,
    audio: bool,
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
        Self {
            open: false,
            audio: true,
            show: None,
            starting: None,
            update: None,
            sending: false,
            status: None,
            poll_at: Instant::now(),
            error: None,
        }
    }
}

impl LivePanel {
    pub fn draw(
        &mut self,
        ctx: &egui::Context,
        document: Option<&Document>,
        unsaved_routing: bool,
    ) {
        self.receive();
        if self.show.is_some() || self.starting.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if self.show.is_some() && self.update.is_none() && Instant::now() >= self.poll_at {
            self.request(Request::Status);
        }

        let mut open = self.open;
        if open {
            egui::Window::new(tr("Live playback"))
                .open(&mut open)
                .min_width(410.0)
                .default_width(415.0)
                .anchor(egui::Align2::RIGHT_TOP, [-18.0, 152.0])
                .show(ctx, |ui| self.controls(ui, document, unsaved_routing));
        }
        self.open = open;
    }

    fn controls(&mut self, ui: &mut egui::Ui, document: Option<&Document>, unsaved_routing: bool) {
        if self.show.is_some() {
            ui.horizontal(|ui| {
                ui.label(tr("Local Director and Runner"));
                if ui.button(tr("End local show")).clicked() {
                    self.stop();
                }
            });
            let Some(show) = &self.show else { return };
            let mut command = None;
            if let Some(Response::Status {
                playback,
                pending_at,
                nodes,
                ..
            }) = &self.status
            {
                let node = nodes.first();
                let ready = node.is_some_and(|node| node.ready);
                let scheduled = pending_at.is_some();
                let state = match playback.state {
                    PlaybackState::WaitingForGo => tr("Waiting for GO").into(),
                    state => tr(&format!("{:?}", state)).to_owned(),
                };
                ui.label(venom::localization::message(
                    "{state} · Frame {frame}",
                    &[("state", &state), ("frame", &playback.frame)],
                ));
                if let Some(section) = show
                    .sections
                    .iter()
                    .rev()
                    .find(|section| section.start_frame <= playback.frame)
                {
                    ui.label(&section.name);
                }
                if let Some(error) = node.and_then(|node| node.asset_error.as_ref()) {
                    ui.colored_label(theme::ERROR, error);
                } else {
                    ui.weak(if ready {
                        tr("Runner ready")
                    } else {
                        tr("Preparing Runner…")
                    });
                }
                if let Some(error) = node.and_then(|node| node.output_error.as_deref()) {
                    ui.colored_label(theme::ERROR, error);
                }
                if playback.go_armed {
                    ui.label(tr("GO armed · advancing at section end"));
                }
                if scheduled {
                    ui.weak(tr("Command scheduled"));
                }
                let armed = !self.sending && !scheduled;
                ui.horizontal(|ui| {
                    for (label, action, available) in [
                        (
                            tr("Play"),
                            PlaybackCommand::Play,
                            ready
                                && !matches!(
                                    playback.state,
                                    PlaybackState::Playing | PlaybackState::WaitingForGo
                                ),
                        ),
                        (
                            tr("Pause"),
                            PlaybackCommand::Pause,
                            playback.state == PlaybackState::Playing,
                        ),
                        (
                            tr("Stop"),
                            PlaybackCommand::Stop,
                            playback.state != PlaybackState::Stopped,
                        ),
                        (tr("GO"), PlaybackCommand::Go, ready),
                    ] {
                        if ui
                            .add_enabled(armed && available, egui::Button::new(label))
                            .clicked()
                        {
                            command = Some(action);
                        }
                    }
                    if let Some(node) = node
                        && !node.assets.is_empty()
                    {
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
                                ui.colored_label(color, label);
                                ui.label(theme::mono(
                                    &asset.content_id[..asset.content_id.len().min(12)],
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
                                &digest[..12]
                            )));
                        }
                    }
                    ui.add_enabled_ui(armed && ready, |ui| {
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
                });
            } else {
                ui.label(tr("Waiting for Director status…"));
            }
            if let Some(command) = command
                && let Some(Response::Status {
                    session,
                    revision,
                    accepted_sequence,
                    ..
                }) = &self.status
            {
                if let Some(sequence) = accepted_sequence.checked_add(1) {
                    self.error = None;
                    self.request(Request::Command(CommandRequest {
                        session: *session,
                        revision: *revision,
                        sequence,
                        command,
                    }));
                    // Keep controls locked until the scheduled state has been polled.
                    self.status = None;
                } else {
                    self.error = Some(tr("Director command sequence exhausted").into());
                }
            }
        } else if self.starting.is_some() {
            ui.label(tr("Publishing the show and preparing the local Runner…"));
        } else {
            ui.label(tr(
                "Saved physical and virtual screens open on the first Play or GO.",
            ));
            ui.checkbox(&mut self.audio, tr("Enable Runner audio"));
            if unsaved_routing {
                ui.colored_label(
                    theme::WARNING,
                    tr("Save the project to apply output bindings."),
                );
            }
            if let Some(document) = document
                && ui
                    .add_enabled(
                        document.project().duration_frames() > 0 && !unsaved_routing,
                        egui::Button::new(tr("Start local show")),
                    )
                    .clicked()
            {
                let document = document.clone();
                let audio = self.audio;
                match background("local-show", move || LocalShow::start(document, audio)) {
                    Ok(starting) => {
                        self.error = None;
                        self.starting = Some(starting);
                        ui.ctx().request_repaint_after(Duration::from_millis(100));
                    }
                    Err(error) => self.error = Some(error.to_string()),
                }
            }
        }
        if let Some(error) = &self.error {
            ui.colored_label(theme::ERROR, error);
        }
    }

    fn request(&mut self, request: Request) {
        let Some(address) = self.show.as_ref().map(|show| show.director.address()) else {
            return;
        };
        self.poll_at = Instant::now() + Duration::from_millis(200);
        let sending = matches!(request, Request::Command(_));
        match background("live-control", move || send(address, &request)) {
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
            match result {
                Ok(show) => {
                    self.show = Some(show);
                    self.poll_at = Instant::now();
                }
                Err(error) => self.error = Some(error.to_string()),
            }
        }
        if let Some(result) = self.update.as_ref().and_then(receive) {
            self.sending = false;
            self.update = None;
            match result {
                Ok(status @ Response::Status { .. }) => self.status = Some(status),
                Ok(Response::Scheduled { .. }) => self.poll_at = Instant::now(),
                Ok(_) => self.error = Some(tr("Unexpected Director response").into()),
                Err(error) => {
                    self.status = None;
                    self.error = Some(error.to_string());
                }
            }
        }
        if let Some(show) = &mut self.show
            && let Err(error) = show.runner_error()
        {
            self.stop();
            self.error = Some(error.to_string());
        }
    }

    fn stop(&mut self) {
        self.show = None;
        self.sending = false;
        self.update = None;
        self.status = None;
        self.error = None;
    }
}

fn send(address: SocketAddr, request: &Request) -> io::Result<Response> {
    match exchange(address, request)? {
        Response::Rejected(message) => Err(io::Error::other(message)),
        response => Ok(response),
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
