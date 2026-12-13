use super::camera::Camera;
use super::{SceneView, Tool};
use glam::Vec3;
use venom::{
    localization::{message, tr},
    model::{Primitive, Project, SceneObject},
    producer::{SceneEdit, ScreenEdit},
};

impl SceneView {
    pub(crate) fn fit_scene(&mut self) {
        self.fit = true;
    }

    pub(crate) fn frame_selected(&mut self) {
        self.focus = true;
    }

    pub(crate) fn toggle_projectors(&mut self) {
        self.hide_projectors = !self.hide_projectors;
        self.fit = true;
    }

    pub(crate) fn toggle_content(&mut self) {
        self.hide_content = !self.hide_content;
    }

    pub(crate) fn toggle_uv_grid(&mut self) {
        self.checker = !self.checker;
        self.last = None;
    }

    pub(crate) fn open_surfaces(&mut self) {
        self.finish_tool();
        self.tool = Tool::Surfaces;
    }

    pub(crate) fn add_projector(&mut self, project: &Project) -> Option<ScreenEdit> {
        let objects = &project.scene_objects;
        let mut output = ScreenEdit::new_projector(&project.stage);
        let mut camera = Camera {
            yaw: 0.,
            pitch: 0.,
            ortho: true,
            ..Default::default()
        };
        camera.fit(
            objects,
            &self.models,
            output.width.get() as f32 / output.height.get() as f32,
        );
        if let Some(projector) = &mut output.projector {
            projector.position = (camera.target + Vec3::Z * (camera.distance * 1.3).max(0.1))
                .clamp(Vec3::splat(-10000.), Vec3::splat(10000.));
        }
        self.hide_projectors = false;
        self.fit = true;
        Some(ScreenEdit::Add(output))
    }
}

pub(crate) fn primitive_edit(project: &Project, template: usize) -> Option<SceneEdit> {
    let shape = Primitive::TEMPLATES.get(template)?.clone();
    let objects = &project.scene_objects;
    let title = tr(shape.label());
    let name = (1..)
        .map(|number| {
            message(
                "{shape} {number}",
                &[("shape", &title), ("number", &number)],
            )
        })
        .find(|name| !objects.iter().any(|o| &o.name == name))?;
    let mut object = SceneObject::new(shape, name);
    object.position.x = objects.len() as f32 * 2.5;
    Some(SceneEdit::Add(object))
}

pub(crate) fn asset_edit(project: &Project, asset_id: &str) -> Option<SceneEdit> {
    let asset = project.assets.iter().find(|asset| asset.id == asset_id)?;
    Some(SceneEdit::Add(super::model_object(asset)?))
}
