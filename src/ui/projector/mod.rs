mod output_window;

use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
use venom::localization::tr;

use eframe::egui::{self, Color32};
use venom::{model::Program, runner::ClusterScene};

use crate::output_routing::{
    self, Bindings, Target,
    display::{self, Display},
    layout,
};
use output_window::OutputWindow;

#[derive(Default)]
pub struct Projectors {
    configuration: Option<Result<PathBuf, String>>,
    bindings: Bindings,
    windows: BTreeMap<String, OutputWindow>,
    displays: Vec<Display>,
    refresh_at: Option<Instant>,
    feedback: Option<Result<String, String>>,
    screen_error: Option<String>,
}

impl Projectors {
    pub fn update(&mut self, frame: &eframe::Frame, runner: &str, program: &Program) {
        let configuration =
            layout::config_path(&program.project_id, runner).map_err(|error| error.to_string());
        if self.configuration.as_ref() != Some(&configuration) {
            self.windows.clear();
            self.configuration = Some(configuration);
            self.reload();
        }
        let x11 = display::is_x11(frame);
        if x11
            && self
                .refresh_at
                .is_none_or(|at| at.elapsed() >= Duration::from_secs(1))
        {
            self.refresh_displays();
        }
        let mut unavailable = false;
        self.windows.retain(|output, window| {
            let available = program
                .stage
                .outputs
                .iter()
                .any(|entry| &entry.id == output)
                && match self.bindings.get(output) {
                    Some(Target::Fullscreen(name)) => {
                        self.displays.iter().any(|display| &display.name == name)
                    }
                    Some(Target::Windowed) => true,
                    None => false,
                };
            unavailable |= !available;
            available && !window.closed()
        });
        if unavailable {
            self.feedback = Some(Err(tr("An output closed because its display is unavailable. Reopen outputs after reconnecting it.").into()));
        }
    }

    pub fn error(&self) -> Option<&str> {
        self.feedback
            .as_ref()
            .and_then(|feedback| feedback.as_ref().err())
            .or(self.screen_error.as_ref())
            .map(String::as_str)
    }

    pub fn controls(&mut self, ui: &mut egui::Ui, frame: &eframe::Frame, program: &Program) {
        if program.stage.outputs.is_empty() {
            return;
        }
        let x11 = display::is_x11(frame);
        if let Some(Err(error)) = &self.feedback {
            ui.colored_label(Color32::LIGHT_RED, error);
        }
        egui::CollapsingHeader::new("Outputs").show(ui, |ui| {
            if !x11 {
                ui.weak(tr("Use a virtual screen and press F11 on the desired display. Named binding is available in X11."));
            }
            if let Some(error) = &self.screen_error {
                ui.colored_label(Color32::LIGHT_RED, error);
            }
            ui.add_enabled_ui(self.windows.is_empty(), |ui| {
                for output in &program.stage.outputs {
                    let mut target = self.bindings.get(&output.id).cloned();
                    ui.horizontal(|ui| {
                        ui.label(format!(
                            "{} · {} × {}",
                            output.display_name(), output.width, output.height
                        ));
                        output_routing::choose(ui, &output.id, &self.displays, &mut target);
                    });
                    match target {
                        Some(target) => {
                            self.bindings.insert(output.id.clone(), target);
                        }
                        None => {
                            self.bindings.remove(&output.id);
                        }
                    }
                }
            });
            ui.horizontal(|ui| {
                if self.windows.is_empty() {
                    if ui.button(tr("Open outputs")).clicked() {
                        self.open(program);
                    }
                } else if ui.button(tr("Close outputs")).clicked() {
                    self.windows.clear();
                }
                if ui.button(tr("Save bindings")).clicked() {
                    self.feedback = Some(self.validate(program).and_then(|()| {
                        let path = self
                            .configuration
                            .as_ref()
                            .unwrap()
                            .as_ref()
                            .map_err(Clone::clone)?;
                        layout::save(path, &self.bindings).map_err(|error| error.to_string())?;
                        Ok(tr("Output bindings saved for this programme and Runner").into())
                    }));
                }
                if x11 && ui.button(tr("Refresh displays")).clicked() {
                    self.refresh_displays();
                }
            });
            if let Some(Ok(message)) = &self.feedback {
                ui.weak(message);
            }
        });
    }

    pub fn present(&self, ctx: &egui::Context, scene: &ClusterScene) {
        if self.windows.is_empty() {
            return;
        }
        let scene = Arc::new(scene.clone());
        let mut windowed = 0;
        for output in &scene.program.stage.outputs {
            if let Some(window) = self.windows.get(&output.id) {
                let monitor = match self.bindings.get(&output.id).unwrap() {
                    Target::Windowed => None,
                    Target::Fullscreen(name) => {
                        self.displays.iter().find(|display| &display.name == name)
                    }
                };
                window.show(ctx, &scene, output, monitor, windowed);
                windowed += usize::from(monitor.is_none());
            }
        }
    }

    fn validate(&self, program: &Program) -> Result<(), String> {
        output_routing::validate(&program.stage, &self.bindings, &self.displays)
    }

    pub fn open_saved(&mut self, program: &Program) {
        if !self.windows.is_empty() {
            return;
        }
        self.reload();
        if program
            .stage
            .outputs
            .iter()
            .any(|output| self.bindings.contains_key(&output.id))
        {
            self.open(program);
        }
    }

    fn reload(&mut self) {
        self.bindings.clear();
        self.feedback = None;
        if let Some(configuration) = &self.configuration {
            match configuration
                .as_ref()
                .map_err(Clone::clone)
                .and_then(|path| layout::read(path).map_err(|error| error.to_string()))
            {
                Ok(bindings) => self.bindings = bindings,
                Err(error) => self.feedback = Some(Err(error)),
            }
        }
    }

    fn open(&mut self, program: &Program) {
        self.feedback = Some(self.validate(program).and_then(|()| {
            let mut missing = Vec::new();
            for output in &program.stage.outputs {
                let Some(target) = self.bindings.get(&output.id) else {
                    continue;
                };
                if let Target::Fullscreen(name) = target
                    && !self.displays.iter().any(|display| &display.name == name)
                {
                    missing.push(name.as_str());
                    continue;
                }
                self.windows
                    .insert(output.id.clone(), OutputWindow::default());
            }
            if !missing.is_empty() {
                return Err(venom::localization::message(
                    "Displays unavailable: {displays}",
                    &[("displays", &missing.join(", "))],
                ));
            }
            if self.windows.is_empty() {
                return Err(tr("Assign an output to a display or a virtual screen first").into());
            }
            Ok(venom::localization::message(
                "{count} outputs open",
                &[("count", &self.windows.len())],
            ))
        }));
    }

    fn refresh_displays(&mut self) {
        self.refresh_at = Some(Instant::now());
        match display::query() {
            Ok(displays) => {
                self.displays = displays;
                self.screen_error = None;
            }
            Err(error) => {
                self.displays.clear();
                self.screen_error = Some(venom::localization::message(
                    "Could not read X11 displays: {error}",
                    &[("error", &error)],
                ));
            }
        }
    }
}
