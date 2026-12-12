use eframe::egui::{self, Rect, Sense, Stroke, pos2, vec2};
use venom::localization::tr;
use venom::{
    model::{Project, ShowSection, TimelineMarker},
    producer::{SectionEdit, TimelineAnnotation},
};

use super::{
    marker_rename::MarkerRename, selection::SelectionTarget, theme,
    timeline_command::TimelineCommand, timeline_interaction::TimelineInteraction, timeline_menus,
    timeline_window::TimelineWindow,
};

#[derive(Default)]
pub struct TimelineAnnotations {
    renaming: Option<MarkerRename>,
    drag: Option<(String, u64)>,
}

impl TimelineAnnotations {
    pub fn dialog(&mut self, ctx: &egui::Context, interaction: &mut TimelineInteraction) {
        let Some(rename) = &mut self.renaming else {
            return;
        };
        let (close, action) = rename.show(ctx);
        if close {
            self.renaming = None;
        }
        if let Some(action) = action {
            interaction.command = Some(TimelineCommand::Annotate(action));
        }
    }

    pub fn controls(
        &mut self,
        ui: &mut egui::Ui,
        project: &Project,
        frame: u64,
        interaction: &mut TimelineInteraction,
    ) {
        let duration = project.duration_frames();
        ui.menu_button(tr("Markers"), |ui| {
            if timeline_menus::item(ui, tr("Add marker at playhead"), duration > 0) {
                interaction.command = Some(TimelineCommand::Annotate(
                    TimelineAnnotation::AddMarker(frame),
                ));
            }
            if project.timeline_settings.markers.is_empty() {
                ui.weak(tr("No markers"));
            }
            for marker in &project.timeline_settings.markers {
                ui.push_id(&marker.id, |ui| {
                    ui.menu_button(format!("{} · {}", marker.name, marker.frame), |ui| {
                        self.marker_menu(ui, marker, duration, interaction);
                    });
                });
            }
        })
        .response
        .on_hover_text(tr("Add, jump to, rename or delete a timeline marker"));
        let settings = &project.timeline_settings;
        let looping = settings.loop_range(duration).is_some();
        let response = ui
            .add_enabled(duration > 0, egui::Button::selectable(looping, tr("Loop")))
            .on_hover_text(tr(
                "Repeat work area or entire programme. Right-click for range options.",
            ));
        if response.clicked() {
            interaction.command = Some(TimelineCommand::Annotate(TimelineAnnotation::SetLoop(
                !settings.looping,
            )));
        }
        response.context_menu(|ui| Self::range_menu(ui, project, frame, interaction));
        ui.menu_button(tr("Range"), |ui| {
            Self::range_menu(ui, project, frame, interaction)
        });
    }

    fn marker_menu(
        &mut self,
        ui: &mut egui::Ui,
        marker: &TimelineMarker,
        duration: u64,
        interaction: &mut TimelineInteraction,
    ) {
        if timeline_menus::item(ui, tr("Go to marker"), duration > 0) {
            interaction.seek = Some(marker.frame.min(duration.saturating_sub(1)));
        }
        if timeline_menus::item(ui, tr("Rename marker…"), true) {
            self.renaming = Some(MarkerRename::new(marker));
            ui.ctx().request_repaint();
        }
        if timeline_menus::item(ui, tr("Delete marker"), true) {
            interaction.command = Some(TimelineCommand::Annotate(
                TimelineAnnotation::RemoveMarker(marker.id.clone()),
            ));
        }
    }

    fn section_menu(
        ui: &mut egui::Ui,
        section: &ShowSection,
        duration: u64,
        interaction: &mut TimelineInteraction,
    ) {
        if timeline_menus::item(
            ui,
            tr("Go to section start"),
            section.start_frame < duration,
        ) {
            interaction.seek = Some(section.start_frame);
        }
        if timeline_menus::item(ui, tr("Edit section…"), true) {
            interaction.command = Some(TimelineCommand::InspectSection(section.id.clone()));
        }
        if timeline_menus::item(ui, tr("Delete section"), true) {
            interaction.command = Some(TimelineCommand::EditSection(SectionEdit::Delete(
                section.id.clone(),
            )));
        }
    }

    pub fn section_controls(
        ui: &mut egui::Ui,
        project: &Project,
        frame: u64,
        interaction: &mut TimelineInteraction,
    ) {
        let duration = project.duration_frames();
        ui.menu_button(tr("Sections"), |ui| {
            if timeline_menus::item(ui, tr("Add section at playhead"), frame < duration) {
                interaction.command = Some(TimelineCommand::EditSection(SectionEdit::Add(frame)));
            }
            if project.timeline_settings.sections.is_empty() {
                ui.weak(tr("No sections"));
            }
            for section in &project.timeline_settings.sections {
                ui.push_id(&section.id, |ui| {
                    ui.menu_button(
                        format!("{} · {}", section.name, section.start_frame),
                        |ui| {
                            Self::section_menu(ui, section, duration, interaction);
                        },
                    );
                });
            }
        })
        .response
        .on_hover_text(tr("Add, jump to, edit or delete a programme section"));
    }

    pub fn range_menu(
        ui: &mut egui::Ui,
        project: &Project,
        frame: u64,
        interaction: &mut TimelineInteraction,
    ) {
        let duration = project.duration_frames();
        let area = project.timeline_settings.work_area;
        let header = area.map_or(tr("Work area").into(), |range| {
            venom::localization::message(
                "Work area · {start}–{end}",
                &[("start", &range.start), ("end", &(range.end - 1))],
            )
        });
        timeline_menus::title(ui, &header);
        for (label, action, enabled) in [
            (
                tr("Set In here"),
                TimelineAnnotation::SetIn(frame),
                frame < duration,
            ),
            (
                tr("Set Out here"),
                TimelineAnnotation::SetOut(frame.saturating_add(1)),
                frame < duration,
            ),
            (
                tr("Clear work area"),
                TimelineAnnotation::ClearRange,
                area.is_some(),
            ),
        ] {
            if timeline_menus::item(ui, label, enabled) {
                interaction.command = Some(TimelineCommand::Annotate(action));
            }
        }
    }

    pub fn draw(
        &mut self,
        ui: &egui::Ui,
        project: &Project,
        ruler: Rect,
        lanes: Rect,
        window: TimelineWindow,
        interaction: &mut TimelineInteraction,
    ) {
        let duration = project.duration_frames();
        let area = project
            .timeline_settings
            .work_area
            .and_then(|area| area.bounded(duration))
            .or_else(|| project.timeline_settings.loop_range(duration));
        let left = ruler.left();
        let time_x = |frame| left + window.fraction(frame) as f32 * ruler.width();
        let painter = ui.painter().with_clip_rect(lanes);
        if let Some(range) = area {
            let start = time_x(range.start);
            let end = time_x(range.end);
            let band =
                Rect::from_min_max(pos2(start, ruler.bottom() - 3.0), pos2(end, ruler.bottom()));
            let color = theme::ACCENT.linear_multiply(if project.timeline_settings.looping {
                0.8
            } else {
                0.32
            });
            painter.rect_filled(band.intersect(ruler), 0.0, color);
        }
        let marker_painter = painter.with_clip_rect(ruler);
        let sections = &project.timeline_settings.sections;
        for (index, section) in sections.iter().enumerate() {
            let x = time_x(section.start_frame);
            if !ruler.x_range().contains(x) {
                continue;
            }
            painter.vline(
                x,
                lanes.y_range(),
                Stroke::new(1.0, theme::ACCENT.gamma_multiply(0.45)),
            );
            let pos = pos2(x + 4.0, ruler.top() + 1.0);
            let label = marker_painter.layout_no_wrap(
                section.name.clone(),
                egui::FontId::proportional(10.0),
                theme::ACCENT,
            );
            let end = sections.get(index + 1).map_or(ruler.right(), |next| {
                time_x(next.start_frame).min(ruler.right())
            });
            let handle = Rect::from_min_max(
                pos2(x - 3.0, ruler.top()),
                pos2(
                    (pos.x + label.size().x + 3.0).min(end).max(x + 1.0),
                    ruler.top() + 14.0,
                ),
            )
            .intersect(ruler);
            let response = ui
                .interact(
                    handle,
                    ui.scope_id().with(("section", &section.id)),
                    Sense::click(),
                )
                .on_hover_text(format!(
                    "Section · {} · frame {}\nRight-click to edit or delete",
                    section.name, section.start_frame
                ));
            if response.clicked() && section.start_frame < duration {
                interaction.selection = Some(SelectionTarget::Section(section.id.clone()));
                interaction.seek = Some(section.start_frame);
            }
            response.context_menu(|ui| {
                timeline_menus::title(ui, &section.name);
                Self::section_menu(ui, section, duration, interaction);
            });
            marker_painter
                .with_clip_rect(handle)
                .galley(pos, label, theme::ACCENT);
        }
        for marker in &project.timeline_settings.markers {
            let x = time_x(marker.frame);
            let dragging = self.drag.as_ref().filter(|(id, _)| *id == marker.id);
            if !ruler.x_range().contains(x) && dragging.is_none() {
                continue;
            }
            let label = marker_painter.layout_no_wrap(
                marker.name.clone(),
                theme::semibold(10.0),
                theme::WARNING,
            );
            let handle = Rect::from_min_max(
                pos2(x - 5.0, ruler.bottom() - 15.0),
                pos2(x + label.size().x + 9.0, ruler.bottom() - 1.0),
            )
            .intersect(ruler);
            let response = ui
                .interact(
                    handle,
                    ui.scope_id().with(("marker", &marker.id)),
                    Sense::click_and_drag(),
                )
                .on_hover_text(venom::localization::message(
                    "Marker · {name} · frame {frame}\nRight-click to rename or delete",
                    &[("name", &marker.name), ("frame", &marker.frame)],
                ));
            if let Some(pos) = response.interact_pointer_pos()
                && (response.dragged() || response.drag_stopped())
            {
                let next = window
                    .frame_at(f64::from((pos.x - left) / ruler.width()))
                    .min(duration.saturating_sub(1));
                if response.drag_stopped() {
                    self.drag = None;
                    interaction.command =
                        Some(TimelineCommand::Annotate(TimelineAnnotation::MoveMarker {
                            id: marker.id.clone(),
                            frame: next,
                        }));
                    interaction.seek = Some(next);
                } else {
                    self.drag = Some((marker.id.clone(), next));
                }
            } else if response.clicked() {
                interaction.selection = Some(SelectionTarget::Marker(marker.id.clone()));
                interaction.seek = Some(marker.frame.min(duration.saturating_sub(1)));
            }
            response.context_menu(|ui| {
                timeline_menus::title(ui, &marker.name);
                self.marker_menu(ui, marker, duration, interaction);
            });
            let x = self
                .drag
                .as_ref()
                .filter(|(id, _)| *id == marker.id)
                .map_or(x, |(_, at)| time_x(*at));
            let flag = pos2(x, ruler.bottom() - 9.0);
            marker_painter.add(egui::Shape::convex_polygon(
                vec![
                    flag + vec2(-4., -4.),
                    flag + vec2(4., -4.),
                    flag + vec2(4., 1.),
                    flag + vec2(0., 5.),
                    flag + vec2(-4., 1.),
                ],
                theme::WARNING,
                Stroke::NONE,
            ));
            let label_pos = flag + vec2(6.0, -label.size().y / 2.0);
            marker_painter.galley(label_pos, label, theme::WARNING);
            painter.vline(
                x,
                ruler.bottom()..=lanes.bottom(),
                Stroke::new(1.0, theme::WARNING.linear_multiply(0.22)),
            );
        }
        if ui.input(|input| !input.pointer.primary_down()) {
            self.drag = None;
        }
    }
}
