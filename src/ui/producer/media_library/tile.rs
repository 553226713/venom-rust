use std::path::Path;

use eframe::egui::{self, Align2, Color32, FontId, Rect, Stroke, StrokeKind, pos2, vec2};
use venom::{
    asset_manager::{AssetHealth, AssetStatus},
    localization::tr,
    model::ProjectAsset,
};

use super::{MediaAction, MediaDrag, asset_details::health_label, format, posters::Posters, theme};

pub(super) struct Tile<'a> {
    pub asset: &'a ProjectAsset,
    pub status: &'a AssetStatus,
    pub path: &'a Path,
    pub poster_path: Option<&'a Path>,
    pub selected: bool,
    pub enabled: bool,
    pub width: f32,
}

pub(super) fn draw_tile(
    ui: &mut egui::Ui,
    posters: &mut Posters,
    tile: Tile<'_>,
    actions: &mut Vec<MediaAction>,
) -> bool {
    const HEIGHT: f32 = 104.0;
    let name = tile.asset.display_name();
    let (rect, response) =
        ui.allocate_exact_size(vec2(tile.width, HEIGHT), egui::Sense::click_and_drag());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, tile.enabled, tile.selected, &name)
    });
    let ready = tile.status.health == AssetHealth::Ready;
    if tile.enabled && ready && tile.asset.is_playable() {
        response.dnd_set_drag_payload(MediaDrag {
            id: tile.asset.id.clone(),
        });
    }
    context_menu(ui, &response, &tile, ready, actions);

    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 5, theme::CARD);
    let poster = Rect::from_min_max(
        rect.min + vec2(4.0, 4.0),
        pos2(rect.right() - 4.0, rect.bottom() - 34.0),
    );
    painter.rect_filled(poster, 2, theme::BACKGROUND);
    if ready
        && let Some(texture) = posters.texture(ui.ctx(), tile.asset, tile.path, tile.poster_path)
    {
        let size = texture.resolution_vec2();
        let fit = (poster.width() / size.x).min(poster.height() / size.y);
        painter.image(
            texture.id(),
            Align2::CENTER_CENTER.align_size_within_rect(size * fit, poster),
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        let (label, color) = if ready {
            (
                tile.asset
                    .content
                    .extension()
                    .unwrap_or("media")
                    .to_uppercase(),
                theme::MUTED,
            )
        } else {
            (health_label(tile.status.health).0.to_owned(), theme::ERROR)
        };
        painter.text(
            poster.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::monospace(11.0),
            color,
        );
    }
    if !ready {
        let (label, color) = health_label(tile.status.health);
        badge(&painter, poster, label, color);
    }
    if tile.status.is_used() {
        badge(&painter, poster, "●", theme::ACCENT);
    }
    let caption = egui::WidgetText::from(name.as_ref()).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        (tile.width - 12.0).max(0.0),
        egui::TextStyle::Body,
    );
    painter.galley(
        pos2(rect.left() + 6.0, rect.bottom() - caption.size().y - 16.0),
        caption,
        theme::TEXT,
    );
    let detail = match (tile.asset.size_bytes, tile.asset.duration()) {
        (Some(size), Some(duration)) => {
            format!("{} · {}", format::bytes(size), format::duration(duration))
        }
        (Some(size), None) => format::bytes(size),
        (None, Some(duration)) => format::duration(duration),
        _ => String::new(),
    };
    painter.text(
        pos2(rect.left() + 6.0, rect.bottom() - 5.0),
        Align2::LEFT_BOTTOM,
        detail,
        FontId::monospace(9.0),
        theme::MUTED,
    );
    painter.rect_stroke(
        rect,
        5,
        Stroke::new(
            if tile.selected { 2.0 } else { 1.0 },
            if tile.selected || response.hovered() {
                theme::ACCENT
            } else {
                theme::BORDER
            },
        ),
        StrokeKind::Inside,
    );
    let mut tooltip = format!("{}\n{}", tile.asset.name, tile.path.display());
    if let Some(detail) = &tile.status.detail {
        tooltip.push('\n');
        tooltip.push_str(detail);
    }
    if !tile.asset.is_playable() {
        tooltip.push('\n');
        tooltip.push_str(tr("Not playable on the timeline"));
    }
    response.on_hover_text(tooltip).clicked()
}

fn context_menu(
    _ui: &mut egui::Ui,
    response: &egui::Response,
    tile: &Tile<'_>,
    ready: bool,
    actions: &mut Vec<MediaAction>,
) {
    response.context_menu(|ui| {
        if ui
            .add_enabled(tile.enabled && ready, egui::Button::new(tr("Copy media")))
            .clicked()
        {
            actions.push(MediaAction::Copy(tile.asset.id.clone()));
            ui.close();
        }
        if ui
            .add_enabled(tile.enabled, egui::Button::new(tr("Locate…")))
            .clicked()
        {
            actions.push(MediaAction::Relink(tile.asset.id.clone()));
            ui.close();
        }
        if ui
            .add_enabled(tile.enabled, egui::Button::new(tr("Replace…")))
            .clicked()
        {
            actions.push(MediaAction::Replace(tile.asset.id.clone()));
            ui.close();
        }
        if ui
            .add_enabled(
                tile.enabled && !tile.status.is_used(),
                egui::Button::new(tr("Remove")),
            )
            .clicked()
        {
            actions.push(MediaAction::Remove {
                ids: vec![tile.asset.id.clone()],
            });
            ui.close();
        }
    });
}

fn badge(painter: &egui::Painter, poster: Rect, label: &str, color: Color32) {
    let galley =
        painter.layout_no_wrap(label.to_owned(), FontId::monospace(9.0), theme::BACKGROUND);
    let rect = Rect::from_min_size(
        pos2(poster.right() - galley.size().x - 8.0, poster.top() + 3.0),
        galley.size() + vec2(6.0, 3.0),
    );
    painter.rect_filled(rect, 3, color);
    painter.galley(rect.min + vec2(3.0, 1.0), galley, theme::BACKGROUND);
}
