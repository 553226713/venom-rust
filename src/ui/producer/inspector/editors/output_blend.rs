use crate::{
    inspector::{InspectorAction, InspectorContext, InspectorEdit},
    theme,
};
use eframe::egui::{self, Color32, Rect, Stroke, Ui, pos2, vec2};
use venom::{
    localization::{message, tr},
    model::{BlendOverlap, EdgeBlend, StageOutput},
    producer::ScreenEdit,
};

#[derive(Default)]
pub struct BlendEditor {
    candidate: Option<String>,
}

impl BlendEditor {
    pub fn draw(
        &mut self,
        ui: &mut Ui,
        ctx: &InspectorContext<'_>,
        screen: &mut StageOutput,
        actions: &mut Vec<InspectorAction>,
    ) -> bool {
        let outputs = &ctx.project().stage.outputs;
        let linked = screen.blend_partner.is_some();
        ui.strong(tr("Shared overlap"));
        let pairs: Vec<_> = outputs
            .iter()
            .filter(|b| b.id != screen.id)
            .filter_map(|b| BlendOverlap::between(screen, b).map(|o| (b, o)))
            .collect();
        let Some(&(peer, overlap)) = pairs
            .iter()
            .find(|(b, _)| Some(&b.id) == screen.blend_partner.as_ref().or(self.candidate.as_ref()))
            .or_else(|| {
                pairs
                    .iter()
                    .find(|(b, o)| b.blend_partner.is_none() && o.pixels as f32 <= o.max_pixels())
            })
            .or_else(|| pairs.first())
        else {
            ui.label(theme::muted(tr(
                "Overlap two outputs horizontally or vertically and align their full edges.",
            )));
            return false;
        };
        if !linked && pairs.len() > 1 {
            egui::ComboBox::from_id_salt("blend-peer")
                .selected_text(peer.display_name())
                .show_ui(ui, |ui| {
                    for (other, _) in &pairs {
                        if ui
                            .selectable_label(other.id == peer.id, other.display_name())
                            .clicked()
                        {
                            self.candidate = Some(other.id.clone());
                        }
                    }
                });
        }
        ui.label(message(
            "{edge} · {name} · {pixels} px",
            &[
                ("edge", &super::output::edge_label(overlap.edge)),
                ("name", &peer.display_name()),
                ("pixels", &overlap.pixels),
            ],
        ));
        if overlap.pixels as f32 > overlap.max_pixels() {
            ui.colored_label(
                theme::WARNING,
                tr("Overlap exceeds 50% of an output. Reduce the overlap first."),
            );
            return false;
        }
        if !linked && peer.blend_partner.is_some() {
            ui.colored_label(theme::WARNING, tr("Unlink the current blend pair first"));
            return false;
        }
        ui.add_enabled_ui(ctx.can_edit, |ui| {
            ui.horizontal_wrapped(|ui| {
                let mut request = None;
                if ui
                    .button(if linked {
                        tr("Fit overlap")
                    } else {
                        tr("Auto blend and link")
                    })
                    .clicked()
                {
                    request = Some(Some(peer.id.clone()));
                }
                if linked && ui.button(tr("Unlink")).clicked() {
                    request = Some(None);
                }
                if let Some(peer) = request {
                    actions.push(InspectorAction::Edit(InspectorEdit::Screen(Box::new(
                        ScreenEdit::PairBlend {
                            id: screen.id.clone(),
                            peer,
                        },
                    ))));
                }
            });
        });
        let before = screen.edge_blend;
        let mut other = peer.edge_blend;
        let mut gamma = before.gamma_for(overlap.edge);
        let mut pixels = before.width(overlap.edge) * overlap.span as f32;
        if linked {
            ui.add_enabled_ui(ctx.can_edit, |ui| {
                ui.add(
                    egui::Slider::new(&mut pixels, 0.0..=overlap.max_pixels())
                        .clamping(egui::SliderClamping::Edits)
                        .fixed_decimals(1)
                        .suffix(" px")
                        .text(tr("Pair width")),
                );
                ui.add(
                    egui::Slider::new(&mut gamma, 1.0..=4.0)
                        .clamping(egui::SliderClamping::Edits)
                        .fixed_decimals(2)
                        .text(tr("Pair gamma")),
                );
            });
        }
        let (response, painter) = ui.allocate_painter(
            vec2(ui.available_width(), 86.0),
            if linked && ctx.can_edit {
                egui::Sense::click_and_drag()
            } else {
                egui::Sense::hover()
            },
        );
        let rect = response.rect.shrink(3.0);
        if linked
            && ctx.can_edit
            && let Some(pos) = response.interact_pointer_pos()
        {
            // Invert the rising half of the S-curve. The midpoint is fixed.
            let x = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
            let y = ((rect.bottom() - pos.y) * 2.0 / rect.height()).clamp(0.0, 1.0);
            let t = x * overlap.pixels as f32 / pixels.max(0.001);
            let (u, v) = if t <= 0.5 { (t, y) } else { (1.0 - t, 1.0 - y) };
            if (0.01..0.49).contains(&u) {
                gamma = ((2.0 * v).max(0.00001).ln() / (2.0 * u).ln()).clamp(1.0, 4.0);
            }
        }
        if linked
            && ctx.can_edit
            && (gamma != before.gamma_for(overlap.edge)
                || pixels != before.width(overlap.edge) * overlap.span as f32)
        {
            overlap.sync(&mut screen.edge_blend, &mut other, pixels, gamma);
        }
        if linked {
            response.on_hover_text(tr("Drag the amber curve to adjust both edges."));
        }
        plot(&painter, rect, overlap, screen.edge_blend, other);
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(theme::ACCENT, screen.display_name());
            ui.colored_label(theme::WARNING, peer.display_name());
            ui.colored_label(Color32::LIGHT_GREEN, tr("Sum"));
        });
        ui.label(theme::muted(tr("White field · before / after")));
        let (strip, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), 26.0), egui::Sense::hover());
        let mut min = 2.0_f32;
        let mut max = 0.0_f32;
        for i in 0..=128 {
            let [a, b] = overlap.weights(screen.edge_blend, other, i as f32 / 128.0);
            min = min.min(a + b);
            max = max.max(a + b);
            let x = strip.left() + strip.width() * i as f32 / 129.0;
            for (offset, value) in [(0.0, 2.0), (14.0, a + b)] {
                ui.painter().rect_filled(
                    Rect::from_min_size(
                        pos2(x, strip.top() + offset),
                        vec2(strip.width() / 129.0 + 0.5, 12.0),
                    ),
                    0,
                    Color32::from_gray((value * 127.5).round() as u8),
                );
            }
        }
        ui.label(message(
            "Combined light {min}%–{max}% · target 100%",
            &[
                ("min", &((min * 100.0).round() as u32)),
                ("max", &((max * 100.0).round() as u32)),
            ],
        ));
        ui.separator();
        before != screen.edge_blend
    }
}

fn plot(painter: &egui::Painter, r: Rect, o: BlendOverlap, a: EdgeBlend, b: EdgeBlend) {
    painter.rect_filled(r, 3, Color32::from_gray(19));
    let point = |x: f32, y: f32| pos2(r.left() + r.width() * x, r.bottom() - r.height() * y * 0.5);
    for i in 1..4 {
        let x = i as f32 / 4.0;
        painter.line_segment(
            [point(x, 0.0), point(x, 2.0)],
            Stroke::new(1.0, Color32::DARK_GRAY),
        );
    }
    painter.line_segment(
        [point(0.0, 1.0), point(1.0, 1.0)],
        Stroke::new(1.0, Color32::GRAY),
    );
    let mut lines = [Vec::new(), Vec::new(), Vec::new()];
    for i in 0..=128 {
        let x = i as f32 / 128.0;
        let [first, second] = o.weights(a, b, x);
        for (line, y) in lines.iter_mut().zip([first, second, first + second]) {
            line.push(point(x, y));
        }
    }
    for (line, color) in
        lines
            .into_iter()
            .zip([theme::ACCENT, theme::WARNING, Color32::LIGHT_GREEN])
    {
        painter.add(egui::Shape::line(line, Stroke::new(1.6, color)));
    }
}
