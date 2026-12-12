use eframe::egui::{self, Color32, FontId, Rect, RichText, Stroke, pos2, vec2};
use venom::{
    asset_manager::Publication,
    localization::{message, tr},
};

use crate::theme;

use super::PublicationCenter;
use super::format::{relative_time, size_text};

const ROW_HEIGHT: f32 = 26.0;
const HEADER_HEIGHT: f32 = 21.0;
const TABLE_PAD: f32 = 8.0;
const COLUMN_GAP: f32 = 12.0;
const VERSION_WIDTH: f32 = 52.0;
const TIME_WIDTH: f32 = 72.0;
const ASSETS_WIDTH: f32 = 36.0;
const SIZE_WIDTH: f32 = 64.0;
const STATUS_WIDTH: f32 = 72.0;

struct Columns {
    version: f32,
    label: f32,
    time: f32,
    assets: f32,
    size: f32,
    status: f32,
    label_width: f32,
}

impl PublicationCenter {
    pub(super) fn table(&mut self, ui: &mut egui::Ui) {
        if self.index.publications.is_empty() {
            ui.add_space(4.0);
            ui.label(
                RichText::new(tr("No publications yet"))
                    .font(FontId::proportional(12.0))
                    .color(theme::TEXT),
            );
            ui.label(
                RichText::new(tr("Publish the project to create the first version."))
                    .font(FontId::proportional(11.0))
                    .color(theme::MUTED),
            );
            return;
        }

        let publications: Vec<Publication> = self.index.newest_first().cloned().collect();
        let max_height = (ui.ctx().content_rect().height() - 300.0).clamp(80.0, 300.0);
        let scrolls = publications.len() as f32 * ROW_HEIGHT > max_height;
        let header_width = ui.available_width() - if scrolls { 8.0 } else { 0.0 };
        let (header_rect, _) =
            ui.allocate_exact_size(vec2(header_width, HEADER_HEIGHT), egui::Sense::hover());
        let columns = columns(header_rect);
        let header_font = FontId::proportional(10.5);
        paint_cell(
            ui,
            header_rect,
            columns.version,
            VERSION_WIDTH,
            tr("Version"),
            header_font.clone(),
            theme::MUTED,
        );
        paint_cell(
            ui,
            header_rect,
            columns.label,
            columns.label_width,
            tr("Label"),
            header_font.clone(),
            theme::MUTED,
        );
        paint_cell(
            ui,
            header_rect,
            columns.time,
            TIME_WIDTH,
            tr("Created at"),
            header_font.clone(),
            theme::MUTED,
        );
        paint_cell(
            ui,
            header_rect,
            columns.assets,
            ASSETS_WIDTH,
            tr("Assets"),
            header_font.clone(),
            theme::MUTED,
        );
        paint_cell(
            ui,
            header_rect,
            columns.size,
            SIZE_WIDTH,
            tr("Package"),
            header_font.clone(),
            theme::MUTED,
        );
        paint_cell(
            ui,
            header_rect,
            columns.status,
            STATUS_WIDTH,
            tr("Status"),
            header_font,
            theme::MUTED,
        );

        egui::ScrollArea::vertical()
            .id_salt("publication-versions")
            .max_height(max_height)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                for publication in &publications {
                    let active = self.index.active == Some(publication.revision);
                    self.table_row(ui, publication, active);
                }
            });
    }

    fn table_row(&mut self, ui: &mut egui::Ui, publication: &Publication, active: bool) {
        let width = ui.available_width();
        let (rect, response) =
            ui.allocate_exact_size(vec2(width, ROW_HEIGHT), egui::Sense::click());
        let selected = self.selected == Some(publication.revision);
        let painter = ui.painter();
        if selected {
            painter.rect_filled(rect, 3.0, Color32::from_rgb(34, 45, 58));
        } else if response.hovered() {
            painter.rect_filled(rect, 3.0, Color32::from_rgb(28, 33, 40));
        }
        painter.hline(
            rect.x_range(),
            rect.bottom() - 0.5,
            Stroke::new(1.0, Color32::from_rgb(37, 42, 50)),
        );
        if selected {
            painter.rect_filled(
                Rect::from_min_size(
                    pos2(rect.left(), rect.top() + 4.0),
                    vec2(2.0, rect.height() - 8.0),
                ),
                1.0,
                theme::ACCENT,
            );
        }

        let columns = columns(rect);
        paint_cell(
            ui,
            rect,
            columns.version,
            VERSION_WIDTH,
            &format!("{:06}", publication.revision),
            theme::semibold(12.0),
            if active { theme::GOOD } else { theme::TEXT },
        );
        let (label, label_color) = match &publication.label {
            Some(label) => (label.as_str(), theme::TEXT),
            None => (tr("Untitled"), theme::MUTED),
        };
        paint_cell(
            ui,
            rect,
            columns.label,
            columns.label_width,
            label,
            FontId::proportional(12.0),
            label_color,
        );
        paint_cell(
            ui,
            rect,
            columns.time,
            TIME_WIDTH,
            &relative_time(publication.created_at),
            FontId::proportional(11.0),
            theme::MUTED,
        );
        paint_cell(
            ui,
            rect,
            columns.assets,
            ASSETS_WIDTH,
            &publication.asset_count.to_string(),
            FontId::proportional(11.0),
            theme::MUTED,
        );
        paint_cell(
            ui,
            rect,
            columns.size,
            SIZE_WIDTH,
            &size_text(publication.package_size_bytes),
            FontId::proportional(11.0),
            theme::MUTED,
        );
        let status_color = if active { theme::GOOD } else { theme::MUTED };
        {
            let painter = ui.painter();
            painter.circle_filled(
                pos2(columns.status + 3.0, rect.center().y),
                3.0,
                status_color,
            );
        }
        paint_cell(
            ui,
            rect,
            columns.status + 10.0,
            STATUS_WIDTH - 10.0,
            if active {
                tr("Broadcasting")
            } else {
                tr("Ready")
            },
            FontId::proportional(11.0),
            status_color,
        );

        let package = size_text(publication.package_size_bytes);
        let media = size_text(publication.media_size_bytes);
        let response = response.on_hover_text(message(
            "Package {package} · referenced media {media} (not copied)",
            &[("package", &package), ("media", &media)],
        ));
        if response.clicked() {
            self.selected = Some(publication.revision);
            self.confirm_delete = None;
            self.confirm_prune = false;
            self.label = publication.label.clone().unwrap_or_default();
            self.error = None;
            self.notice = None;
        }
        response.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
}

fn columns(rect: Rect) -> Columns {
    let version = rect.left() + TABLE_PAD;
    let status = rect.right() - TABLE_PAD - STATUS_WIDTH;
    let size = status - COLUMN_GAP - SIZE_WIDTH;
    let assets = size - COLUMN_GAP - ASSETS_WIDTH;
    let time = assets - COLUMN_GAP - TIME_WIDTH;
    let label = version + VERSION_WIDTH + COLUMN_GAP;
    Columns {
        version,
        label,
        time,
        assets,
        size,
        status,
        label_width: (time - COLUMN_GAP - label).max(40.0),
    }
}

fn paint_cell(
    ui: &egui::Ui,
    rect: Rect,
    x: f32,
    width: f32,
    text: &str,
    font: FontId,
    color: Color32,
) {
    if text.is_empty() || width <= 1.0 {
        return;
    }
    let painter = ui.painter();
    let text = fit_text(painter, text, &font, width);
    let galley = painter.layout_no_wrap(text, font, color);
    let y = rect.center().y - galley.size().y * 0.5;
    painter
        .with_clip_rect(Rect::from_min_max(
            pos2(x, rect.top()),
            pos2(x + width, rect.bottom()),
        ))
        .galley(pos2(x, y), galley, color);
}

fn fit_text(painter: &egui::Painter, text: &str, font: &FontId, max_width: f32) -> String {
    if painter
        .layout_no_wrap(text.to_owned(), font.clone(), Color32::WHITE)
        .size()
        .x
        <= max_width
    {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut low = 0;
    let mut high = chars.len();
    while low < high {
        let middle = (low + high).div_ceil(2);
        let mut candidate: String = chars[..middle].iter().collect();
        candidate.push('…');
        if painter
            .layout_no_wrap(candidate, font.clone(), Color32::WHITE)
            .size()
            .x
            <= max_width
        {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    let mut candidate: String = chars[..low].iter().collect();
    candidate.push('…');
    candidate
}
