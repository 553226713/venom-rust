mod batch;
mod mesh;
mod pipeline;
mod surface;
#[cfg(test)]
pub(crate) mod tests;

use eframe::{
    egui,
    egui_wgpu::{RenderState, wgpu::*},
};
use mesh::Mesh;
use pipeline::Pipeline;
use std::sync::{Arc, OnceLock};
pub(crate) use surface::Surface;
use venom::model::{MeshModel, SceneObject};

mod gpu;
pub(crate) use gpu::Gpu;
fn key() -> egui::Id {
    egui::Id::unique("scene-render-state")
}
pub fn install(ctx: &egui::Context, state: &RenderState) {
    ctx.data_mut(|data| {
        data.insert_temp(
            key(),
            (
                Gpu::new(state.device.clone(), state.queue.clone()),
                state.clone(),
            ),
        )
    });
}
pub fn state(ctx: &egui::Context) -> Option<(Gpu, RenderState)> {
    ctx.data(|data| data.get_temp(key()))
}

/// Geometry and instance streams are independent of the viewing camera.
#[derive(Default)]
pub struct Scene {
    meshes: Vec<Mesh>,
}
impl Scene {
    const LIMIT: u64 = 512 * 1024 * 1024;
    pub fn estimate(m: &MeshModel, materials: bool) -> u64 {
        let textures = if materials {
            m.textures
                .iter()
                .map(|t| u64::from(t.width()) * u64::from(t.height()) * 4)
                .sum()
        } else {
            0
        };
        m.triangles.len() as u64 * 72 + textures
    }
    pub fn contains(&self, o: &SceneObject) -> bool {
        self.meshes.iter().any(|m| m.shape == o.shape)
    }
    pub fn retain_visible(&mut self, objects: &[SceneObject]) {
        self.meshes
            .retain(|m| objects.iter().any(|o| o.visible && m.shape == o.shape));
    }
    pub fn available(&self) -> u64 {
        Self::LIMIT.saturating_sub(self.meshes.iter().map(|m| m.bytes).sum())
    }
    pub fn replace(&mut self, asset: &str, prepared: Self) {
        self.meshes.retain(|m| m.shape.asset_id() != Some(asset));
        self.meshes.extend(prepared.meshes);
    }

    pub fn update<'a>(
        &mut self,
        gpu: &Gpu,
        objects: &'a [SceneObject],
        model: impl Fn(&SceneObject) -> Option<&'a MeshModel>,
        materials: bool,
    ) -> Result<(), String> {
        let mut groups: Vec<(&SceneObject, Vec<[u32; 17]>)> = Vec::new();
        for (i, o) in objects.iter().enumerate().filter(|(_, o)| o.visible) {
            let mut row = [0; 17];
            row[..16].copy_from_slice(&o.transform().to_cols_array().map(f32::to_bits));
            row[16] = i as u32 + 1;
            if let Some((_, rows)) = groups.iter_mut().find(|(first, _)| first.shape == o.shape) {
                rows.push(row);
            } else {
                groups.push((o, vec![row]));
            }
        }
        self.meshes
            .retain(|m| groups.iter().any(|(o, _)| o.shape == m.shape));
        let mut budget = Self::LIMIT;
        for (o, rows) in &groups {
            let bytes = if let Some(m) = self.meshes.iter().find(|m| m.shape == o.shape) {
                m.bytes
            } else if let Some(m) = model(o) {
                Self::estimate(m, materials)
            } else {
                o.patches().len() as u64 * 144
            };
            budget = budget
                .checked_sub(bytes + rows.len() as u64 * 68)
                .ok_or_else(|| {
                    venom::localization::tr("3D geometry exceeds the GPU memory budget").to_owned()
                })?;
        }
        for (o, rows) in groups {
            let mesh = if let Some(m) = self.meshes.iter_mut().find(|m| m.shape == o.shape) {
                m
            } else {
                let source = model(o);
                if o.shape.asset_id().is_some() && source.is_none() {
                    continue;
                }
                self.meshes.push(Mesh::new(gpu, o, source, materials));
                self.meshes.last_mut().unwrap()
            };
            mesh.instances(gpu, &rows);
        }
        Ok(())
    }
}
