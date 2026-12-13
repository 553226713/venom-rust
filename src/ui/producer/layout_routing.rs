use std::{
    io,
    path::PathBuf,
    time::{Duration, Instant},
};
use venom::localization::tr;

use eframe::egui;
use venom::model::Project;

use crate::{
    binding_save::BindingSave,
    output_routing::{
        self, Bindings, LOCAL_RUNNER_ID, Target,
        display::{self, Display},
        layout,
    },
    theme,
};

#[derive(Default)]
pub struct LayoutRouting {
    path: Option<Result<PathBuf, String>>,
    project_id: String,
    saved: Bindings,
    draft: Bindings,
    displays: Vec<Display>,
    refresh_at: Option<Instant>,
    read_error: Option<String>,
    display_error: Option<String>,
}

impl LayoutRouting {
    pub fn unsaved(&self, project: &Project) -> bool {
        self.project_id == project.id
            && project
                .stage
                .outputs
                .iter()
                .any(|output| self.draft.get(&output.id) != self.saved.get(&output.id))
    }

    pub fn update(&mut self, project: &Project, x11: bool) {
        let path =
            layout::config_path(&project.id, LOCAL_RUNNER_ID).map_err(|error| error.to_string());
        if self.project_id != project.id || self.path.as_ref() != Some(&path) {
            self.project_id.clone_from(&project.id);
            self.read_error = None;
            self.saved.clear();
            match path
                .as_ref()
                .map_err(Clone::clone)
                .and_then(|path| layout::read(path).map_err(|error| error.to_string()))
            {
                Ok(saved) => self.saved = saved,
                Err(error) => self.read_error = Some(error),
            }
            self.draft = self.saved.clone();
            self.path = Some(path);
            self.refresh_at = None;
        }
        if x11
            && self
                .refresh_at
                .is_none_or(|at| at.elapsed() >= Duration::from_secs(2))
        {
            self.refresh();
        }
    }

    pub fn show_errors(&self, ui: &mut egui::Ui) {
        if let Some(error) = self.display_error.as_ref().or(self.read_error.as_ref()) {
            ui.colored_label(theme::ERROR, error);
        }
    }

    pub fn binding(&self, id: &str) -> Option<Target> {
        self.draft.get(id).cloned()
    }

    pub fn choose_target(&self, ui: &mut egui::Ui, id: &str, target: &mut Option<Target>) {
        ui.horizontal(|ui| {
            ui.label(tr("Send to"));
            output_routing::choose(ui, id, &self.displays, target);
        });
        if let Some(Target::Fullscreen(name)) = target
            && !self.displays.iter().any(|display| &display.name == name)
        {
            ui.colored_label(theme::WARNING, tr("Display unavailable"));
        }
    }

    pub fn set_binding(&mut self, id: String, target: Option<Target>) {
        if self.draft.get(&id) == target.as_ref() {
            return;
        }
        if let Some(target) = target {
            self.draft.insert(id, target);
        } else {
            self.draft.remove(&id);
        }
    }

    pub fn display(&self, id: &str) -> Option<&Display> {
        let Target::Fullscreen(name) = self.draft.get(id)? else {
            return None;
        };
        self.displays.iter().find(|d| &d.name == name)
    }
    pub fn prepare_save(&mut self, project: &Project) -> io::Result<Option<BindingSave>> {
        if !self.unsaved(project) {
            return Ok(None);
        }
        if self.refresh_at.is_some() {
            self.refresh();
        }
        let mut bindings = self.saved.clone();
        for output in &project.stage.outputs {
            match self.draft.get(&output.id) {
                Some(target) => {
                    bindings.insert(output.id.clone(), target.clone());
                }
                None => {
                    bindings.remove(&output.id);
                }
            }
        }
        output_routing::validate(&project.stage, &bindings, &self.displays)
            .map_err(io::Error::other)?;
        let path = self
            .path
            .as_ref()
            .unwrap()
            .as_ref()
            .map_err(|error| io::Error::other(error.clone()))?;
        Ok(Some(BindingSave {
            path: path.clone(),
            bindings,
        }))
    }

    pub fn saved(&mut self, save: BindingSave) {
        self.saved = save.bindings;
        self.read_error = None;
    }

    fn refresh(&mut self) {
        self.refresh_at = Some(Instant::now());
        match display::query() {
            Ok(displays) => {
                self.displays = displays;
                self.display_error = None;
            }
            Err(error) => {
                self.displays.clear();
                self.display_error = Some(venom::localization::message(
                    "Could not read X11 displays: {error}",
                    &[("error", &error)],
                ));
            }
        }
    }
}
