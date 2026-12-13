use crate::{
    inspector::{InspectorAction, InspectorContext, InspectorEdit},
    theme,
};
use eframe::egui::{self, Color32, Ui, vec2};
use venom::{
    localization::{message, tr},
    model::{ColorCorrection, StageOutput},
    producer::ScreenEdit,
};

#[derive(Default)]
pub struct ColorEditor {
    targets: Vec<String>,
}

impl ColorEditor {
    pub fn draw(
        &mut self,
        ui: &mut Ui,
        ctx: &InspectorContext<'_>,
        output: &mut StageOutput,
        actions: &mut Vec<InspectorAction>,
    ) -> bool {
        let before = output.color;
        let color = &mut output.color;
        ui.add_enabled_ui(ctx.can_edit, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.strong(tr("White balance"));
                if ui.button(tr("Reset balance")).clicked() {
                    *color = ColorCorrection {
                        brightness: color.brightness,
                        contrast: color.contrast,
                        gamma: color.gamma,
                        ..ColorCorrection::neutral()
                    };
                }
            });
            ui.horizontal_wrapped(|ui| {
                for kelvin in [3200, 5600, 6500, 9000] {
                    ui.selectable_value(
                        &mut color.temperature,
                        kelvin,
                        message("{value} K", &[("value", &kelvin)]),
                    );
                }
            });
            ui.add(
                egui::Slider::new(&mut color.temperature, 2000..=12000)
                    .text(tr("Temperature"))
                    .suffix(" K"),
            );
            ui.add(
                egui::Slider::new(&mut color.tint, -1.0..=1.0)
                    .clamping(egui::SliderClamping::Edits)
                    .text(tr("Tint"))
                    .fixed_decimals(2),
            )
            .on_hover_text(tr("Negative adds green. Positive adds magenta."));
            ui.strong(tr("RGB gain"));
            for (value, label) in color
                .gains
                .iter_mut()
                .zip([tr("Red"), tr("Green"), tr("Blue")])
            {
                let mut percent = *value * 100.0;
                if ui
                    .add(
                        egui::Slider::new(&mut percent, 0.0..=200.0)
                            .clamping(egui::SliderClamping::Edits)
                            .suffix("%")
                            .fixed_decimals(1)
                            .text(label),
                    )
                    .changed()
                {
                    *value = percent / 100.0;
                }
            }
        });
        let lut = color.channel_lut();
        ui.label(theme::muted(tr("Gray scale · before / after")));
        let (rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), 30.0), egui::Sense::hover());
        for i in 0..16 {
            let v = i * 17;
            let corrected = Color32::from_rgb(lut[0][v], lut[1][v], lut[2][v]);
            for (y, fill) in [(0.0, Color32::from_gray(v as u8)), (16.0, corrected)] {
                let w = rect.width() / 16.0;
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(rect.min + vec2(i as f32 * w, y), vec2(w, 14.0)),
                    0,
                    fill,
                );
            }
        }
        let outputs = &ctx.project().stage.outputs;
        if outputs.len() > 1 {
            ui.separator();
            ui.strong(message(
                "Copy color from {name}",
                &[("name", &output.display_name())],
            ));
            self.targets
                .retain(|id| outputs.iter().any(|o| o.id == *id && o.id != output.id));
            ui.add_enabled_ui(ctx.can_edit, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.button(tr("Select all outputs")).clicked() {
                        self.targets = outputs.iter()
                            .filter(|o| o.id != output.id)
                            .map(|o| o.id.clone())
                            .collect();
                    }
                    if ui.button(tr("Clear")).clicked() {
                        self.targets.clear();
                    }
                });
                for other in outputs.iter().filter(|o| o.id != output.id) {
                    let mut selected = self.targets.contains(&other.id);
                    ui.push_id(&other.id, |ui| {
                        if ui.checkbox(&mut selected, other.display_name()).changed() {
                            if selected {
                                self.targets.push(other.id.clone());
                            } else {
                                self.targets.retain(|id| id != &other.id);
                            }
                        }
                        if other.color == output.color {
                            ui.weak(tr("Matching settings"));
                        }
                    });
                }
                let button = message(
                    "Apply color · {count} selected",
                    &[("count", &self.targets.len())],
                );
                let differs = outputs.iter()
                    .any(|o| self.targets.contains(&o.id) && o.color != output.color);
                if ui.add_enabled(differs && before == output.color, egui::Button::new(button)).clicked() {
                    let edit = ScreenEdit::SyncColor {
                        id: output.id.clone(),
                        targets: self.targets.clone(),
                    };
                    actions.push(InspectorAction::Edit(InspectorEdit::Screen(Box::new(edit))));
                }
                ui.label(theme::muted(tr(
                    "Copies color settings once. Geometry, blending and black level stay unchanged.",
                )));
            });
        }
        ui.separator();
        before != output.color
    }
}
