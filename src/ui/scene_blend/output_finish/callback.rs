use std::sync::OnceLock;

use eframe::{
    egui,
    egui_wgpu::{CallbackResources, CallbackTrait, ScreenDescriptor, wgpu, wgpu::util::DeviceExt},
};

use super::{FinishMode, pipeline::OutputFinishPipelines};

pub(super) struct OutputFinishCallback {
    mode: FinishMode,
    widths: [f32; 4],
    gammas: [f32; 4],
    black: [f32; 3],
    feather: f32,
    reduction: [f32; 4],
    mapping: [f32; 4],
    format: wgpu::TextureFormat,
    bindings: OnceLock<wgpu::BindGroup>,
}

impl OutputFinishCallback {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        mode: FinishMode,
        widths: [f32; 4],
        gammas: [f32; 4],
        black: [f32; 3],
        feather: f32,
        reduction: [f32; 4],
        mapping: [f32; 4],
        format: wgpu::TextureFormat,
    ) -> Self {
        Self {
            mode,
            widths,
            gammas,
            black,
            feather,
            reduction,
            mapping,
            format,
            bindings: OnceLock::new(),
        }
    }
}

impl CallbackTrait for OutputFinishCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        _: &wgpu::Queue,
        _: &ScreenDescriptor,
        _: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if resources.get::<OutputFinishPipelines>().is_none() {
            resources.insert(OutputFinishPipelines::new(device, self.format));
        }
        let pipelines = resources.get::<OutputFinishPipelines>().unwrap();
        let values = [
            self.widths,
            self.gammas,
            [self.black[0], self.black[1], self.black[2], 0.0],
            [self.feather, 0.0, 0.0, 0.0],
            self.mapping,
            self.reduction,
        ];
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("output finishing parameters"),
            contents: &values
                .as_flattened()
                .iter()
                .flat_map(|value| value.to_ne_bytes())
                .collect::<Vec<_>>(),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let _ = self
            .bindings
            .set(device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("output finishing parameters"),
                layout: &pipelines.layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                }],
            }));
        Vec::new()
    }

    fn paint(
        &self,
        _: egui::epaint::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        let Some(bindings) = self.bindings.get() else {
            return;
        };
        let pipelines = resources.get::<OutputFinishPipelines>().unwrap();
        let pipeline = match self.mode {
            FinishMode::BlackLift => &pipelines.lift,
            FinishMode::EdgeBlend => &pipelines.edge,
        };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, bindings, &[]);
        pass.draw(0..3, 0..1);
    }
}
