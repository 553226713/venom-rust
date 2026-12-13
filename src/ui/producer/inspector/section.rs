use eframe::egui::{self, Align, Color32, Layout, RichText, Sense, Shape, Stroke, Ui, pos2, vec2};

use crate::theme;

pub struct SectionResponse {
    pub open: bool,
    #[allow(dead_code)]
    pub action: bool,
}

pub fn reveal(ui: &mut Ui, id: &str) {
    let state = ui.scope_id().with(("inspector-section", id));
    ui.data_mut(|data| {
        data.insert_temp(state, true);
        data.insert_temp(state.with("reveal"), true);
    });
}

pub fn header(
    ui: &mut Ui,
    id: &str,
    title: &str,
    default_open: bool,
    action: Option<(&str, bool)>,
) -> SectionResponse {
    let state_id = ui.scope_id().with(("inspector-section", id));
    if ui
        .data_mut(|data| data.remove_temp::<bool>(state_id.with("reveal")))
        .is_some()
    {
        ui.scroll_to_cursor(Some(Align::Min));
    }
    let mut open = ui.data_mut(|data| *data.get_temp_mut_or(state_id, default_open));
    let mut clicked_action = false;
    ui.horizontal(|ui| {
        ui.set_min_height(26.0);
        ui.spacing_mut().item_spacing.x = 6.0;
        let openness = ui.ctx().animate_bool_responsive(state_id, open);
        let (arrow_rect, arrow_response) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::click());
        let center = arrow_rect.center();
        let color = if arrow_response.hovered() {
            theme::TEXT
        } else {
            theme::MUTED
        };
        let points = if openness > 0.5 {
            vec![
                pos2(center.x - 4.0, center.y - 2.0),
                pos2(center.x + 4.0, center.y - 2.0),
                pos2(center.x, center.y + 3.0),
            ]
        } else {
            vec![
                pos2(center.x - 2.0, center.y - 4.0),
                pos2(center.x + 3.0, center.y),
                pos2(center.x - 2.0, center.y + 4.0),
            ]
        };
        ui.painter().add(Shape::convex_polygon(
            points,
            color,
            Stroke::new(0.0, Color32::TRANSPARENT),
        ));
        if arrow_response.clicked() {
            open = !open;
            ui.ctx().request_repaint();
        }
        let title = ui.add(
            egui::Label::new(
                RichText::new(title)
                    .font(theme::semibold(10.5))
                    .color(theme::MUTED),
            )
            .sense(Sense::click()),
        );
        if title.clicked() {
            open = !open;
            ui.ctx().request_repaint();
        }
        if let Some((label, enabled)) = action {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                clicked_action = ui
                    .add_enabled(enabled, egui::Button::new(label).frame(false))
                    .clicked();
            });
        }
    });
    if (ui.ctx().animate_bool_responsive(state_id, open) - if open { 1.0 } else { 0.0 }).abs()
        > 0.001
    {
        ui.ctx().request_repaint();
    }
    ui.data_mut(|data| data.insert_temp(state_id, open));
    SectionResponse {
        open,
        action: clicked_action,
    }
}

pub fn gap(ui: &mut Ui) {
    ui.add_space(9.0);
    let rect = ui.available_rect_before_wrap();
    ui.painter().hline(
        rect.x_range(),
        rect.top(),
        egui::Stroke::new(1.0, theme::BORDER),
    );
    ui.add_space(9.0);
}
