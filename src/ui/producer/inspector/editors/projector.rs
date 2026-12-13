use crate::{inspector::section, theme};
use eframe::egui::{DragValue, Ui};
use glam::Vec3;
use venom::{localization::tr, model::StageOutput};

pub(super) fn draw(ui: &mut Ui, o: &mut StageOutput, editable: bool) -> bool {
    let pattern = o.test_pattern;
    let mut p = o.projector.clone().unwrap_or_default();
    let original = p.clone();
    ui.add_enabled_ui(editable, |ui| {
        if !p.enabled && ui.button(tr("Use as projector")).clicked() {
            p.enabled = true;
        }
        if o.test_pattern.is_some() {
            ui.colored_label(theme::WARNING, tr("Test pattern overrides the show"));
            if ui.button(tr("Turn off test pattern")).clicked() {
                o.test_pattern = None;
            }
        }
        if !p.enabled {
            return;
        }

        if section::header(ui, "lens", tr("PROJECTOR"), true, None).open {
            ui.label(tr("Position (m) · Y up"));
            axes(ui, &mut p.position, 10000., 0.01);
            ui.label(tr("Rotation (°) · facing −Z"));
            axes(ui, &mut p.rotation, 360., 0.1);
            ui.horizontal(|ui| {
                ui.label(tr("Throw ratio"));
                ui.add(
                    DragValue::new(&mut p.throw_ratio)
                        .range(0.05..=20.)
                        .speed(0.005),
                );
            });
            ui.label(tr("Lens shift · image fraction"));
            ui.horizontal_wrapped(|ui| {
                for i in 0..2 {
                    ui.label(["X", "Y"][i]);
                    ui.add(
                        DragValue::new(&mut p.shift[i])
                            .speed(0.001)
                            .range(-2.0..=2.0),
                    );
                }
            });
            ui.checkbox(&mut p.auto_blend, tr("Blend visible 3D overlap"));
            if p.auto_blend {
                ui.label(theme::muted(tr(
                    "Enable on each projector in the group. Replaces 2D edge blending.",
                )));
            }
        }
    });
    if p != original {
        o.projector = Some(p);
        true
    } else {
        pattern != o.test_pattern
    }
}
fn axes(ui: &mut Ui, v: &mut Vec3, limit: f32, speed: f64) {
    ui.horizontal_wrapped(|ui| {
        for i in 0..3 {
            ui.label(["X", "Y", "Z"][i]);
            ui.add(DragValue::new(&mut v[i]).speed(speed).range(-limit..=limit));
        }
    });
}
