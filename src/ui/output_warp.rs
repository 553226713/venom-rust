use eframe::egui::{Pos2, Rect, pos2};
use venom::model::{
    CalibrationPoint, MeshInterpolation, OutputRotation, ScreenCalibration, ScreenWarpMode,
    StageOutput,
};

/// Shared four-corner output transform used by Producer preview, Layout and
/// Runner output. `view` is the output rectangle on screen before warping.
#[derive(Clone)]
pub struct OutputWarp {
    pub projection: Option<eframe::egui_wgpu::wgpu::TextureView>,
    calibration: Option<ScreenCalibration>,
    rotation: OutputRotation,
    view: Rect,
}

impl OutputWarp {
    pub fn new(output: &StageOutput, view: Rect) -> Option<Self> {
        if !view.is_positive() {
            return None;
        }
        let calibration = output
            .calibration()
            .filter(|calibration| !calibration.is_identity())
            .cloned();
        if let Some(calibration) = &calibration {
            calibration.validate_geometry().ok()?;
        }
        let rotation = output.rotation;
        if calibration.is_none() && rotation == OutputRotation::None {
            return None;
        }
        Some(Self {
            projection: None,
            calibration,
            rotation,
            view,
        })
    }

    pub fn projected(view: Rect, map: eframe::egui_wgpu::wgpu::TextureView) -> Self {
        Self {
            view,
            projection: Some(map),
            calibration: None,
            rotation: OutputRotation::None,
        }
    }
    pub fn map_source(&self, source: Pos2) -> Option<Pos2> {
        let normalized = CalibrationPoint::new(
            (source.x - self.view.left()) / self.view.width(),
            (source.y - self.view.top()) / self.view.height(),
        );
        self.destination(normalized)
    }

    pub fn destination(&self, source: CalibrationPoint) -> Option<Pos2> {
        let destination = self.destination_point(source)?;
        Some(pos2(
            self.view.left() + destination.x * self.view.width(),
            self.view.top() + destination.y * self.view.height(),
        ))
    }

    pub fn destination_point(&self, source: CalibrationPoint) -> Option<CalibrationPoint> {
        let source = self.rotation.source_to_output(source);
        let destination = match &self.calibration {
            Some(calibration) => calibration.destination_at(source)?,
            None => source,
        };
        Some(destination)
    }

    /// Maps a projector output position back to source content.
    #[cfg(test)]
    pub fn source(&self, destination: CalibrationPoint) -> Option<CalibrationPoint> {
        let source = match &self.calibration {
            Some(calibration) => calibration.source_at(destination)?,
            None => destination,
        };
        Some(self.rotation.output_to_source(source))
    }

    pub fn view(&self) -> Rect {
        self.view
    }

    pub fn calibration(&self) -> Option<&ScreenCalibration> {
        self.calibration.as_ref()
    }

    pub fn rotation(&self) -> OutputRotation {
        self.rotation
    }

    pub fn is_mesh(&self) -> bool {
        self.calibration
            .as_ref()
            .is_some_and(|calibration| calibration.mode == ScreenWarpMode::Mesh)
    }

    /// Include every source knot even when several fall inside one uniform
    /// sample interval. Both the texture preview and the inverse map use this grid.
    pub fn sample_grid(&self, image: Rect, steps: usize) -> [Vec<f32>; 2] {
        let mut axes: [Vec<f32>; 2] =
            std::array::from_fn(|_| (0..=steps).map(|i| i as f32 / steps as f32).collect());
        if self.is_mesh()
            && let Some(mesh) = self.calibration().and_then(|cal| cal.mesh.as_ref())
        {
            for (axis, count) in [mesh.cols, mesh.rows].into_iter().enumerate() {
                let cells = usize::from(count) - 1;
                let n = cells * steps.div_ceil(cells);
                let target = (axis
                    + usize::from(matches!(
                        self.rotation,
                        OutputRotation::Clockwise90 | OutputRotation::Clockwise270
                    )))
                    % 2;
                let values = &mut axes[target];
                values.clear();
                for edge in [0.0, 1.0] {
                    let pixel = image.min[target] + image.size()[target] * edge;
                    if (self.view.min[target]..=self.view.max[target]).contains(&pixel) {
                        values.push(edge);
                    }
                }
                for i in 0..=n {
                    let t = mesh.sample_axis(axis, i as f32 / n as f32);
                    let source = self.rotation.output_to_source(CalibrationPoint::new(t, t));
                    let pixel = self.view.min[target]
                        + [source.x, source.y][target] * self.view.size()[target];
                    let uv = (pixel - image.min[target]) / image.size()[target];
                    if (0.0..=1.0).contains(&uv) {
                        values.push(uv);
                    }
                }
                values.sort_by(f32::total_cmp);
                values.dedup();
            }
        }
        axes
    }

    pub fn subdivision_hint(&self) -> usize {
        match (
            self.calibration
                .as_ref()
                .map(|calibration| &calibration.mode),
            self.calibration
                .as_ref()
                .and_then(|calibration| calibration.mesh.as_ref()),
        ) {
            (Some(ScreenWarpMode::Mesh), Some(mesh)) => {
                let base = (usize::from(mesh.rows - 1).max(usize::from(mesh.cols - 1)) * 8).max(16);
                if mesh.interpolation != MeshInterpolation::Bilinear {
                    base * 2
                } else {
                    base
                }
            }
            _ => 32,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Rect, pos2, vec2};
    use std::num::NonZeroU32;
    use venom::model::ScreenCalibration;

    fn output() -> StageOutput {
        StageOutput {
            projector: None,
            calibration: Some(ScreenCalibration::from_corners([
                (0.0, 0.0),
                (1.0, 0.0),
                (0.8, 1.0),
                (0.2, 1.0),
            ])),
            test_pattern: None,
            masks: Vec::new(),
            edge_blend: Default::default(),
            blend_partner: None,
            black_level: Default::default(),
            color: Default::default(),
            rotation: Default::default(),
            id: "left".into(),
            name: None,
            visible: true,
            x: 0,
            y: 0,
            width: NonZeroU32::new(1000).unwrap(),
            height: NonZeroU32::new(1000).unwrap(),
        }
    }

    #[test]
    fn producer_and_runner_share_the_same_inverse_homography_result() {
        let view = Rect::from_min_size(pos2(40.0, 60.0), vec2(400.0, 600.0));
        let warp = OutputWarp::new(&output(), view).unwrap();
        let destination = warp.map_source(view.center()).unwrap();
        assert!((destination.x - view.center().x).abs() < 0.001);
        assert!((destination.y - (view.top() + view.height() * 0.625)).abs() < 0.001);
        let bottom_right = warp.map_source(view.right_bottom()).unwrap();
        let bottom_left = warp.map_source(view.left_bottom()).unwrap();
        assert!((bottom_right.x - (view.left() + view.width() * 0.8)).abs() < 0.001);
        assert!((bottom_left.x - (view.left() + view.width() * 0.2)).abs() < 0.001);
    }

    #[test]
    fn rotated_grid_keeps_narrow_cells_in_preview_and_runner() {
        let mut screen = output();
        let mut mesh =
            venom::model::MeshWarp::identity(3, 4).with_interpolation(MeshInterpolation::Bezier);
        mesh.set_source_line(0, 1, 0.010);
        mesh.set_source_line(0, 2, 0.012);
        screen.calibration = Some(ScreenCalibration::from_mesh(mesh));
        screen.rotation = OutputRotation::Clockwise90;
        let view = Rect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 200.0));
        let warp = OutputWarp::new(&screen, view).unwrap();
        let [_, ys] = warp.sample_grid(view, 8);
        for knot in [0.99, 0.988] {
            assert!(ys.iter().any(|v| (v - knot).abs() < 1e-6));
        }
        let Some(g) = crate::gpu_scene::tests::gpu() else {
            return;
        };
        let mut encoder = g.device.create_command_encoder(&Default::default());
        let map = crate::warp_map::WarpMap::new(&g.device).generate(
            &g.device,
            &mut encoder,
            &warp,
            [9, 9],
        );
        g.queue.submit([encoder.finish()]);
        let center = crate::gpu_scene::tests::sample(&g, map.texture(), 4, 4);
        assert_eq!(&center[..2], &0x3800u16.to_le_bytes());
        let y = u16::from_le_bytes([center[2], center[3]]);
        assert!((0x3be7..=0x3bec).contains(&y));
    }

    #[test]
    fn rotation_is_applied_before_geometry_and_round_trips() {
        let mut output = output();
        output.calibration = None;
        output.rotation = venom::model::OutputRotation::Clockwise90;
        let view = Rect::from_min_size(pos2(10.0, 20.0), vec2(200.0, 100.0));
        let warp = OutputWarp::new(&output, view).unwrap();
        let destination = warp.map_source(pos2(10.0, 20.0)).unwrap();
        assert!((destination.x - view.right()).abs() < 0.001);
        assert!((destination.y - view.top()).abs() < 0.001);
        let source = warp.source(CalibrationPoint::new(1.0, 0.0)).unwrap();
        assert!((source.x).abs() < 0.001);
        assert!((source.y).abs() < 0.001);
    }
}
