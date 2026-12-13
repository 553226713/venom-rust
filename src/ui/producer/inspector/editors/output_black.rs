use crate::theme;
use eframe::egui::{self, Color32, Rect, Ui, pos2, vec2};
use venom::{
    localization::tr,
    model::{BlendEdge, StageOutput},
};

pub(super) fn draw(ui: &mut Ui, output: &mut StageOutput, editable: bool) -> bool {
    let blend = output.edge_blend;
    let black = &mut output.black_level;
    let before = *black;
    ui.strong(tr("Overlap lift reduction"));
    if !blend.is_active() {
        ui.label(theme::muted(tr(
            "Set an edge blend width to adjust the overlap separately.",
        )));
        return false;
    }
    ui.add_enabled_ui(editable, |ui| {
        for edge in BlendEdge::ALL {
            if blend.width(edge) <= 0.0 {
                continue;
            }
            let reduction = &mut black.overlap_reduction[edge.index()];
            let mut percent = *reduction * 100.0;
            if ui
                .add(
                    egui::Slider::new(&mut percent, 0.0..=100.0)
                        .clamping(egui::SliderClamping::Edits)
                        .fixed_decimals(0)
                        .suffix("%")
                        .text(super::output::edge_label(edge)),
                )
                .changed()
            {
                *reduction = percent / 100.0;
            }
        }
    });
    ui.label(theme::muted(tr(
        "100% removes added lift inside the strip. Feather softens the transition.",
    )));
    if !black.is_active() {
        ui.label(theme::muted(tr(
            "Raise RGB above zero to enable compensation.",
        )));
        return before != *black;
    }
    ui.label(tr("Black lift map · amplified 10×"));
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), egui::Sense::hover());
    if ui.is_rect_visible(rect) {
        let cols = 80;
        let rows = if blend.top > 0.0 || blend.bottom > 0.0 {
            32
        } else {
            1
        };
        let size = vec2(rect.width() / cols as f32, rect.height() / rows as f32);
        for row in 0..rows {
            for col in 0..cols {
                let uv = [
                    (col as f32 + 0.5) / cols as f32,
                    (row as f32 + 0.5) / rows as f32,
                ];
                let scale = black.lift_weight(blend, uv) * 2550.0;
                let [r, g, b] = black.channels().map(|v| (v * scale).round() as u8);
                let origin = pos2(
                    rect.left() + size.x * col as f32,
                    rect.top() + size.y * row as f32,
                );
                ui.painter().rect_filled(
                    Rect::from_min_size(origin, size + vec2(0.5, 0.5)),
                    0,
                    Color32::from_rgb(r, g, b),
                );
            }
        }
    }
    before != *black
}
