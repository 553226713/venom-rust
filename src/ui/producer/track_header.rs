use eframe::egui::{self, Align2, Color32, CursorIcon, Rect, Sense, Stroke, pos2, vec2};
use venom::localization::tr;
use venom::{
    model::{ProjectLayer, TrackColor},
    producer::TrackEdit,
};

use super::{theme, timeline_command::TimelineCommand};

pub struct TrackHeader;

impl TrackHeader {
    pub fn draw(
        ui: &egui::Ui,
        rect: Rect,
        track: &ProjectLayer,
        active: bool,
        solo: bool,
    ) -> (egui::Response, Option<TimelineCommand>) {
        let mid = rect.center().y;
        let mut command = None;
        let painter = ui.painter();
        let header_action = |action| {
            Some(TimelineCommand::EditTrack {
                id: track.id.clone(),
                action,
            })
        };
        let left = rect.left() + 9.0;
        let chip = |x| Rect::from_center_size(pos2(x, mid), vec2(18.0, 19.0));
        let collapse = ui
            .interact(
                chip(left),
                ui.scope_id().with((&track.id, "collapse")),
                Sense::click(),
            )
            .on_hover_text(if track.settings.collapsed {
                tr("Expand track")
            } else {
                tr("Collapse track")
            });
        let spoke = collapse.rect.center();
        let points = if track.settings.collapsed {
            [
                spoke + vec2(-2.0, -4.0),
                spoke + vec2(2.0, 0.0),
                spoke + vec2(-2.0, 4.0),
            ]
        } else {
            [
                spoke + vec2(-4.0, -2.0),
                spoke + vec2(0.0, 2.0),
                spoke + vec2(4.0, -2.0),
            ]
        };
        painter.add(egui::Shape::line(
            points.to_vec(),
            Stroke::new(1.25, theme::MUTED),
        ));
        if collapse.clicked() {
            command = header_action(TrackEdit::SetCollapsed(!track.settings.collapsed));
        }

        let color = track.settings.color.map_or(theme::BORDER, Self::color);
        painter.rect_filled(
            Rect::from_center_size(pos2(left + 13.0, mid), vec2(3.0, 14.0)),
            1.0,
            color,
        );
        let name_rect = Rect::from_min_max(
            pos2(left + 20.0, rect.top()),
            pos2(rect.right() - 59.0, rect.bottom()),
        );
        painter.with_clip_rect(name_rect).text(
            name_rect.left_center(),
            Align2::LEFT_CENTER,
            &track.name,
            theme::semibold(12.0),
            if active {
                theme::ACCENT
            } else if track.settings.hidden {
                theme::MUTED
            } else {
                theme::TEXT
            },
        );
        let sense = if track.settings.locked {
            Sense::click()
        } else {
            Sense::click_and_drag()
        };
        let label = ui.interact(
            name_rect,
            ui.scope_id().with(("timeline_track", &track.id)),
            sense,
        );
        let label = if track.settings.locked {
            label.on_hover_text(tr("Track locked"))
        } else {
            label
                .on_hover_cursor(CursorIcon::Grab)
                .on_hover_text(&track.name)
        };
        let eye = Self::control(
            ui,
            chip(rect.right() - 49.0),
            track,
            "eye",
            if track.settings.hidden {
                tr("Show track in programme")
            } else {
                tr("Hide track from programme")
            },
            track.settings.hidden,
        );
        if eye.clicked() {
            command = header_action(TrackEdit::SetHidden(!track.settings.hidden));
        }
        let solo_button = Self::control(
            ui,
            chip(rect.right() - 29.0),
            track,
            "solo",
            if solo {
                tr("Exit solo preview")
            } else if track.settings.hidden {
                tr("Show track before soloing")
            } else {
                tr("Solo track in preview")
            },
            solo,
        );
        if solo_button.clicked() && !track.settings.hidden {
            command = Some(TimelineCommand::SoloTrack(track.id.clone()));
        }
        let lock = Self::control(
            ui,
            chip(rect.right() - 9.0),
            track,
            "lock",
            if track.settings.locked {
                tr("Unlock track")
            } else {
                tr("Lock track edits")
            },
            track.settings.locked,
        );
        if lock.clicked() {
            command = header_action(TrackEdit::SetLocked(!track.settings.locked));
        }
        (label, command)
    }

    fn control(
        ui: &egui::Ui,
        rect: Rect,
        track: &ProjectLayer,
        icon: &str,
        hint: &str,
        active: bool,
    ) -> egui::Response {
        let response = ui
            .interact(rect, ui.scope_id().with((&track.id, icon)), Sense::click())
            .on_hover_text(hint);
        let painter = ui.painter();
        if response.hovered() || active {
            painter.rect_filled(
                rect,
                3.0,
                if active {
                    theme::ACCENT.linear_multiply(0.19)
                } else {
                    theme::CARD
                },
            );
        }
        let center = rect.center();
        let color = if active { theme::ACCENT } else { theme::MUTED };
        let stroke = Stroke::new(1.1, color);
        match icon {
            "eye" => {
                let contour = [
                    (-6., 0.),
                    (-3., -3.),
                    (3., -3.),
                    (6., 0.),
                    (3., 3.),
                    (-3., 3.),
                    (-6., 0.),
                ]
                .map(|(x, y)| center + vec2(x, y));
                painter.add(egui::Shape::line(contour.to_vec(), stroke));
                if active {
                    painter.line_segment([center + vec2(-5., 4.), center + vec2(5., -4.)], stroke);
                } else {
                    painter.circle_filled(center, 1.5, color);
                }
            }
            "solo" => {
                painter.text(
                    center,
                    Align2::CENTER_CENTER,
                    "S",
                    theme::semibold(10.),
                    color,
                );
            }
            _ => {
                painter.rect_stroke(
                    Rect::from_center_size(center + vec2(0., 2.), vec2(9., 7.)),
                    1.,
                    stroke,
                    egui::StrokeKind::Inside,
                );
                let shackle_x = if active { 0. } else { 2. };
                painter.add(egui::Shape::line(
                    [
                        (shackle_x - 2.5, -1.),
                        (shackle_x - 2.5, -4.),
                        (shackle_x + 2.5, -4.),
                        (shackle_x + 2.5, -1.),
                    ]
                    .map(|(x, y)| center + vec2(x, y))
                    .to_vec(),
                    stroke,
                ));
            }
        }
        response
    }

    pub fn color(color: TrackColor) -> Color32 {
        match color {
            TrackColor::Blue => Color32::from_rgb(104, 169, 250),
            TrackColor::Teal => Color32::from_rgb(77, 206, 201),
            TrackColor::Green => Color32::from_rgb(105, 198, 136),
            TrackColor::Amber => Color32::from_rgb(225, 171, 91),
            TrackColor::Rose => Color32::from_rgb(231, 125, 153),
            TrackColor::Violet => Color32::from_rgb(172, 140, 235),
        }
    }
}
