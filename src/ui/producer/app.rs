use std::{
    io,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
};
use venom::localization::tr;

mod backups;
mod clipboard;
mod console;
use console::Console;
mod history;
mod inspector;
mod media_assets;
mod playback_panels;
mod projects;
mod recovery;
mod save_project;
mod stage;
mod timeline;

use eframe::egui;
use venom::{
    model::Project,
    playback::{PlaybackCommand, PlaybackSnapshot, PlaybackState},
    producer::{CueEdit, Document, PreviewTransport},
};

use super::{
    clipboard_target::ClipboardTarget,
    dialog::{ConfirmAction, ConfirmDialog},
    file_picker,
    inspector::InspectorPanel,
    live_panel::LivePanel,
    media_drop::MediaDrop,
    media_import_job::MediaImportJob,
    media_library::MediaLibrary,
    pending_action::PendingAction,
    picker_kind::PickerKind,
    preview_sound::PreviewSound,
    publication_center::PublicationCenter,
    recent_projects::RecentProjects,
    ribbon::{Ribbon, RibbonCommand},
    selection::{Selection, SelectionOrigin, SelectionTarget},
    settings_dialog::SettingsDialog,
    stage_view, theme,
    timeline_command::TimelineCommand,
    timeline_dock::TimelineDock,
    timeline_view::TimelineView,
};

type FileResult = (Option<Document>, io::Result<String>);
type SaveResult = (Option<Project>, io::Result<String>);

pub struct ProducerApp {
    ribbon: Ribbon,
    settings: Option<SettingsDialog>,
    timeline_dock: TimelineDock,
    timeline_view: TimelineView,
    inspector: InspectorPanel,
    selection: Selection,
    live: LivePanel,
    console: Console,
    publications: Option<PublicationCenter>,
    media_library: MediaLibrary,
    importing_model: bool,
    media_import: Option<MediaImportJob>,
    after_cue_edit: Option<(String, u64)>,
    clipboard_target: Option<(std::time::Instant, ClipboardTarget)>,
    document: Option<Document>,
    position: PlaybackSnapshot,
    transport: PreviewTransport,
    preview_sound: PreviewSound,
    stage: stage_view::StageView,
    picker: Option<PickerKind>,
    confirmation: Option<PendingAction>,
    after_save: Option<PendingAction>,
    job: Option<Receiver<FileResult>>,
    save_job: Option<Receiver<SaveResult>>,
    status: Option<io::Result<String>>,
    allow_close: bool,
    recent: RecentProjects,
    pending_binding_save: Option<super::binding_save::BindingSave>,
    opening_project: bool,
    history_open: bool,
    recovery: recovery::Recovery,
}

impl ProducerApp {
    pub fn new(path: Option<PathBuf>, ctx: &egui::Context) -> Self {
        let (recent, status) = Self::load_preferences();
        let mut app = Self {
            ribbon: Ribbon::default(),
            settings: None,
            timeline_dock: TimelineDock::default(),
            timeline_view: TimelineView::default(),
            inspector: InspectorPanel::default(),
            selection: Selection::default(),
            live: LivePanel::default(),
            console: Console::default(),
            publications: None,
            media_library: MediaLibrary::default(),
            importing_model: false,
            media_import: None,
            after_cue_edit: None,
            clipboard_target: None,
            document: None,
            position: PlaybackSnapshot {
                frame: 0,
                go_armed: false,
                state: PlaybackState::Stopped,
            },
            transport: PreviewTransport::default(),
            preview_sound: PreviewSound::default(),
            stage: stage_view::StageView::default(),
            picker: None,
            confirmation: None,
            after_save: None,
            job: None,
            save_job: None,
            status,
            allow_close: false,
            recent,
            pending_binding_save: None,
            opening_project: false,
            history_open: false,
            recovery: Default::default(),
        };
        if let Some(path) = path {
            app.perform(PendingAction::Open(path), ctx);
        }
        app
    }

    fn start(&mut self, ctx: &egui::Context, task: impl FnOnce() -> FileResult + Send + 'static) {
        let (sender, receiver) = mpsc::channel();
        let ctx = ctx.clone();
        match thread::Builder::new()
            .name("producer-file".into())
            .spawn(move || {
                let _ = sender.send(task());
                ctx.request_repaint();
            }) {
            Ok(_) => {
                self.job = Some(receiver);
                self.status = None;
            }
            Err(error) => {
                self.after_save = None;
                self.status = Some(Err(error));
            }
        }
    }

    fn finish_job(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.job else {
            return;
        };
        let (document, mut result) = match job.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
                return;
            }
            Err(TryRecvError::Disconnected) => (
                None,
                Err(io::Error::other(tr("File operation interrupted"))),
            ),
        };
        self.job = None;
        let opened = std::mem::take(&mut self.opening_project) && result.is_ok();
        if let Some(document) = document {
            let switched = self
                .document
                .as_ref()
                .is_none_or(|old| old.path() != document.path());
            if result.is_ok()
                && (switched || !document.dirty())
                && let Err(error) = self.recent.remember(&document)
            {
                // The file operation already succeeded. Keep it successful for pending actions.
                eprintln!("Could not save recent projects: {error}");
                let detail = format!(
                    "{} {error}",
                    venom::localization::tr("Could not save recent projects.")
                );
                result = result.map(|message| format!("{message} · {detail}"));
            }
            if switched || opened {
                self.recovery = Default::default();
                self.live.cancel_start();
                self.stage.discard_routing();
                self.transport = PreviewTransport::default();
                self.position = self.transport.snapshot(document.project());
                self.stage.reset_media();
                self.media_library = MediaLibrary::default();
                self.timeline_view = TimelineView::default();
                self.selection = Selection::default();
                self.clipboard_target = None;
                self.publications = None;
            }
            self.document = Some(document);
        }

        let success = result.is_ok();
        self.status = Some(result);
        if let Some((id, frame)) = self.after_cue_edit.take()
            && success
        {
            self.select(SelectionTarget::Cue(id), SelectionOrigin::Timeline);
            self.preview_command(PlaybackCommand::Seek(frame));
        }
    }

    fn finish_save_job(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.save_job else {
            return;
        };
        let (saved_project, result) = match job.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(60));
                return;
            }
            Err(TryRecvError::Disconnected) => (
                None,
                Err(io::Error::other(tr("File operation interrupted"))),
            ),
        };
        self.save_job = None;
        let success = result.is_ok();
        if success
            && let (Some(document), Some(saved_project)) = (&mut self.document, saved_project)
            && document.project() == &saved_project
        {
            document.mark_saved();
            self.recovery.discard();
        }
        if let Some(save) = self.pending_binding_save.take()
            && success
        {
            self.stage.binding_saved(save);
        }
        self.status = Some(result);
        if success && let Some(action) = self.after_save.take() {
            self.perform(action, ctx);
        } else if !success {
            self.after_save = None;
        }
    }

    fn perform(&mut self, action: PendingAction, ctx: &egui::Context) {
        if self.save_job.is_some()
            && matches!(
                &action,
                PendingAction::Open(_) | PendingAction::Create(_) | PendingAction::Home
            )
        {
            self.after_save = Some(action);
            return;
        }
        match action {
            action @ (PendingAction::Open(_) | PendingAction::Create(_)) => {
                let (path, create) = match action {
                    PendingAction::Open(path) => (path, false),
                    PendingAction::Create(path) => (path, true),
                    PendingAction::Home | PendingAction::Close => unreachable!(),
                };
                self.start(ctx, move || {
                    let result = if create {
                        Document::create(&path)
                    } else {
                        Document::open(&path)
                    };
                    match result {
                        Ok(document) => {
                            let template = if create {
                                "Created {project}"
                            } else {
                                "Opened {project}"
                            };
                            let message = venom::localization::message(
                                template,
                                &[("project", &document.project().name)],
                            );
                            (Some(document), Ok(message))
                        }
                        Err(error) => (
                            None,
                            Err(io::Error::new(
                                error.kind(),
                                format!("{}: {error}", path.display()),
                            )),
                        ),
                    }
                });
                self.opening_project = self.job.is_some();
            }
            PendingAction::Home => {
                self.live.cancel_start();
                self.console.reset_message();
                self.document = None;
                self.selection = Selection::default();
                self.stage.discard_routing();
                self.status = None;

                self.ribbon.show_project_tab();
            }
            PendingAction::Close => {
                self.allow_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    fn confirm_or_perform(&mut self, action: PendingAction, ctx: &egui::Context) {
        if self.project_dirty() {
            self.confirmation = Some(action);
        } else {
            self.perform(action, ctx);
        }
    }

    fn choose(&mut self, kind: PickerKind) {
        self.picker = Some(kind);
    }

    fn validate(&mut self, ctx: &egui::Context) {
        if let Some(mut document) = self.document.clone() {
            self.start(ctx, move || {
                let result = document
                    .validate()
                    .map(|()| tr("Project and media checks passed").into());
                (Some(document), result)
            });
        }
    }

    fn open_publications(&mut self) {
        let Some(document) = &self.document else {
            return;
        };
        match PublicationCenter::open(document.path()) {
            Ok(center) => self.publications = Some(center),
            Err(error) => self.status = Some(Err(error)),
        }
    }

    fn show_picker(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        let Some(kind) = self.picker.take() else {
            return;
        };
        let directory = self
            .document
            .as_ref()
            .and_then(|document| document.path().parent())
            .map(Path::to_owned)
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
        let paths = file_picker::pick_files(&kind, &directory, frame);
        let Some(path) = paths.first().cloned() else {
            return;
        };
        match kind {
            PickerKind::ImportPreset => match venom::project_file::load_preset(&path) {
                Ok(preset) => self.edit_preset(venom::producer::PresetEdit::Import(preset)),
                Err(error) => self.status = Some(Err(error)),
            },
            PickerKind::ExportPreset(name) => {
                if let Some(preset) = self.document.as_ref().and_then(|doc| {
                    doc.project()
                        .calibration_presets
                        .iter()
                        .find(|p| p.name == name)
                }) {
                    self.status = Some(
                        venom::project_file::export_preset(&path, preset)
                            .map(|_| {
                                venom::localization::message(
                                    "Calibration preset exported to {path}",
                                    &[("path", &path.display())],
                                )
                            })
                            .map_err(|e| {
                                if e.kind() == io::ErrorKind::AlreadyExists {
                                    io::Error::new(
                                        e.kind(),
                                        tr("Choose a new file name to export this preset"),
                                    )
                                } else {
                                    e
                                }
                            }),
                    );
                }
            }
            PickerKind::NewProject => self.confirm_or_perform(PendingAction::Create(path), ctx),
            PickerKind::OpenProject => self.confirm_or_perform(PendingAction::Open(path), ctx),
            PickerKind::Import | PickerKind::ImportModel => {
                self.importing_model = matches!(kind, PickerKind::ImportModel);
                self.start_media_import(paths, ctx);
            }
            PickerKind::Relink(id) => self.edit_media(ctx, move |document| {
                document.relink(&id, &path)?;
                Ok(tr("Media relinked. Save to keep the change.").into())
            }),
            PickerKind::Replace(id) => self.edit_media(ctx, move |document| {
                document.replace_asset(&id, &path)?;
                Ok(tr("Media replaced in every referencing cue").into())
            }),
        }
    }

    fn edit_media(
        &mut self,
        ctx: &egui::Context,
        edit: impl FnOnce(&mut Document) -> io::Result<String> + Send + 'static,
    ) {
        if let Some(mut document) = self.document.clone() {
            self.start(ctx, move || {
                let result = edit(&mut document);
                (Some(document), result)
            });
        }
    }

    fn show_confirmation(&mut self, ctx: &egui::Context) {
        let Some(action) = self.confirmation.take() else {
            return;
        };
        let choice = ConfirmDialog::new(
            "unsaved_changes",
            tr("Unsaved changes"),
            tr("Save the current project before leaving?"),
        )
        .primary(tr("Save"))
        .secondary(tr("Discard"))
        .cancel(tr("Cancel"))
        .show(ctx);
        match choice {
            Some(ConfirmAction::Primary) => {
                self.after_save = Some(action);
                self.save(ctx);
            }
            Some(ConfirmAction::Secondary) => {
                self.recovery.discard();
                self.perform(action, ctx)
            }
            Some(ConfirmAction::Cancelled | ConfirmAction::Dismissed) => {}
            None => self.confirmation = Some(action),
        }
    }

    fn show_ribbon(&mut self, ui: &mut egui::Ui, workspace: egui::Id) {
        use egui::{Key, Modifiers};
        let ctx = ui.ctx().clone();
        let enabled = self.job.is_none() && !self.dialog_open(&ctx);
        let selected = self
            .timeline_view
            .selected()
            .and_then(|id| self.document.as_ref()?.project().cue(id));
        let dirty = self.project_dirty();
        let clicked = self.ribbon.draw(
            ui,
            self.document.as_ref(),
            self.position,
            selected,
            self.timeline_view.selected_ids().len(),
            (enabled, dirty, &self.live),
        );
        let text_editing = ctx.text_edit_focused();
        let shortcut = if enabled {
            ctx.input_mut(|input| {
                if input.consume_key(Modifiers::COMMAND, Key::N) {
                    Some(RibbonCommand::New)
                } else if input.consume_key(Modifiers::COMMAND, Key::O) {
                    Some(RibbonCommand::Open)
                } else if input.consume_key(Modifiers::COMMAND, Key::S) && self.project_dirty() {
                    Some(RibbonCommand::Save)
                } else if !text_editing
                    && input.consume_key(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::Z)
                {
                    Some(RibbonCommand::Redo)
                } else if !text_editing && input.consume_key(Modifiers::COMMAND, Key::Z) {
                    Some(RibbonCommand::Undo)
                } else if !text_editing && input.consume_key(Modifiers::COMMAND, Key::Y) {
                    Some(RibbonCommand::Redo)
                } else {
                    None
                }
            })
        } else {
            None
        };

        if let Some(command) = clicked.or(shortcut) {
            match command {
                RibbonCommand::Home => self.confirm_or_perform(PendingAction::Home, &ctx),
                RibbonCommand::Settings => {
                    self.clipboard_target = None;
                    self.settings = Some(SettingsDialog::default());
                }
                RibbonCommand::New => self.choose(PickerKind::NewProject),
                RibbonCommand::Open => self.choose(PickerKind::OpenProject),
                RibbonCommand::Save => self.save(&ctx),
                RibbonCommand::Validate => self.validate(&ctx),
                RibbonCommand::Publish => self.open_publications(),
                RibbonCommand::Import => self.choose(PickerKind::Import),
                RibbonCommand::First => self.preview_command(PlaybackCommand::Seek(0)),
                RibbonCommand::Previous => self
                    .preview_command(PlaybackCommand::Seek(self.position.frame.saturating_sub(1))),
                RibbonCommand::Next => self
                    .preview_command(PlaybackCommand::Seek(self.position.frame.saturating_add(1))),
                RibbonCommand::Last => {
                    if let Some(document) = &self.document {
                        self.preview_command(PlaybackCommand::Seek(
                            document.project().duration_frames().saturating_sub(1),
                        ));
                    }
                }
                RibbonCommand::Split => {
                    if let Some(id) = self.timeline_view.selected() {
                        self.apply_cue_edit(
                            &ctx,
                            CueEdit::split(id, self.position.frame),
                            self.position.frame,
                        );
                    }
                }
                RibbonCommand::AddTrack => {
                    self.run_timeline_command(&ctx, TimelineCommand::AddTrack);
                }
                RibbonCommand::DeleteCue => {
                    self.run_timeline_command(
                        &ctx,
                        TimelineCommand::Batch {
                            edit: venom::producer::CueBatch::Delete {
                                ids: self.timeline_view.selected_ids().to_vec(),
                                close_gap: false,
                            },
                            seek: None,
                        },
                    );
                }
                RibbonCommand::Undo | RibbonCommand::Redo => {
                    self.history_step(if matches!(command, RibbonCommand::Undo) {
                        venom::producer::HistoryDirection::Undo
                    } else {
                        venom::producer::HistoryDirection::Redo
                    });
                }
                RibbonCommand::History => self.history_open = !self.history_open,
                RibbonCommand::LivePlayback => {
                    if let Some(doc) = &self.document {
                        self.console.reset_message();
                        self.live
                            .start(doc, self.stage.unsaved_routing(doc.project()));
                    }
                    ctx.request_repaint();
                }
                RibbonCommand::LiveResume => self.live.command(PlaybackCommand::Play),
                RibbonCommand::LivePause => self.live.command(PlaybackCommand::Pause),
                RibbonCommand::LiveStop => self.live.stop(),
                RibbonCommand::LiveGo => self.live.command(PlaybackCommand::Go),
                RibbonCommand::LiveSettings => self.live.open = !self.live.open,
                RibbonCommand::Go => {
                    self.preview_command(PlaybackCommand::Go);
                }
                RibbonCommand::Play => {
                    self.preview_command(PlaybackCommand::Play);
                }
                RibbonCommand::Pause => self.preview_command(PlaybackCommand::Pause),
                RibbonCommand::Stop => self.preview_command(PlaybackCommand::Stop),
                RibbonCommand::MediaPanel => {
                    self.ribbon.show_media = self.stage.expanded || !self.ribbon.show_media;
                    self.stage.expanded = false;
                }
                RibbonCommand::InspectorPanel => {
                    self.ribbon.show_inspector = self.stage.expanded || !self.ribbon.show_inspector;
                    self.stage.expanded = false;
                }
                RibbonCommand::TimelinePanel => {
                    self.ribbon.show_timeline = self.stage.expanded || !self.ribbon.show_timeline;
                    self.stage.expanded = false;
                }
                RibbonCommand::StageScene => self.stage.show_scene(),
                RibbonCommand::ResetLayout => {
                    self.stage.expanded = false;
                    self.ribbon.show_media = true;
                    self.ribbon.show_inspector = true;
                    self.ribbon.show_timeline = true;
                    self.timeline_dock.reset();
                    ctx.data_mut(|data| {
                        for panel in ["media", "inspector"] {
                            data.remove::<egui::containers::panel::PanelState>(
                                workspace.with_salt(egui::IdSalt::new(panel)),
                            );
                        }
                    });
                }
            }
        }
    }

    fn apply_cue_edit(&mut self, ctx: &egui::Context, edit: CueEdit, frame: u64) {
        if self.job.is_some() {
            return;
        }
        let Some(document) = &self.document else {
            return;
        };
        if let Err(error) = edit.propose(document.project()) {
            self.status = Some(Err(error));
            return;
        }
        self.preview_command(PlaybackCommand::Pause);
        let pending = (edit.selection_after().to_owned(), frame);
        self.edit_media(ctx, move |document| {
            let changed = document.edit_cue(&edit)?;
            Ok(if changed {
                match edit.action {
                    venom::producer::CueAction::Duplicate { .. } => tr("Cue duplicated"),
                    venom::producer::CueAction::Split { .. } => tr("Cue split"),
                    _ => tr("Cue updated"),
                }
            } else {
                tr("Cue unchanged")
            }
            .into())
        });
        if self.job.is_some() {
            self.after_cue_edit = Some(pending);
        }
    }

    fn preview_command(&mut self, command: PlaybackCommand) {
        if let Some(document) = &self.document {
            self.transport.apply(document.project(), command);
            self.position = self.transport.snapshot(document.project());
        }
    }

    fn place_media(&mut self, ctx: &egui::Context, drop: MediaDrop) {
        if self.job.is_some() {
            return;
        }
        self.preview_command(PlaybackCommand::Pause);
        let cue_id = uuid::Uuid::new_v4().to_string();
        let pending = (cue_id.clone(), drop.frame);
        self.edit_media(ctx, move |document| {
            document.place_media(&drop.id, drop.track.as_deref(), drop.frame, cue_id)?;
            Ok(tr("Cue added").into())
        });
        if self.job.is_some() {
            self.ribbon.show_timeline = true;
            self.after_cue_edit = Some(pending);
        }
    }

    /// True when any modal or native picker is active.
    ///
    /// `top_modal_layer` is retained by egui across frames, so dialogs owned by
    /// child panels (media folders, inspector confirmations, timeline renames)
    /// are covered even though the app does not keep a separate flag for them.
    fn dialog_open(&self, ctx: &egui::Context) -> bool {
        self.confirmation.is_some()
            || self.live.open
            || self.history_open
            || self.settings.is_some()
            || self.publications.is_some()
            || self.picker.is_some()
            || ctx.memory(|memory| memory.top_modal_layer().is_some())
    }
}

impl eframe::App for ProducerApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        #[cfg(target_os = "linux")]
        // eframe maps the window after the first paint. X11 can ignore maximization before mapping.
        match ctx.cumulative_frame_nr() {
            0 => ctx.request_repaint(),
            1 => ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true)),
            _ => {}
        }
        self.finish_job(&ctx);
        self.finish_save_job(&ctx);
        self.finish_media_import(&ctx);
        if let Some(document) = &self.document {
            self.position = self.transport.snapshot(document.project());
        }
        if !self.allow_close && ctx.input(|input| input.viewport().close_requested()) {
            if let Some(import) = &self.media_import {
                import.cancel();
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            } else if self.job.is_some() || self.save_job.is_some() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            } else if self.project_dirty() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.picker = None;
                self.settings = None;
                self.live.open = false;
                self.history_open = false;
                self.confirmation = Some(PendingAction::Close);
            }
        }

        let workspace = ui.scope_id();
        self.live.tick(&ctx);

        egui::Panel::top("ribbon")
            .frame(theme::panel(theme::BAR, 16, 7))
            .show(ui, |ui| self.show_ribbon(ui, workspace));
        self.show_status(ui);
        let timeline_enabled = self.job.is_none() && !self.dialog_open(&ctx);
        if self.document.is_some()
            && !self.dialog_open(&ctx)
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F11))
        {
            self.stage.expanded = !self.stage.expanded;
        }
        if !self.stage.expanded
            && self.ribbon.show_timeline
            && let Some(document) = &self.document
        {
            let selection_before = self.timeline_view.selected_ids().to_vec();
            let interaction = self.timeline_dock.show(ui, |ui| {
                ui.add_enabled_ui(timeline_enabled, |ui| {
                    self.timeline_view
                        .draw(ui, document.project(), self.position.frame)
                })
                .inner
            });
            if let Some(target) = interaction.selection {
                self.select(target, SelectionOrigin::Timeline);
            } else if selection_before != self.timeline_view.selected_ids() {
                let ids = self.timeline_view.selected_ids().to_vec();
                self.sync_cue_selection(&ids, SelectionOrigin::Timeline);
            }
            if interaction.started_drag {
                self.preview_command(PlaybackCommand::Pause);
            }
            if let Some(frame) = interaction.seek {
                self.preview_command(PlaybackCommand::Seek(frame));
            }
            if let Some((edit, frame)) = interaction.edit {
                self.apply_cue_edit(&ctx, edit, frame);
            }
            if let Some(drop) = interaction.media_drop {
                self.place_media(&ctx, drop);
            }
            if let Some(command) = interaction.command {
                self.run_timeline_command(&ctx, command);
            }
            if let Some(error) = interaction.error {
                self.status = Some(Err(io::Error::new(io::ErrorKind::InvalidInput, error)));
            }
        }
        self.stage_side_panels(ui);
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::BACKGROUND).inner_margin(12))
            .show(ui, |ui| self.draw_stage(ui, frame));
        self.show_playback_panels(&ctx);
        self.show_picker(&ctx, frame);
        self.show_confirmation(&ctx);
        if let Some(settings) = &mut self.settings {
            if settings.show(&ctx, self.document.as_mut()) {
                self.settings = None;
            }
        } else if let Some(publications) = &mut self.publications {
            let close = publications.show(&ctx, self.document.as_ref());
            if let Some((revision, boundary)) = publications.deploy.take()
                && let Some(doc) = &self.document
            {
                self.live.deploy(doc, revision, boundary);
                self.publications = None;
            } else if close {
                self.publications = None;
            }
        } else {
            self.handle_clipboard(&ctx);
        }
        self.preview_sound.sync(
            &ctx,
            self.document.as_ref(),
            &self.transport,
            self.timeline_view.solo(),
        );
        self.show_history(&ctx);
        self.protect_draft(&ctx);
        if self.position.state == PlaybackState::Playing {
            ctx.request_repaint_after(std::time::Duration::from_millis(8));
        }
    }
}
