use std::{
    io,
    path::{Path, PathBuf},
};

use eframe::egui::{self, FontId, RichText};
use venom::{
    asset_manager::{AssetPublisher, ProjectAssetStore, PublicationIndex},
    localization::{message, tr},
    model::AssetManifest,
    producer::Document,
    project_file,
};

use crate::{
    dialog::{BaseDialog, ConfirmAction, ConfirmDialog},
    theme,
};

mod chrome;
mod format;
mod table;

pub(super) const KEEP_VERSIONS: usize = 10;

pub(super) enum Action {
    Publish,
    Activate(u64),
    Verify(u64),
    VerifyAll,
    SaveLabel(u64),
    Delete(u64),
    Prune,
}

pub struct PublicationCenter {
    pub deploy: Option<(u64, bool)>,
    sending: Option<std::thread::JoinHandle<io::Result<String>>>,
    archiving: Option<std::thread::JoinHandle<io::Result<PathBuf>>>,
    project_path: PathBuf,
    publisher: AssetPublisher,
    index: PublicationIndex,
    selected: Option<u64>,
    label: String,
    confirm_delete: Option<u64>,
    confirm_prune: bool,
    error: Option<String>,
    notice: Option<String>,
}

impl PublicationCenter {
    pub fn open(project_path: &Path) -> io::Result<Self> {
        let publisher = AssetPublisher::new(project_path)?;
        let index = publisher.index()?;
        let selected = index.active;
        let label = selected
            .and_then(|revision| index.get(revision))
            .and_then(|publication| publication.label.clone())
            .unwrap_or_default();
        Ok(Self {
            deploy: None,
            sending: None,
            archiving: None,
            project_path: std::path::absolute(project_path)?,
            publisher,
            index,
            selected,
            label,
            confirm_delete: None,
            confirm_prune: false,
            error: None,
            notice: None,
        })
    }

    fn delivery(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, document: Option<&Document>) {
        if let Some(worker) = &self.archiving {
            ui.label(tr("Exporting project archive…"));
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
            if worker.is_finished() {
                match self
                    .archiving
                    .take()
                    .unwrap()
                    .join()
                    .unwrap_or_else(|_| Err(io::Error::other(tr("File operation interrupted"))))
                {
                    Ok(path) => {
                        self.notice = Some(message(
                            "Archive saved to {path}",
                            &[("path", &path.display())],
                        ))
                    }
                    Err(e) => self.error = Some(e.to_string()),
                }
            }
        } else if let Some(doc) = document
            && ui
                .button(tr("Archive draft and selected version…"))
                .clicked()
            && let Some(parent) = rfd::FileDialog::new().pick_folder()
        {
            self.error = None;
            self.notice = None;
            let revision = self.selected;
            let doc = doc.clone();
            self.archiving = Some(std::thread::spawn(move || {
                venom::asset_manager::archive_project(doc.project(), doc.path(), &parent, revision)
            }));
        }
        if let Some(worker) = &self.sending {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
            ui.label(tr("Preparing deployment…"));
            if worker.is_finished() {
                match self
                    .sending
                    .take()
                    .unwrap()
                    .join()
                    .unwrap_or_else(|_| Err(io::Error::other(tr("File operation interrupted"))))
                {
                    Ok(result) => self.notice = Some(result),
                    Err(e) => self.error = Some(e.to_string()),
                }
            }
        } else if let (Some(revision), Some(doc), Ok(devices)) =
            (self.selected, document, crate::local_show::Devices::load())
            && devices.has_target()
        {
            let target = devices.target();
            if ui
                .button(message(
                    "Deploy and play on {target}",
                    &[("target", &target)],
                ))
                .clicked()
            {
                let doc = doc.clone();
                self.error = None;
                self.notice = None;
                self.sending = Some(std::thread::spawn(move || {
                    devices
                        .deploy_version(doc, revision)
                        .map(|r| format!("{target} · {r}"))
                }));
            }
        }
        if let Some(revision) = self.selected {
            ui.horizontal_wrapped(|ui| {
                if ui.button(tr("Deploy and play")).clicked() {
                    self.deploy = Some((revision, false))
                }
                if let Ok(Some(show)) = crate::local_show::LocalShow::connect() {
                    if ui.button(tr("Switch after loop")).clicked() {
                        self.deploy = Some((revision, true))
                    }
                    ui.label(format!(
                        "{} · {} · v{}",
                        tr("On air"),
                        show.name,
                        show.revision
                    ));
                }
            });
        }
    }
    /// Returns true when the dialog should close.
    pub fn show(&mut self, ctx: &egui::Context, document: Option<&Document>) -> bool {
        let width = (ctx.content_rect().width() - 96.0).clamp(520.0, 720.0);
        let modal = BaseDialog::new(
            egui::Id::unique("publication-center"),
            tr("Publication center"),
        )
        .subtitle(tr(
            "Versions store references only. Media is never copied, so a version is usually under 100 KB.",
        ))
        .width(width)
        .closable(self.confirm_delete.is_none() && !self.confirm_prune)
        .show(ctx, |ui| {
            let mut action = None;
            ui.add_space(6.0);
            self.current_bar(ui, document, &mut action);
            ui.add_space(6.0);
            self.version_header(ui);
            self.table(ui);
            ui.add_space(6.0);
            self.actions(ui, &mut action);
            self.delivery(ui,ctx,document);
            if let Some(error) = &self.error {
                ui.label(
                    RichText::new(error)
                        .font(FontId::proportional(11.5))
                        .color(theme::ERROR),
                );
            }
            if let Some(notice) = &self.notice {
                ui.label(
                    RichText::new(notice)
                        .font(FontId::proportional(11.5))
                        .color(theme::GOOD),
                );
            }
            action
        });
        let dismissed = modal.closed;
        let action = modal.inner;
        let close = dismissed;
        if let Some(action) = action {
            self.perform(action, document);
        }
        let mut confirmed = None;
        if self.confirm_prune {
            let choice = ConfirmDialog::new(
                "publication-prune",
                tr("Clean old versions"),
                message(
                    "Keep the newest {count} versions, the broadcast version and labeled versions?",
                    &[("count", &KEEP_VERSIONS)],
                ),
            )
            .primary(tr("Clean"))
            .cancel(tr("Cancel"))
            .show(ctx);
            match choice {
                Some(ConfirmAction::Primary) => {
                    self.confirm_prune = false;
                    confirmed = Some(Action::Prune);
                }
                Some(ConfirmAction::Cancelled | ConfirmAction::Dismissed) => {
                    self.confirm_prune = false;
                }
                Some(ConfirmAction::Secondary) | None => {}
            }
        }
        if let Some(revision) = self.confirm_delete {
            let choice = ConfirmDialog::new(
                ("publication-delete", revision),
                tr("Delete version"),
                message(
                    "Delete revision {revision}? Media is not deleted.",
                    &[("revision", &revision)],
                ),
            )
            .primary(tr("Delete"))
            .cancel(tr("Cancel"))
            .danger()
            .show(ctx);
            match choice {
                Some(ConfirmAction::Primary) => {
                    self.confirm_delete = None;
                    confirmed = Some(Action::Delete(revision));
                }
                Some(ConfirmAction::Cancelled | ConfirmAction::Dismissed) => {
                    self.confirm_delete = None;
                }
                Some(ConfirmAction::Secondary) | None => {}
            }
        }
        if let Some(action) = confirmed {
            self.perform(action, document);
        }
        close
    }

    fn perform(&mut self, action: Action, document: Option<&Document>) {
        self.error = None;
        self.notice = None;
        match action {
            Action::Publish => {
                let Some(document) = document else {
                    self.error = Some(tr("Open a project before publishing.").into());
                    return;
                };
                match self.publisher.publish_project(document.project()) {
                    Ok(publication) => {
                        self.selected = Some(publication.revision);
                        self.label = String::new();
                        self.reload();
                        self.notice = Some(message(
                            "Published revision {revision}",
                            &[("revision", &publication.revision)],
                        ));
                    }
                    Err(error) => {
                        self.error =
                            Some(message("Publication failed: {error}", &[("error", &error)]));
                    }
                }
            }
            Action::Activate(revision) => match self.publisher.activate(revision) {
                Ok(_) => {
                    self.reload();
                    self.notice = Some(message(
                        "Switched to revision {revision}",
                        &[("revision", &revision)],
                    ));
                }
                Err(error) => {
                    self.error = Some(message(
                        "Could not switch version: {error}",
                        &[("error", &error)],
                    ));
                }
            },
            Action::SaveLabel(revision) => {
                let label = self.label.trim();
                match self
                    .publisher
                    .set_label(revision, (!label.is_empty()).then(|| label.to_owned()))
                {
                    Ok(publication) => {
                        self.label = publication.label.unwrap_or_default();
                        self.reload();
                        self.notice = Some(tr("Label saved").into());
                    }
                    Err(error) => {
                        self.error = Some(message(
                            "Could not save the label: {error}",
                            &[("error", &error)],
                        ));
                    }
                }
            }
            Action::Delete(revision) => match self.publisher.delete(revision) {
                Ok(()) => {
                    self.confirm_delete = None;
                    self.selected = self.index.active;
                    self.label = String::new();
                    self.reload();
                    if let Some(selected) = self.selected
                        && let Some(publication) = self.index.get(selected)
                    {
                        self.label = publication.label.clone().unwrap_or_default();
                    }
                    self.notice = Some(message(
                        "Deleted revision {revision}",
                        &[("revision", &revision)],
                    ));
                }
                Err(error) => {
                    self.error = Some(message(
                        "Could not delete the version: {error}",
                        &[("error", &error)],
                    ));
                }
            },
            Action::Prune => match self.publisher.prune(KEEP_VERSIONS) {
                Ok(deleted) => {
                    self.confirm_prune = false;
                    self.reload();
                    self.notice = Some(message(
                        "Removed {count} old version(s)",
                        &[("count", &deleted.len())],
                    ));
                }
                Err(error) => {
                    self.error = Some(message(
                        "Could not clean old versions: {error}",
                        &[("error", &error)],
                    ));
                }
            },
            Action::Verify(revision) => match self.verify(revision) {
                Ok(0) => {
                    self.notice = Some(tr("All referenced media files are available").into());
                }
                Ok(missing) => {
                    self.error = Some(message(
                        "Missing media files: {count}",
                        &[("count", &missing)],
                    ));
                }
                Err(error) => {
                    self.error = Some(message(
                        "Could not check the media: {error}",
                        &[("error", &error)],
                    ));
                }
            },
            Action::VerifyAll => {
                let mut missing = 0;
                let mut failed = None;
                for publication in &self.index.publications {
                    match self.verify(publication.revision) {
                        Ok(count) => missing += count,
                        Err(error) => {
                            failed = Some(error);
                            break;
                        }
                    }
                }
                if let Some(error) = failed {
                    self.error = Some(message(
                        "Could not check the media: {error}",
                        &[("error", &error)],
                    ));
                } else if missing == 0 {
                    self.notice = Some(tr("All referenced media files are available").into());
                } else {
                    self.error = Some(message(
                        "Missing media files: {count}",
                        &[("count", &missing)],
                    ));
                }
            }
        }
    }

    fn reload(&mut self) {
        match self.publisher.index() {
            Ok(index) => {
                self.index = index;
                if self
                    .selected
                    .is_some_and(|revision| self.index.get(revision).is_none())
                {
                    self.selected = self.index.active;
                }
            }
            Err(error) => {
                self.error = Some(message(
                    "Could not read publications: {error}",
                    &[("error", &error)],
                ));
            }
        }
    }

    fn verify(&self, revision: u64) -> io::Result<usize> {
        let path = self
            .publisher
            .revision_directory(revision)
            .join("manifest.json");
        let bytes = std::fs::read(&path)?;
        let manifest: AssetManifest = serde_json::from_slice(&bytes)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        let store = ProjectAssetStore::new(&self.project_path)?;
        let project = project_file::load(&self.project_path).ok();
        let mut missing = 0;
        for asset in &manifest.assets {
            let path = project
                .as_ref()
                .and_then(|project| {
                    project.asset(&asset.asset_id).map(|project_asset| {
                        project_file::asset_path(&self.project_path, project_asset)
                    })
                })
                .filter(|path| path.is_file())
                .map(Ok)
                .unwrap_or_else(|| store.object_path(&asset.content))?;
            let available = path.metadata().is_ok_and(|metadata| metadata.is_file())
                && asset.size_bytes.is_none_or(|size| {
                    path.metadata().is_ok_and(|metadata| metadata.len() == size)
                });
            if !available {
                missing += 1;
            }
        }
        Ok(missing)
    }
}
