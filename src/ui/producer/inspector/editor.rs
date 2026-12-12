use eframe::egui;
use venom::model::Project;

use super::{InspectorAction, InspectorContext, InspectorSummary};
use crate::selection::Selection;

pub trait PropertyEditor {
    fn supports(&self, selection: &Selection) -> bool;
    fn summary(&self, selection: &Selection, project: &Project) -> InspectorSummary;
    fn draw(
        &mut self,
        ui: &mut egui::Ui,
        selection: &Selection,
        ctx: &InspectorContext<'_>,
        actions: &mut Vec<InspectorAction>,
    );
}
