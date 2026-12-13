mod action;
mod context;
mod editor;
mod field;
mod preview;
mod section;
mod summary;

mod editors;

pub use action::{InspectorAction, InspectorEdit};
pub use context::InspectorContext;
pub use editor::PropertyEditor;
pub use summary::InspectorSummary;

use eframe::egui::{self, Align, Color32, Layout, RichText, Sense, Stroke, vec2};
use venom::localization::tr;

use crate::{
    selection::{Selection, SelectionTarget},
    theme,
};

use editors::{
    AssetEditor, CueEditor, MarkerEditor, MaskEditor, MultiEditor, OutputEditor, ProjectEditor,
    SectionEditor, StageEditor, SurfaceEditor, TrackEditor,
};

pub struct InspectorPanel {
    editors: Vec<Box<dyn PropertyEditor>>,
    show_advanced: bool,
}

impl Default for InspectorPanel {
    fn default() -> Self {
        Self {
            editors: vec![
                Box::new(MultiEditor::default()),
                Box::new(CueEditor::default()),
                Box::new(OutputEditor::default()),
                Box::new(editors::SceneObjectEditor),
                Box::new(MaskEditor::default()),
                Box::new(SurfaceEditor::default()),
                Box::new(TrackEditor::default()),
                Box::new(AssetEditor::default()),
                Box::new(MarkerEditor::default()),
                Box::new(SectionEditor::default()),
                Box::new(StageEditor::default()),
                Box::new(ProjectEditor::default()),
            ],
            show_advanced: false,
        }
    }
}

impl InspectorPanel {
    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        selection: &Selection,
        ctx: &InspectorContext<'_>,
    ) -> Vec<InspectorAction> {
        let project = ctx.document.project();
        let summary = self
            .editors
            .iter()
            .find(|editor| editor.supports(selection))
            .map(|editor| editor.summary(selection, project))
            .unwrap_or_else(InspectorSummary::missing);
        let mut actions = Vec::new();
        if let Some(action) = self.header(ui, &summary) {
            actions.push(action);
        }
        ui.separator();

        let Some(editor) = self
            .editors
            .iter_mut()
            .find(|editor| editor.supports(selection))
        else {
            ui.label(theme::muted(tr("Select an object to edit its properties.")));
            return actions;
        };

        let mut inspector_context = *ctx;
        inspector_context.show_advanced = self.show_advanced;
        egui::ScrollArea::vertical()
            .id_salt("global-inspector")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
                editor.draw(ui, selection, &inspector_context, &mut actions);
            });
        actions
    }

    fn header(&mut self, ui: &mut egui::Ui, summary: &InspectorSummary) -> Option<InspectorAction> {
        let mut select = None;
        ui.horizontal(|ui| {
            let (chip, _) = ui.allocate_exact_size(vec2(4.0, 27.0), Sense::hover());
            ui.painter().rect_filled(chip, 2, summary.color);
            ui.vertical(|ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new(if summary.title.is_empty() {
                            tr("Nothing selected")
                        } else {
                            &summary.title
                        })
                        .font(theme::semibold(15.0))
                        .color(theme::TEXT),
                    )
                    .truncate(),
                );
                ui.horizontal(|ui| {
                    if !summary.kind.is_empty() {
                        ui.label(
                            RichText::new(summary.kind)
                                .font(theme::semibold(9.5))
                                .color(summary.color),
                        );
                    }
                    let subtitle = if summary.subtitle.is_empty() {
                        tr("Properties")
                    } else {
                        &summary.subtitle
                    };
                    ui.add(
                        egui::Label::new(
                            RichText::new(subtitle)
                                .font(egui::FontId::proportional(10.5))
                                .color(theme::MUTED),
                        )
                        .truncate(),
                    );
                });
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.menu_button("...", |ui| {
                    ui.checkbox(&mut self.show_advanced, tr("Show advanced properties"));
                    if ui.button(tr("Select project")).clicked() {
                        select = Some(SelectionTarget::Project);
                        ui.close();
                    }
                    if ui.button(tr("Select stage")).clicked() {
                        select = Some(SelectionTarget::Stage);
                        ui.close();
                    }
                });
                for badge in &summary.badges {
                    let (color, text) = badge.split_once('|').unwrap_or(("", badge.as_str()));
                    let color = parse_color(color).unwrap_or(theme::MUTED);
                    ui.label(RichText::new(text).font(theme::semibold(9.0)).color(color));
                }
            });
        });
        ui.add_space(2.0);
        let rect = ui.available_rect_before_wrap();
        ui.painter()
            .hline(rect.x_range(), rect.top(), Stroke::new(1.0, theme::BORDER));
        select.map(InspectorAction::Select)
    }
}

fn parse_color(value: &str) -> Option<Color32> {
    let mut parts = value.split(',');
    let r = parts.next()?.parse().ok()?;
    let g = parts.next()?.parse().ok()?;
    let b = parts.next()?.parse().ok()?;
    Some(Color32::from_rgb(r, g, b))
}
