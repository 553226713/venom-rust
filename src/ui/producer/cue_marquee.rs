use eframe::egui::Pos2;

/// Selection at the start of a marquee, used when Shift is held.
pub struct CueMarquee {
    pub origin: Pos2,
    pub baseline: Vec<String>,
}
