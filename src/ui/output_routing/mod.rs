pub(crate) mod display;
pub(crate) mod layout;
mod target;

use std::collections::{BTreeMap, HashSet};
use venom::localization::tr;

use eframe::egui;
use venom::model::Stage;

pub(crate) use target::Target;

pub(crate) type Bindings = BTreeMap<String, Target>;
pub(crate) const LOCAL_RUNNER_ID: &str = "local";

pub(crate) fn choose(
    ui: &mut egui::Ui,
    output: &str,
    displays: &[display::Display],
    target: &mut Option<Target>,
) {
    egui::ComboBox::from_id_salt(("target", output))
        .selected_text(target.as_ref().map_or(tr("Off"), Target::label))
        .show_ui(ui, |ui| {
            ui.selectable_value(target, None, tr("Off"));
            ui.selectable_value(target, Some(Target::Windowed), tr("Virtual screen"))
                .on_hover_text(tr(
                    "Open a local output window without assigning a physical display",
                ));
            for display in displays {
                ui.selectable_value(
                    target,
                    Some(Target::Fullscreen(display.name.clone())),
                    format!(
                        "{} · {} × {}",
                        display.name, display.size[0], display.size[1]
                    ),
                );
            }
        });
}

pub(crate) fn validate(
    stage: &Stage,
    bindings: &Bindings,
    displays: &[display::Display],
) -> Result<(), String> {
    let mut used = HashSet::new();
    let mut fullscreen: Vec<&display::Display> = Vec::new();
    for output in &stage.outputs {
        let Some(Target::Fullscreen(name)) = bindings.get(&output.id) else {
            continue;
        };
        if !used.insert(name) {
            return Err(format!("{name} is assigned to multiple outputs"));
        }
        if let Some(display) = displays.iter().find(|display| &display.name == name) {
            if let Some(other) = fullscreen.iter().find(|other| display.overlaps(other)) {
                return Err(format!(
                    "{} and {} overlap on the desktop",
                    display.name, other.name
                ));
            }
            fullscreen.push(display);
        }
    }
    Ok(())
}
