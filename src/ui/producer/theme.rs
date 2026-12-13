use std::sync::Arc;

use eframe::egui::{
    self, Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame,
    Margin, RichText, Stroke, TextStyle, vec2,
};

pub const BACKGROUND: Color32 = Color32::from_rgb(15, 17, 21);
pub const PANEL: Color32 = Color32::from_rgb(23, 26, 31);
pub const BAR: Color32 = Color32::from_rgb(28, 31, 37);
pub const CARD: Color32 = Color32::from_rgb(32, 36, 43);
pub const BORDER: Color32 = Color32::from_rgb(49, 56, 66);
pub const TEXT: Color32 = Color32::from_rgb(235, 239, 245);
pub const MUTED: Color32 = Color32::from_rgb(164, 174, 191);
pub const ACCENT: Color32 = Color32::from_rgb(122, 186, 251);
pub const WARNING: Color32 = Color32::from_rgb(242, 189, 116);
pub const ERROR: Color32 = Color32::from_rgb(255, 151, 151);
pub const GOOD: Color32 = Color32::from_rgb(131, 215, 175);

/// Inner margin of the stage central panel. Shared so overlays pinned to the
/// top of the stage can reach the panel edge instead of leaving a gap.
pub const STAGE_MARGIN: i8 = 12;

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("inter-semibold".into()))
}

pub fn title(text: &str) -> RichText {
    RichText::new(text).font(semibold(15.0)).color(TEXT)
}

pub fn muted(text: impl Into<String>) -> RichText {
    RichText::new(text).color(MUTED)
}

pub fn mono(text: impl Into<String>) -> RichText {
    muted(text).font(FontId::monospace(12.0))
}

pub fn panel(fill: Color32, x: i8, y: i8) -> Frame {
    Frame::new()
        .fill(fill)
        .inner_margin(Margin::symmetric(x, y))
        .stroke(Stroke::new(1.0, BORDER))
}

pub fn card() -> Frame {
    panel(CARD, 12, 10).corner_radius(6)
}

pub fn primary(text: &str) -> egui::Button<'_> {
    egui::Button::new(
        RichText::new(text)
            .font(semibold(13.0))
            .color(Color32::from_rgb(12, 27, 43)),
    )
    .fill(ACCENT)
    .min_size(vec2(98.0, 31.0))
}

pub fn install(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "inter-regular".into(),
        Arc::new(FontData::from_static(include_bytes!(
            "fonts/Inter-Regular.otf"
        ))),
    );
    fonts.font_data.insert(
        "inter-semibold".into(),
        Arc::new(FontData::from_static(include_bytes!(
            "fonts/Inter-SemiBold.otf"
        ))),
    );
    let proportional = fonts.families.entry(FontFamily::Proportional).or_default();
    proportional.insert(0, "inter-regular".into());
    let fallback = proportional.clone();
    fonts.families.insert(
        FontFamily::Name("inter-semibold".into()),
        std::iter::once("inter-semibold".into())
            .chain(fallback)
            .collect(),
    );
    super::localized_fonts::add_chinese(&mut fonts);
    ctx.set_fonts(fonts);

    ctx.set_theme(egui::Theme::Dark);
    ctx.style_mut_of(egui::Theme::Dark, |style| {
        style.spacing.item_spacing = vec2(8.0, 7.0);
        style.spacing.interact_size = vec2(40.0, 27.0);
        style.spacing.button_padding = vec2(10.0, 4.0);
        style.text_styles.insert(TextStyle::Heading, semibold(18.0));
        style
            .text_styles
            .insert(TextStyle::Body, FontId::proportional(13.0));
        style
            .text_styles
            .insert(TextStyle::Button, FontId::proportional(13.0));
        style
            .text_styles
            .insert(TextStyle::Small, FontId::proportional(11.0));

        let visuals = &mut style.visuals;
        visuals.panel_fill = BACKGROUND;
        visuals.window_fill = PANEL;
        visuals.window_stroke = Stroke::new(1.0, BORDER);
        visuals.extreme_bg_color = BACKGROUND;
        visuals.faint_bg_color = CARD;
        visuals.selection.bg_fill = Color32::from_rgb(45, 82, 124);
        visuals.selection.stroke = Stroke::new(1.0, ACCENT);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
        for (widget, fill, border) in [
            (&mut visuals.widgets.inactive, CARD, BORDER),
            (
                &mut visuals.widgets.hovered,
                Color32::from_rgb(48, 57, 69),
                Color32::from_rgb(100, 117, 138),
            ),
            (
                &mut visuals.widgets.active,
                Color32::from_rgb(44, 67, 92),
                ACCENT,
            ),
            (&mut visuals.widgets.open, BAR, BORDER),
        ] {
            widget.bg_fill = fill;
            widget.weak_bg_fill = fill;
            widget.bg_stroke = Stroke::new(1.0, border);
            widget.fg_stroke = Stroke::new(1.0, TEXT);
            widget.corner_radius = CornerRadius::same(5);
            widget.expansion = 0.0;
        }
    });
}
