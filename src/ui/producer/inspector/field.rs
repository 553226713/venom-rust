#![allow(dead_code)]

use std::num::NonZeroU32;

use eframe::egui::{self, DragValue, Response, RichText, Ui};
use venom::localization::tr;

use crate::theme;

pub fn label(ui: &mut Ui, text: &str) -> Response {
    ui.label(theme::muted(text))
}

pub fn text(ui: &mut Ui, label_text: &str, value: &mut String) -> Response {
    if ui.available_width() >= 250.0 {
        ui.horizontal(|ui| {
            let label = ui.add_sized(
                [96.0, 24.0],
                egui::Label::new(theme::muted(label_text)).truncate(),
            );
            ui.add(
                egui::TextEdit::singleline(value)
                    .desired_width(ui.available_width())
                    .hint_text(label_text),
            )
            .labelled_by(label.id)
        })
        .inner
    } else {
        let label = ui.label(theme::muted(label_text));
        ui.add(
            egui::TextEdit::singleline(value)
                .desired_width(ui.available_width())
                .hint_text(label_text),
        )
        .labelled_by(label.id)
    }
}

pub fn number_u64(ui: &mut Ui, label_text: &str, value: &mut u64) -> Response {
    ui.horizontal(|ui| {
        let label = inline_label(ui, label_text);
        ui.add(DragValue::new(value).speed(1.0))
            .labelled_by(label.id)
    })
    .inner
}

pub fn number_u32(ui: &mut Ui, label_text: &str, value: &mut u32) -> Response {
    ui.horizontal(|ui| {
        let label = inline_label(ui, label_text);
        ui.add(DragValue::new(value).speed(1.0))
            .labelled_by(label.id)
    })
    .inner
}

pub fn number_nonzero(ui: &mut Ui, label_text: &str, value: &mut NonZeroU32) -> Response {
    ui.horizontal(|ui| {
        let label = inline_label(ui, label_text);
        ui.add(DragValue::new(value).speed(1.0))
            .labelled_by(label.id)
    })
    .inner
}

pub fn pair_u64(
    ui: &mut Ui,
    left_label: &str,
    left: &mut u64,
    right_label: &str,
    right: &mut u64,
) -> (Response, Response) {
    let width = ((ui.available_width() - 8.0) * 0.5).max(64.0);
    ui.horizontal(|ui| {
        let left = ui.add_sized(
            [width, 24.0],
            DragValue::new(left)
                .speed(1.0)
                .prefix(format!("{left_label} ")),
        );
        let right = ui.add_sized(
            [width, 24.0],
            DragValue::new(right)
                .speed(1.0)
                .prefix(format!("{right_label} ")),
        );
        (left, right)
    })
    .inner
}

pub fn pair_i32(
    ui: &mut Ui,
    left_label: &str,
    left: &mut i32,
    right_label: &str,
    right: &mut i32,
) -> (Response, Response) {
    let width = ((ui.available_width() - 8.0) * 0.5).max(64.0);
    ui.horizontal(|ui| {
        let left = ui.add_sized(
            [width, 24.0],
            DragValue::new(left)
                .speed(1.0)
                .prefix(format!("{left_label} ")),
        );
        let right = ui.add_sized(
            [width, 24.0],
            DragValue::new(right)
                .speed(1.0)
                .prefix(format!("{right_label} ")),
        );
        (left, right)
    })
    .inner
}

pub fn pair_f32(
    ui: &mut Ui,
    left_label: &str,
    left: &mut f32,
    right_label: &str,
    right: &mut f32,
) -> (Response, Response) {
    let width = ((ui.available_width() - 8.0) * 0.5).max(64.0);
    ui.horizontal(|ui| {
        let left = ui.add_sized(
            [width, 24.0],
            DragValue::new(left)
                .speed(0.001)
                .fixed_decimals(4)
                .range(-0.5..=1.5)
                .prefix(format!("{left_label} ")),
        );
        let right = ui.add_sized(
            [width, 24.0],
            DragValue::new(right)
                .speed(0.001)
                .fixed_decimals(4)
                .range(-0.5..=1.5)
                .prefix(format!("{right_label} ")),
        );
        (left, right)
    })
    .inner
}

pub fn pair_nonzero(
    ui: &mut Ui,
    left_label: &str,
    left: &mut NonZeroU32,
    right_label: &str,
    right: &mut NonZeroU32,
) -> (Response, Response) {
    let width = ((ui.available_width() - 8.0) * 0.5).max(64.0);
    ui.horizontal(|ui| {
        let left = ui.add_sized(
            [width, 24.0],
            DragValue::new(left)
                .speed(1.0)
                .prefix(format!("{left_label} ")),
        );
        let right = ui.add_sized(
            [width, 24.0],
            DragValue::new(right)
                .speed(1.0)
                .prefix(format!("{right_label} ")),
        );
        (left, right)
    })
    .inner
}

pub fn segmented<T: Copy + PartialEq>(
    ui: &mut Ui,
    value: &mut T,
    options: &[(T, &'static str)],
) -> bool {
    let mut changed = false;
    let width = ((ui.available_width() - 8.0 * options.len().saturating_sub(1) as f32)
        / options.len().max(1) as f32)
        .max(42.0);
    ui.horizontal(|ui| {
        for (option, text) in options {
            if ui
                .add_sized(
                    [width, 24.0],
                    egui::Button::selectable(*value == *option, *text),
                )
                .clicked()
            {
                *value = *option;
                changed = true;
            }
        }
    });
    changed
}

pub fn commit(response: &Response, changed: bool) -> bool {
    changed
        && (response.drag_stopped()
            || response.lost_focus()
            || response
                .ctx
                .input(|input| input.key_pressed(egui::Key::Enter)))
}

pub fn action(ui: &mut Ui, text: &str, enabled: bool) -> bool {
    ui.add_enabled(enabled, egui::Button::new(text)).clicked()
}

pub fn reset(ui: &mut Ui, enabled: bool) -> bool {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.add_enabled(enabled, egui::Button::new(tr("Reset")).frame(false))
            .clicked()
    })
    .inner
}

pub fn badge(text: impl Into<String>, color: egui::Color32) -> RichText {
    RichText::new(text.into())
        .font(theme::semibold(10.0))
        .color(color)
}

fn inline_label(ui: &mut Ui, text: &str) -> Response {
    let width = (ui.available_width() * 0.36).clamp(72.0, 96.0);
    ui.add_sized(
        [width, 24.0],
        egui::Label::new(theme::muted(text)).truncate(),
    )
}
