use crate::{
    inspector::{
        InspectorAction, InspectorContext, InspectorEdit, InspectorSummary, PropertyEditor,
    },
    selection::{Selection, SelectionTarget},
    theme,
};
use eframe::egui::{DragValue, Ui};
use venom::{
    localization::tr,
    model::{Primitive, Project, SceneObject},
    producer::SceneEdit,
};

pub struct SceneObjectEditor;
fn selected<'a>(s: &Selection, p: &'a Project) -> Option<&'a SceneObject> {
    let SelectionTarget::SceneObject(id) = s.primary()? else {
        return None;
    };
    p.scene_objects.iter().find(|o| &o.id == id)
}
fn number(ui: &mut Ui, label: &str, value: &mut f32, min: f32, max: f32, unit: &str) {
    ui.horizontal(|ui| {
        ui.label(tr(label));
        ui.add(
            DragValue::new(value)
                .speed(if unit == "°" { 0.5 } else { 0.01 })
                .range(min..=max)
                .suffix(unit),
        );
    });
}
impl PropertyEditor for SceneObjectEditor {
    fn supports(&self, s: &Selection) -> bool {
        matches!(s.primary(), Some(SelectionTarget::SceneObject(_)))
    }
    fn summary(&self, s: &Selection, p: &Project) -> InspectorSummary {
        let o = selected(s, p);
        InspectorSummary {
            kind: tr("Stage geometry"),
            title: o.map(|o| o.name.clone()).unwrap_or_default(),
            subtitle: o
                .map(|o| tr(o.shape.label()).to_owned())
                .unwrap_or_default(),
            color: theme::ACCENT,
            badges: vec![],
        }
    }
    fn draw(
        &mut self,
        ui: &mut Ui,
        s: &Selection,
        ctx: &InspectorContext<'_>,
        actions: &mut Vec<InspectorAction>,
    ) {
        let Some(old) = selected(s, ctx.project()) else {
            return;
        };
        let mut o = old.clone();
        let mut send = |edit| actions.push(InspectorAction::Edit(InspectorEdit::Scene(edit)));
        ui.push_id(&old.id, |ui| {
            ui.add_enabled_ui(ctx.can_edit, |ui| {
                ui.text_edit_singleline(&mut o.name);
                ui.checkbox(&mut o.visible, tr("Visible"));
                ui.separator();
                ui.label(theme::title(tr(if o.shape.asset_id().is_some() {
                    o.shape.label()
                } else {
                    "Dimensions"
                })));
                let length =
                    |ui: &mut Ui, label: &str, v: &mut f32| number(ui, label, v, 0.01, 1000., " m");
                match &mut o.shape {
                    Primitive::Glb { asset_id } | Primitive::Obj { asset_id } => {
                        if let Some(a) = ctx.project().assets.iter().find(|a| a.id == *asset_id) {
                            ui.label(&a.name);
                        }
                    }
                    Primitive::Plane { width, height } | Primitive::Box { width, height, .. } => {
                        length(ui, "Width", width);
                        length(ui, "Height", height);
                    }
                    Primitive::Cylinder { radius, height }
                    | Primitive::Arc { radius, height, .. } => {
                        length(ui, "Radius", radius);
                        length(ui, "Height", height);
                    }
                }
                match &mut o.shape {
                    Primitive::Box { depth, .. } => length(ui, "Depth", depth),
                    Primitive::Arc { degrees, .. } => {
                        number(ui, "Arc angle", degrees, 1., 360., "°")
                    }
                    _ => {}
                }
                for (label, v, min, max, unit) in [
                    ("Position", &mut o.position, -10000., 10000., " m"),
                    ("Rotation", &mut o.rotation, -360., 360., "°"),
                    ("Scale", &mut o.scale, 0.01, 100., ""),
                ] {
                    ui.separator();
                    ui.label(theme::title(tr(label)));
                    for (i, axis) in ["X", "Y", "Z"].into_iter().enumerate() {
                        number(ui, axis, &mut v[i], min, max, unit);
                    }
                }
                ui.separator();
                if ui.button(tr("Reset transform")).clicked() {
                    o.position = glam::Vec3::ZERO;
                    o.rotation = glam::Vec3::ZERO;
                    o.scale = glam::Vec3::ONE;
                }
                if o != *old {
                    send(SceneEdit::Update(o));
                }
            })
        });
    }
}
