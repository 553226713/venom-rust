use eframe::egui::Color32;

pub struct InspectorSummary {
    pub kind: &'static str,
    pub title: String,
    pub subtitle: String,
    pub color: Color32,
    pub badges: Vec<String>,
}

impl InspectorSummary {
    pub fn missing() -> Self {
        Self {
            kind: "",
            title: String::new(),
            subtitle: String::new(),
            color: crate::theme::MUTED,
            badges: Vec::new(),
        }
    }
}
