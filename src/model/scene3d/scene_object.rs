use super::Primitive;
use glam::{EulerRot, Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::io;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SceneObject {
    pub id: String,
    pub name: String,
    pub shape: Primitive,
    pub position: Vec3,
    pub rotation: Vec3,
    pub scale: Vec3,
    pub visible: bool,
}

impl SceneObject {
    pub fn new(shape: Primitive, name: String) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            name,
            shape,
            position: Vec3::ZERO,
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
            visible: true,
        }
    }
    pub fn validate(&self) -> io::Result<()> {
        if self.id.trim().is_empty()
            || self.name.trim().is_empty()
            || !self.shape.valid()
            || !self.position.is_finite()
            || self.position.abs().max_element() > 10000.
            || !self.rotation.is_finite()
            || self.rotation.abs().max_element() > 360.
            || !self.scale.is_finite()
            || self.scale.min_element() < 0.01
            || self.scale.max_element() > 100.
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Invalid 3D object name, dimensions or transform",
            ));
        }
        Ok(())
    }

    /// Right-handed metres, Y up. The pivot is on the floor at the object's base.
    pub fn transform(&self) -> Mat4 {
        let [x, y, z] = self.rotation.to_array().map(f32::to_radians);
        Mat4::from_scale_rotation_translation(
            self.scale,
            Quat::from_euler(EulerRot::ZYX, z, y, x),
            self.position,
        )
    }
}
