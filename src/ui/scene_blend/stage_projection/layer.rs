use venom::model::{ColorCorrection, OutputTestPattern, ProjectionShape};

use crate::scene_blend::BlendImage;

pub(super) struct ContentLayer {
    pub(super) image: BlendImage,
    pub(super) rect: [f32; 4],
    pub(super) clip: [f32; 4],
    pub(super) weight: f32,
    pub(super) add: bool,
    pub(super) surface: Option<ProjectionShape>,
}

pub(super) struct ProjectorLayer {
    pub(super) matrix: [f32; 16],
    pub(super) layers: Vec<ContentLayer>,
    pub(super) masks: Vec<ProjectionShape>,
    pub(super) test_pattern: Option<OutputTestPattern>,
    pub(super) color: ColorCorrection,
    pub(super) edge_widths: [f32; 4],
    pub(super) edge_gammas: [f32; 4],
    pub(super) black: [f32; 3],
    pub(super) feather: f32,
    pub(super) reduction: [f32; 4],
    pub(super) pixels: [usize; 2],
}

#[derive(Clone)]
pub(crate) struct ProjectorTexture {
    pub(crate) warp: Option<eframe::egui_wgpu::wgpu::TextureView>,
    pub(crate) weight: eframe::egui_wgpu::wgpu::TextureView,
}
