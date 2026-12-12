use eframe::egui::{self, Align, Layout, RichText, Sense, Ui};

use crate::theme;

pub struct SectionResponse {
    pub open: bool,
    #[allow(dead_code)]
    pub action: bool,
}

pub fn header(
    ui: &mut Ui,
    id: &str,
    title: &str,
    default_open: bool,
    action: Option<(&str, bool)>,
) -> SectionResponse {
    let state_id = ui.scope_id().with(("inspector-section", id));
    let mut open = ui.data_mut(|data| *data.get_temp_mut_or(state_id, default_open));
    let mut clicked_action = false;
    ui.horizontal(|ui| {
        let arrow = if open { "-" } else { "+" };
        if ui
            .add(egui::Button::new(arrow).frame(false).small())
            .clicked()
        {
            open = !open;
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
        }
        if let Some((label, enabled)) = action {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                clicked_action = ui
                    .add_enabled(enabled, egui::Button::new(label).frame(false))
                    .clicked();
            });
        }
    });
    ui.data_mut(|data| data.insert_temp(state_id, open));
    SectionResponse {
        open,
        action: clicked_action,
    }
}

pub fn gap(ui: &mut Ui) {
    ui.add_space(6.0);
    let rect = ui.available_rect_before_wrap();
    ui.painter().hline(
        rect.x_range(),
        rect.top(),
        egui::Stroke::new(1.0, theme::BORDER),
    );
    ui.add_space(6.0);
}
