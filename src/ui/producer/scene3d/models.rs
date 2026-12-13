use crate::gpu_scene::{self, Scene};
use glam::Vec3;
use std::{collections::HashMap, thread::JoinHandle};
use venom::{
    localization::tr,
    model::{MeshModel, SceneObject},
    producer::Document,
};

type Bounds = [Vec3; 8];
type Job = (String, String, JoinHandle<Result<(Scene, Bounds), String>>);

/// Keep only local bounds after GPU upload. One worker bounds transient CPU memory.
#[derive(Default)]
pub(super) struct Models {
    loaded: HashMap<String, (String, Result<Bounds, String>)>,
    worker: Option<Job>,
}
impl Models {
    pub fn get(&self, o: &SceneObject) -> Option<&Bounds> {
        self.loaded.get(o.shape.asset_id()?)?.1.as_ref().ok()
    }
    pub fn pending(&self) -> bool {
        self.worker.is_some()
    }
    pub fn retry(&mut self) {
        self.loaded.retain(|_, (_, r)| r.is_ok());
    }
    pub fn errors(&self) -> impl Iterator<Item = &str> {
        self.loaded
            .values()
            .filter_map(|(_, r)| r.as_ref().err().map(String::as_str))
    }
    pub fn refresh(
        &mut self,
        doc: &Document,
        ctx: &eframe::egui::Context,
        scene: &mut Scene,
    ) -> bool {
        let project = doc.project();
        let current = |id: &str, hash: &str| {
            project
                .scene_objects
                .iter()
                .any(|o| o.visible && o.shape.asset_id() == Some(id))
                && project.asset(id).and_then(|a| a.content.content_id()) == Some(hash)
        };
        let mut changed = false;
        self.loaded.retain(|id, (hash, _)| {
            if current(id, hash) {
                return true;
            }
            scene.replace(id, Scene::default());
            changed = true;
            false
        });
        if self
            .worker
            .as_ref()
            .is_some_and(|(_, _, job)| job.is_finished())
        {
            let (id, hash, job) = self.worker.take().unwrap();
            if current(&id, &hash) {
                let result = job
                    .join()
                    .unwrap_or_else(|_| Err(tr("Cannot load 3D model").to_owned()))
                    .map(|(prepared, bounds)| {
                        scene.replace(&id, prepared);
                        bounds
                    });
                self.loaded.insert(id, (hash, result));
                changed = true;
            }
        }
        if self.worker.is_none() {
            for o in project.scene_objects.iter().filter(|o| o.visible) {
                let Some(id) = o.shape.asset_id() else {
                    continue;
                };
                if self.loaded.contains_key(id) {
                    continue;
                }
                let Some(asset) = project.asset(id).cloned() else {
                    continue;
                };
                let Some(hash) = asset.content.content_id().map(str::to_owned) else {
                    continue;
                };
                let Some((g, _)) = gpu_scene::state(ctx) else {
                    break;
                };
                let path = doc.path().to_owned();
                let object = o.clone();
                let budget = scene.available();
                self.worker = Some((
                    id.to_owned(),
                    hash,
                    std::thread::spawn(move || {
                        let model = MeshModel::load(&path, &asset)
                            .map_err(|e| format!("{} · {e}", asset.name))?;
                        if Scene::estimate(&model, true) > budget {
                            return Err(tr("3D geometry exceeds the GPU memory budget").into());
                        }
                        let mut min = Vec3::splat(f32::INFINITY);
                        let mut max = -min;
                        for (points, _, _) in &model.triangles {
                            for &p in points {
                                min = min.min(p);
                                max = max.max(p);
                            }
                        }
                        let bounds = std::array::from_fn(|i| {
                            Vec3::new(
                                if i & 1 == 0 { min.x } else { max.x },
                                if i & 2 == 0 { min.y } else { max.y },
                                if i & 4 == 0 { min.z } else { max.z },
                            )
                        });
                        let mut prepared = Scene::default();
                        prepared.update(&g, &[object], |_| Some(&model), true)?;
                        Ok((prepared, bounds))
                    }),
                ));
                break;
            }
        }
        if self.pending() {
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
        }
        changed
    }
}
