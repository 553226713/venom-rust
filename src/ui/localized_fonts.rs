use std::sync::Arc;

use eframe::egui::{FontData, FontDefinitions};

pub fn add_chinese(fonts: &mut FontDefinitions) {
    let name = "venom-cjk";
    fonts.font_data.insert(
        name.into(),
        Arc::new(FontData::from_static(include_bytes!(
            "fonts/VenomCJK-Regular.otf"
        ))),
    );
    for family in fonts.families.values_mut() {
        family.push(name.into());
    }
}
