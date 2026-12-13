mod view;
use crate::{
    gpu_scene::{self, Scene},
    output_warp::OutputWarp,
};
use eframe::egui;
use std::{collections::HashMap, sync::Arc, thread::JoinHandle};
use venom::{
    localization::tr,
    model::{AssetRef, MeshModel, SceneObject, StageOutput},
};
use view::View;

type Maps = HashMap<String, eframe::egui_wgpu::wgpu::TextureView>;
type Warps = HashMap<String, eframe::egui_wgpu::wgpu::TextureView>;
type Key = (
    Vec<StageOutput>,
    Vec<SceneObject>,
    HashMap<String, AssetRef>,
);
type Build = JoinHandle<Result<(Scene, Maps, Warps), String>>;
#[derive(Default)]
pub struct Projections {
    key: Option<Key>,
    worker: Option<Build>,
    scene: Scene,
    maps: Maps,
    warps: Warps,
    pub(crate) error: Option<String>,
    retry: Option<std::time::Instant>,
}
impl Projections {
    pub fn update(
        &mut self,
        ctx: &egui::Context,
        outputs: &[StageOutput],
        objects: &[SceneObject],
        content: impl Fn(&str) -> Option<AssetRef>,
        load: impl Fn(&str) -> std::io::Result<Arc<MeshModel>> + Send + 'static,
    ) {
        let mut outputs: Vec<_> = outputs
            .iter()
            .filter(|o| o.projector.as_ref().is_some_and(|p| p.enabled))
            .cloned()
            .collect();
        for o in &mut outputs {
            if let Some(p) = &mut o.projector {
                p.points.clear();
            }
        }
        let hashes = objects
            .iter()
            .filter_map(|o| {
                let id = o.shape.asset_id()?;
                Some((id.to_owned(), content(id)?))
            })
            .collect();
        let key = (outputs, objects.to_vec(), hashes);
        let current = self.key.as_ref() == Some(&key);
        if let Some(job) = self.worker.as_ref() {
            if !job.is_finished() {
                return;
            }
            let result = self
                .worker
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err(tr("Projection failed").into()));
            if current {
                match result {
                    Ok((scene, maps, warps)) => {
                        self.scene = scene;
                        self.maps = maps;
                        self.warps = warps;
                        self.error = None;
                    }
                    Err(e) => {
                        self.error = Some(e);
                        self.retry =
                            Some(std::time::Instant::now() + std::time::Duration::from_secs(3));
                    }
                }
            }
        }
        if current && self.retry.is_none_or(|t| t > std::time::Instant::now()) {
            return;
        }
        self.retry = None;
        self.error = None;

        if self.key.as_ref().is_none_or(|old| old.2 != key.2) {
            self.scene = Scene::default();
        }
        self.key = Some(key.clone());
        let (outputs, objects, _) = key;
        if outputs.is_empty() {
            self.scene = Scene::default();
            self.maps.clear();
            self.warps.clear();
            return;
        }
        let Some((gpu, _)) = gpu_scene::state(ctx) else {
            self.error = Some(tr("Projection failed").to_owned());
            return;
        };
        let mut scene = std::mem::take(&mut self.scene);
        self.worker = Some(std::thread::spawn(move || {
            scene.retain_visible(&objects);
            for o in objects.iter().filter(|o| o.visible) {
                if let Some(id) = o.shape.asset_id()
                    && !scene.contains(o)
                {
                    let model = load(id).map_err(|e| format!("{} · {e}", o.name))?;
                    if Scene::estimate(&model, false) > scene.available() {
                        return Err(tr("3D geometry exceeds the GPU memory budget").into());
                    }
                    let mut prepared = Scene::default();
                    prepared.update(&gpu, std::slice::from_ref(o), |_| Some(&model), false)?;
                    scene.replace(id, prepared);
                }
            }
            scene.update(&gpu, &objects, |_| None, false)?;
            let (maps, warps) = View::build(&gpu, &scene, &outputs)?;
            Ok((scene, maps, warps))
        }));
    }
    #[allow(dead_code)]
    pub fn ready(&self, o: &StageOutput) -> bool {
        !o.projector.as_ref().is_some_and(|p| p.enabled)
            || o.test_pattern.is_some()
            || (self.worker.is_none() && self.error.is_none() && self.maps.contains_key(&o.id))
    }
    #[allow(dead_code)]
    pub fn building(&self) -> bool {
        self.worker.is_some()
    }
    pub fn warp(
        &self,
        output: &StageOutput,
        view: egui::Rect,
        painter: &egui::Painter,
        status: bool,
    ) -> Result<Option<OutputWarp>, ()> {
        if output.test_pattern.is_some() || !output.projector.as_ref().is_some_and(|p| p.enabled) {
            return Ok(OutputWarp::new(output, view));
        }
        if (!status || self.error.is_none())
            && let Some(map) = self.maps.get(&output.id)
        {
            if self.worker.is_some() {
                painter
                    .ctx()
                    .request_repaint_after(std::time::Duration::from_millis(50));
            }
            return Ok(Some(OutputWarp::projected(view, map.clone())));
        }
        painter
            .ctx()
            .request_repaint_after(std::time::Duration::from_millis(50));
        painter.rect_filled(view, 0, egui::Color32::BLACK);
        if status {
            painter.text(
                view.center(),
                egui::Align2::CENTER_CENTER,
                self.error
                    .as_deref()
                    .unwrap_or_else(|| tr("Preparing 3D output…")),
                egui::FontId::proportional(13.),
                egui::Color32::WHITE,
            );
        }
        Err(())
    }

    /// Returns the calibration warp (output pixel to content coordinate) and
    /// the projector visibility/weight map for one output.
    #[allow(dead_code)]
    pub fn views(
        &self,
        id: &str,
    ) -> (
        Option<eframe::egui_wgpu::wgpu::TextureView>,
        Option<eframe::egui_wgpu::wgpu::TextureView>,
    ) {
        (self.warps.get(id).cloned(), self.maps.get(id).cloned())
    }
}
