use eframe::egui::{self, Align, Layout, RichText, Ui};
use venom::localization::tr;

/// Shared modal chrome used by every dialog in the application.
///
/// The caller owns the dialog state and the body. This type only provides the
/// centered modal, a stable title row, dismissal policy and a consistent frame.
pub struct BaseDialog {
    id: egui::Id,
    title: String,
    subtitle: Option<String>,
    width: f32,
    order: Option<egui::Order>,
    closable: bool,
}

pub struct BaseDialogResponse<R> {
    pub inner: R,
    /// The dialog asked to close through Escape, the backdrop or its close button.
    pub closed: bool,
}

impl BaseDialog {
    pub fn new(id: impl std::hash::Hash + std::fmt::Debug, title: impl Into<String>) -> Self {
        Self {
            id: egui::Id::unique(id),
            title: title.into(),
            subtitle: None,
            width: 360.0,
            order: None,
            closable: true,
        }
    }

    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Some dialogs need to stay below popup layers (for example a display picker).
    pub fn order(mut self, order: egui::Order) -> Self {
        self.order = Some(order);
        self
    }

    pub fn closable(mut self, closable: bool) -> Self {
        self.closable = closable;
        self
    }

    /// Keep the title and close button visible while long content scrolls.
    pub fn show_scrollable<R>(
        self,
        ctx: &egui::Context,
        max_height: f32,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> BaseDialogResponse<R> {
        let height = max_height.min((ctx.content_rect().height() - 120.0).max(80.0));
        self.show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .max_height(height)
                .auto_shrink([false, true])
                .show(ui, add_contents)
                .inner
        })
    }

    pub fn show<R>(
        self,
        ctx: &egui::Context,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> BaseDialogResponse<R> {
        let available = ctx.content_rect().width();
        let width = self.width.min((available - 48.0).max(240.0)).max(240.0);
        let mut close_clicked = false;
        let mut modal = egui::Modal::new(self.id);
        if let Some(order) = self.order {
            modal = modal.area(egui::Modal::default_area(self.id).order(order));
        }
        let response = modal.show(ctx, |ui| {
            ui.set_width(width);
            ui.set_min_width(width);
            if !self.title.is_empty() || self.subtitle.is_some() {
                ui.horizontal(|ui| {
                    let title_width = if self.closable {
                        ui.available_width() - 24.0 - ui.spacing().item_spacing.x
                    } else {
                        ui.available_width()
                    };
                    ui.vertical(|ui| {
                        ui.set_width(title_width);
                        ui.add(
                            egui::Label::new(
                                RichText::new(&self.title).font(egui::FontId::proportional(16.0)),
                            )
                            .truncate(),
                        );
                        if let Some(subtitle) = &self.subtitle {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(subtitle)
                                        .font(egui::FontId::proportional(11.0))
                                        .color(ui.visuals().weak_text_color()),
                                )
                                .truncate(),
                            );
                        }
                    });
                    if self.closable {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            close_clicked = ui
                                .add(
                                    egui::Button::new("×")
                                        .frame(false)
                                        .min_size(egui::vec2(24.0, 24.0)),
                                )
                                .on_hover_text(tr("Close"))
                                .clicked();
                        });
                    }
                });
                ui.separator();
            }
            add_contents(ui)
        });
        let closed = close_clicked || (self.closable && response.should_close());
        BaseDialogResponse {
            inner: response.inner,
            closed,
        }
    }
}
