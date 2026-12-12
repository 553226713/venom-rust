use venom::producer::Document;

use crate::layout_routing::LayoutRouting;

#[derive(Clone, Copy)]
pub struct InspectorContext<'a> {
    pub document: &'a Document,
    pub frame: u64,
    pub can_edit: bool,
    pub show_advanced: bool,
    pub routing: Option<&'a LayoutRouting>,
    pub poster: Option<&'a eframe::egui::TextureHandle>,
}

impl<'a> InspectorContext<'a> {
    pub fn project(&self) -> &'a venom::model::Project {
        self.document.project()
    }
}
