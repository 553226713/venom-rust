use eframe::egui::{self, Pos2, Rect, Vec2, vec2};
use venom::model::{Outline, ProjectionShape, VisualPlacement};

pub struct Coordinates {
    pub rect: Rect,
    pub extent: [i32; 2],
}

impl Coordinates {
    pub fn stage(rect: Rect, pixels: [usize; 2]) -> Self {
        Self {
            rect,
            extent: pixels.map(|px| {
                (px as f64 * ProjectionShape::STAGE_UNITS_PER_PIXEL).min(500_000_000.0) as i32
            }),
        }
    }

    pub fn output(rect: Rect) -> Self {
        Self {
            rect,
            extent: [ProjectionShape::OUTPUT_UNITS as i32; 2],
        }
    }

    pub fn to_screen(&self, point: [f64; 2]) -> Pos2 {
        self.rect.min
            + vec2(
                point[0] as f32 / self.extent[0] as f32,
                point[1] as f32 / self.extent[1] as f32,
            ) * self.rect.size()
    }

    pub fn to_model(&self, screen: Pos2) -> [i32; 2] {
        self.delta(screen - self.rect.min)
    }

    pub fn delta(&self, screen: Vec2) -> [i32; 2] {
        let relative = screen / self.rect.size();
        [
            (relative.x * self.extent[0] as f32).round() as i32,
            (relative.y * self.extent[1] as f32).round() as i32,
        ]
    }

    pub fn bounds(&self, outline: &Outline) -> Rect {
        self.paths(outline)
            .into_iter()
            .flatten()
            .fold(Rect::NOTHING, |mut rect, point| {
                rect.extend_with(point);
                rect
            })
    }

    pub fn paths(&self, outline: &Outline) -> Vec<Vec<Pos2>> {
        let per_point = (self.extent[0] as f64 / f64::from(self.rect.width()))
            .min(self.extent[1] as f64 / f64::from(self.rect.height()));
        outline
            .flattened(per_point * 0.4)
            .into_iter()
            .map(|path| {
                path.into_iter()
                    .map(|point| self.to_screen(point))
                    .collect()
            })
            .collect()
    }

    pub fn hit(&self, outline: &Outline, point: Pos2) -> bool {
        self.paths(outline)
            .iter()
            .flat_map(|path| path.iter().zip(path.iter().cycle().skip(1)))
            .filter(|(a, b)| {
                (a.y > point.y) != (b.y > point.y)
                    && point.x < a.x + (b.x - a.x) * (point.y - a.y) / (b.y - a.y)
            })
            .count()
            % 2
            == 1
    }

    pub fn placement(&self, outline: &Outline) -> Option<VisualPlacement> {
        let bounds = self.bounds(outline);
        if !bounds.is_positive() {
            return None;
        }
        let units = ProjectionShape::STAGE_UNITS_PER_PIXEL as f32;
        let [x, y] = self
            .to_model(bounds.min)
            .map(|v| (v as f32 / units).floor() as i32);
        let [right, bottom] = self
            .to_model(bounds.max)
            .map(|v| (v as f32 / units).ceil() as i32);
        Some(VisualPlacement {
            x,
            y,
            width: std::num::NonZeroU32::new((right - x).max(1) as u32)?,
            height: std::num::NonZeroU32::new((bottom - y).max(1) as u32)?,
            fit: venom::model::PlacementFit::Cover,
            opacity: 100,
        })
    }

    pub fn nearest_segment(&self, outline: &Outline, pointer: Pos2) -> Option<(usize, usize, f64)> {
        let mut best = (8.0, None);
        for (contour, nodes) in outline.contours.iter().enumerate() {
            for (edge, (a, b)) in nodes.iter().zip(nodes.iter().cycle().skip(1)).enumerate() {
                let curve = a.segment(*b);
                let evaluate = |t| self.to_screen(Outline::sample(curve, t));
                let mut start = evaluate(0.0);
                for step in 1..=32 {
                    let end = evaluate(step as f64 / 32.0);
                    let line = end - start;
                    let along = ((pointer - start).dot(line) / line.length_sq()).clamp(0.0, 1.0);
                    let score = pointer.distance(start + line * along);
                    if score < best.0 {
                        let t = (step as f64 - 1.0 + f64::from(along)) / 32.0;
                        if t > 0.005 && t < 0.995 {
                            best = (score, Some((contour, edge, t)));
                        }
                    }
                    start = end;
                }
            }
        }
        best.1
    }
}

pub fn handle(node: &venom::model::BezierNode, index: usize) -> [f64; 2] {
    let offset = if index == 0 {
        node.incoming
    } else {
        node.outgoing
    };
    std::array::from_fn(|i| f64::from(node.position[i]) + f64::from(offset[i]))
}

pub fn box_corners(rect: Rect) -> [egui::Pos2; 4] {
    [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
    ]
}

pub fn add(a: [i32; 2], b: [i32; 2]) -> [i32; 2] {
    std::array::from_fn(|i| a[i].saturating_add(b[i]))
}
