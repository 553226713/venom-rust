use super::coverage::{self, CoverageDrag};
use super::drag_target::DragTarget;
use super::projector_gizmo::{self, ProjectorDrag};
use super::{
    SceneEdit, SceneObject, SceneView, ScreenEdit, StageAction, Tool, theme, transform::Transform,
};
use eframe::egui::{self, Key, PointerButton, Pos2, Rect, Response, Stroke, Ui, Vec2, pos2, vec2};
use glam::{Vec3, vec3};
use venom::model::StageOutput;

impl SceneView {
    fn handles(&self, ui: &Ui, rect: Rect, pos: Option<Pos2>) -> Option<Vec2> {
        let bounds = self.bounds?;
        let map =
            egui::emath::RectTransform::from_to(Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)), rect);
        let b = Rect::from_min_max(map * bounds.min, map * bounds.max);
        let painter = ui.painter_at(rect);
        painter.rect_stroke(
            b,
            0,
            Stroke::new(1., theme::ACCENT),
            egui::StrokeKind::Inside,
        );
        let w = b.width().max(12.);
        let h = b.height().max(12.);
        let mut hit = None;
        for (point, axis) in [
            (b.right_center(), vec2(1. / w, 0.)),
            (b.left_center(), vec2(-1. / w, 0.)),
            (b.center_top(), vec2(0., 1. / h)),
            (b.center_bottom(), vec2(0., -1. / h)),
            (b.right_top(), vec2(1. / w, 1. / h)),
            (b.left_top(), vec2(-1. / w, 1. / h)),
            (b.right_bottom(), vec2(1. / w, -1. / h)),
            (b.left_bottom(), vec2(-1. / w, -1. / h)),
        ] {
            let hover = pos.is_some_and(|p| p.distance(point) < 8.);
            painter.rect_filled(
                Rect::from_center_size(point, Vec2::splat(8.)),
                1,
                if hover { theme::WARNING } else { theme::ACCENT },
            );
            if hover {
                hit = Some(axis);
                ui.ctx().set_cursor_icon(if axis.x == 0. {
                    egui::CursorIcon::ResizeVertical
                } else if axis.y == 0. {
                    egui::CursorIcon::ResizeHorizontal
                } else if axis.x * axis.y > 0. {
                    egui::CursorIcon::ResizeNeSw
                } else {
                    egui::CursorIcon::ResizeNwSe
                });
            }
        }
        hit
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn interact(
        &mut self,
        ui: &Ui,
        r: &Response,
        objects: &[SceneObject],
        outputs: &[StageOutput],
        selected: Option<&str>,
        output: Option<&str>,
        editable: bool,
    ) -> Option<StageAction> {
        let rect = r.rect;
        let object = objects.iter().find(|o| Some(o.id.as_str()) == selected);
        let device = outputs.iter().find(|o| {
            Some(o.id.as_str()) == output && o.projector.as_ref().is_some_and(|p| p.enabled)
        });
        let start = editable && r.drag_started_by(PointerButton::Primary);
        let pos = if start {
            ui.input(|i| i.pointer.press_origin())
        } else {
            r.hover_pos()
        };
        let pos = if start || r.clicked() {
            pos
        } else {
            self.pending_pick.as_ref().map(|p| p.pos).or(pos)
        };
        if start && self.tool == Tool::Select && editable {
            let aim = self.aim_handle.as_ref().map(|handle| {
                (
                    handle.id.clone(),
                    handle.screen,
                    handle.target,
                    handle.metres,
                )
            });
            if let Some((id, screen, target, metres)) = aim
                && output == Some(id.as_str())
                && pos.is_some_and(|pos| pos.distance(screen) <= 11.)
                && let Some(selected) = outputs.iter().find(|o| o.id == id)
            {
                self.drag = None;
                self.projector_drag = Some(ProjectorDrag::Aim {
                    output: selected.clone(),
                    origin: pos.unwrap(),
                    target,
                    metres,
                    camera: self.camera,
                });
                return Some(StageAction::Projector(id));
            }
            let zoom = self.zoom_handle.as_ref().map(|handle| {
                (
                    handle.id.clone(),
                    handle.screen,
                    handle.aim_screen,
                    handle.ratio,
                    handle.radius,
                )
            });
            if let Some((id, screen, aim_screen, ratio, radius)) = zoom
                && output == Some(id.as_str())
                && pos.is_some_and(|pos| pos.distance(screen) <= 11.)
                && let Some(selected) = outputs.iter().find(|o| o.id == id)
            {
                self.drag = None;
                self.projector_drag = Some(ProjectorDrag::Zoom {
                    output: selected.clone(),
                    aim_screen,
                    start_ratio: ratio,
                    start_radius: radius,
                });
                return Some(StageAction::Projector(id));
            }
        }
        if start
            && let Tool::PlaceProjector(id) = &self.tool
            && let Some(pos) = pos
            && let Some((origin, direction)) = self.camera.ray(rect, pos)
            && let Some((object, patch, point)) = coverage::raycast(objects, origin, direction)
            && let Some(uv) = coverage::uv_on_patch(&objects[object].patches()[patch], point)
        {
            self.pending_pick = None;
            self.coverage = Some(CoverageDrag {
                output: id.clone(),
                object,
                patch,
                start: uv,
                current: uv,
            });
            return None;
        }
        if self.coverage.is_some() {
            if ui.input(|i| i.key_pressed(Key::Escape)) {
                self.coverage = None;
                return None;
            }
            if let Some(drag) = &mut self.coverage
                && let Some(pos) = ui.input(|i| i.pointer.interact_pos())
                && let Some((origin, direction)) = self.camera.ray(rect, pos)
                && let Some(patch) = objects
                    .get(drag.object)
                    .and_then(|object| object.patches().get(drag.patch).copied())
                && let Some(point) = coverage::plane_hit(&patch, origin, direction)
                && let Some(uv) = coverage::uv_on_patch(&patch, point)
            {
                drag.current = uv;
            }
            if r.drag_stopped_by(PointerButton::Primary) {
                let drag = self.coverage.take().expect("coverage drag");
                let object = objects.get(drag.object)?;
                let patches = object.patches();
                let patch = patches.get(drag.patch)?;
                let Some(output) = outputs.iter().find(|output| output.id == drag.output) else {
                    self.finish_tool();
                    return None;
                };
                let placed = if drag.is_click() {
                    let [u, v, ..] = drag.rect();
                    let point = projector_gizmo::region_quad(patch, [u, v, u, v])[0];
                    projector_gizmo::place_on_object(output, object, point, self.camera)
                } else {
                    let region = drag.snapped_rect(
                        patch,
                        output.width.get() as f32 / output.height.get() as f32,
                    );
                    projector_gizmo::place_region(output, patch, region, self.camera.eye())
                };
                self.finish_tool();
                return placed.map(|mut output| {
                    if let Some(projector) = output.projector.as_mut() {
                        projector.auto_blend = true;
                    }
                    output.calibration = None;
                    StageAction::Screen(Box::new(ScreenEdit::Update(output)))
                });
            }
            return None;
        }
        let handle = if self.survey.is_none() && editable {
            self.handles(ui, rect, pos)
        } else {
            None
        };
        if (r.clicked() || start)
            && let Some(pos) = pos
        {
            self.keyboard = true;
            if self.survey.is_some() && start {
                return None;
            }
            if self.gpu_error.is_none()
                && let Some(view) = &self.viewport
            {
                self.pending_pick =
                    Some(super::pick::Pick::new(view, self.camera, rect, pos, start));
            }
        }
        if let Some(request) = &self.pending_pick {
            let picked = request.poll(self.viewport.as_ref()?, ui.ctx())?;
            let pos = request.pos;
            let start = request.drag && editable && r.dragged_by(PointerButton::Primary);
            self.pending_pick = None;
            if let Some(survey) = &mut self.survey {
                if let (Some(o), Some((_, world))) = (device, picked) {
                    survey.pick(o, world);
                }
                return None;
            }
            if let Tool::PlaceProjector(id) = &self.tool {
                if let Some((index, world)) = picked
                    && let Some(object) = objects.get(index)
                    && let Some(output) = outputs.iter().find(|output| &output.id == id)
                    && let Some(edit) =
                        projector_gizmo::place_on_object(output, object, world, self.camera)
                {
                    self.finish_tool();
                    return Some(StageAction::Screen(Box::new(ScreenEdit::Update(edit))));
                }
                return None;
            }
            let hits: Vec<_> = self
                .projector_labels
                .iter()
                .rev()
                .filter_map(|(i, label)| {
                    let o = outputs.get(*i)?;
                    if !o.visible {
                        return None;
                    }
                    let p = o.projector.as_ref().filter(|p| p.enabled)?;
                    let center = self.camera.project(rect, p.position)?;
                    (center.distance(pos) <= 11. || label.contains(pos)).then_some((o, p.position))
                })
                .collect();
            if handle.is_none()
                && let Some((o, point)) = projector_hit(&hits, output, start)
            {
                if start {
                    self.drag = Some(Transform::new(
                        pos,
                        self.camera,
                        point,
                        rect.height(),
                        DragTarget::Projector(Box::new(o.clone())),
                        None,
                    ));
                }
                return Some(StageAction::Projector(o.id.clone()));
            }
            let hit = if handle.is_some() {
                object.map(|o| (o, o.position))
            } else {
                picked.and_then(|(id, p)| Some((objects.get(id)?, p)))
            };
            if let Some((o, world)) = hit {
                if start {
                    self.drag = Some(Transform::new(
                        pos,
                        self.camera,
                        world,
                        rect.height(),
                        DragTarget::Object(o.clone()),
                        handle,
                    ));
                }
                return Some(StageAction::SelectScene(Some(o.id.clone())));
            }
            return Some(StageAction::SelectScene(None));
        }
        if !editable
            || !self.keyboard
            || self.survey.is_some()
            || self.drag.is_some()
            || ui.ctx().text_edit_focused()
            || egui::Popup::is_any_open(ui.ctx())
            || ui.input(|i| i.pointer.any_down())
        {
            return None;
        }
        if object.is_none() && device.is_none() {
            return None;
        }
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::D)) {
            if let Some(o) = object {
                let mut copy = o.clone();
                copy.id = uuid::Uuid::new_v4().to_string();
                copy.name = (2..)
                    .map(|number| {
                        venom::localization::message(
                            "{shape} {number}",
                            &[("shape", &o.name), ("number", &number)],
                        )
                    })
                    .find(|name| objects.iter().all(|a| a.name != *name))
                    .unwrap();
                copy.position.x += 0.25;
                return Some(StageAction::Scene(SceneEdit::Add(copy)));
            }
            return Some(StageAction::Screen(Box::new(ScreenEdit::Duplicate(
                device?.id.clone(),
            ))));
        }
        let m = ui.input(|i| {
            i.events.iter().find_map(|event| match event {
                egui::Event::Key {
                    key:
                        Key::ArrowRight
                        | Key::ArrowLeft
                        | Key::ArrowDown
                        | Key::ArrowUp
                        | Key::PageUp
                        | Key::PageDown
                        | Key::Minus
                        | Key::Plus
                        | Key::Equals
                        | Key::F
                        | Key::Delete
                        | Key::Escape,
                    pressed: true,
                    modifiers,
                    ..
                } => Some(*modifiers),
                _ => None,
            })
        })?;
        if m.command {
            return None;
        }
        let key = |k| ui.input_mut(|i| i.consume_key(m, k));
        if key(Key::Escape) {
            return Some(StageAction::SelectScene(None));
        }
        if key(Key::Delete) {
            return Some(if let Some(o) = object {
                StageAction::Scene(SceneEdit::Delete(o.id.clone()))
            } else {
                StageAction::DeleteProjector(device?.id.clone())
            });
        }
        if key(Key::F) {
            if let Some(o) = object {
                self.camera
                    .fit(std::slice::from_ref(o), &self.models, rect.aspect_ratio());
            } else if let Some(p) = device?.projector.as_ref() {
                self.hide_projectors = false;
                self.camera.target = p.position;
                self.camera.distance = (self.camera.distance * 0.4).clamp(1., 10.);
            }
            return None;
        }
        let step = if m.shift {
            0.1
        } else if m.alt {
            0.001
        } else {
            0.01
        };
        let axis = |a, b| (i32::from(key(a)) - i32::from(key(b))) as f32;
        let movement = vec3(
            axis(Key::ArrowRight, Key::ArrowLeft),
            axis(Key::ArrowUp, Key::ArrowDown),
            axis(Key::PageUp, Key::PageDown),
        ) * step;
        let scale = if key(Key::Plus) || key(Key::Equals) {
            1. + step
        } else if key(Key::Minus) {
            1. / (1. + step)
        } else {
            1.
        };
        if movement == Vec3::ZERO && scale == 1. {
            return None;
        }
        Some(if let Some(o) = object {
            StageAction::Scene(SceneEdit::Update(Transform::object(
                o.clone(),
                movement,
                Vec2::splat(scale),
                scale != 1.,
            )))
        } else {
            StageAction::Screen(Box::new(ScreenEdit::Update(Transform::projector(
                device?.clone(),
                movement,
                scale,
            ))))
        })
    }
}

/// Click through coincident projector markers. A drag keeps the current selection.
fn projector_hit<'a>(
    hits: &[(&'a StageOutput, Vec3)],
    selected: Option<&str>,
    drag: bool,
) -> Option<(&'a StageOutput, Vec3)> {
    if hits.is_empty() {
        return None;
    }
    let index = hits
        .iter()
        .position(|(o, _)| Some(o.id.as_str()) == selected)
        .map_or(0, |i| if drag { i } else { (i + 1) % hits.len() });
    Some(hits[index])
}

#[test]
fn overlapping_projectors_cycle_on_click_and_keep_selection_on_drag() {
    let a = ScreenEdit::new_projector(&Default::default());
    let b = ScreenEdit::new_projector(&Default::default());
    let hits = [(&a, Vec3::ZERO), (&b, Vec3::ZERO)];
    assert_eq!(projector_hit(&hits, None, false).unwrap().0.id, a.id);
    assert_eq!(projector_hit(&hits, Some(&a.id), false).unwrap().0.id, b.id);
    assert_eq!(projector_hit(&hits, Some(&b.id), true).unwrap().0.id, b.id);
    assert_eq!(projector_hit(&hits, Some(&b.id), false).unwrap().0.id, a.id);
}
