use std::io;

use eframe::egui;
use venom::localization::{Language, set_language, tr};

use super::{PendingAction, PickerKind, ProducerApp, RecentProjects};
use crate::home::HomeAction;

impl ProducerApp {
    pub(super) fn load_preferences() -> (RecentProjects, Option<io::Result<String>>) {
        let language = Language::load();
        set_language(
            language
                .as_ref()
                .copied()
                .unwrap_or_else(|_| Language::system_default()),
        );
        let history = RecentProjects::load();
        let status = match (&language, &history) {
            (Err(error), _) => Some(Err(io::Error::other(format!(
                "{} {error}",
                tr("Could not load the language preference.")
            )))),
            (_, Err(error)) => Some(Err(io::Error::other(format!(
                "{} {error}",
                tr("Could not load recent projects.")
            )))),
            _ => None,
        };
        (history.unwrap_or_default(), status)
    }

    pub(super) fn welcome(&mut self, ui: &mut egui::Ui) {
        let enabled = self.job.is_none() && !self.dialog_open(ui.ctx());
        match HomeAction::draw(ui, self.recent.entries(), enabled) {
            Some(HomeAction::New) => self.choose(PickerKind::NewProject),
            Some(HomeAction::Browse) => self.choose(PickerKind::OpenProject),
            Some(HomeAction::Open(path)) => {
                self.confirm_or_perform(PendingAction::Open(path), ui.ctx())
            }
            Some(HomeAction::Remove(path)) => {
                if let Err(error) = self.recent.remove(&path) {
                    let label = venom::localization::tr("Could not save recent projects.");
                    self.status = Some(Err(io::Error::other(format!("{label} {error}"))));
                }
            }
            None => {}
        }
    }
}
