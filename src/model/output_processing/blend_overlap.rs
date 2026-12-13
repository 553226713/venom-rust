use crate::model::{BlendEdge, EdgeBlend, StageOutput};

/// A full shared strip in stage pixels, ordered from the selected output
/// towards its neighbour. Edge fades span an entire side of the raster.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlendOverlap {
    pub edge: BlendEdge,
    pub opposite: BlendEdge,
    pub pixels: u32,
    pub span: u32,
    pub peer_span: u32,
}

impl BlendOverlap {
    pub fn between(a: &StageOutput, b: &StageOutput) -> Option<Self> {
        use BlendEdge::*;
        let (start, other, span, peer_span, low, high) = if a.y == b.y && a.height == b.height {
            (a.x, b.x, a.width.get(), b.width.get(), Left, Right)
        } else if a.x == b.x && a.width == b.width {
            (a.y, b.y, a.height.get(), b.height.get(), Top, Bottom)
        } else {
            return None;
        };
        let end = start.checked_add(span)?;
        let other_end = other.checked_add(peer_span)?;
        let (edge, opposite) = if start < other && end < other_end {
            (high, low)
        } else if start > other && end > other_end {
            (low, high)
        } else {
            return None;
        };
        let pixels = end.min(other_end).checked_sub(start.max(other))?;
        (pixels > 0).then_some(Self {
            edge,
            opposite,
            pixels,
            span,
            peer_span,
        })
    }

    pub fn max_pixels(self) -> f32 {
        self.span.min(self.peer_span) as f32 * 0.5
    }

    pub fn sync(self, source: &mut EdgeBlend, peer: &mut EdgeBlend, pixels: f32, gamma: f32) {
        let pixels = pixels.clamp(0.0, self.max_pixels());
        source.set_width(self.edge, pixels / self.span as f32);
        peer.set_width(self.opposite, pixels / self.peer_span as f32);
        source.set_gamma(self.edge, Some(gamma));
        peer.set_gamma(self.opposite, Some(gamma));
    }

    /// Intensity at a cross-section through the middle of the common strip.
    pub fn weights(self, a: EdgeBlend, b: EdgeBlend, t: f32) -> [f32; 2] {
        let sample = |blend: EdgeBlend, edge: BlendEdge, d: f32| {
            blend.attenuation(match edge {
                BlendEdge::Left => [d, 0.5],
                BlendEdge::Right => [1.0 - d, 0.5],
                BlendEdge::Top => [0.5, d],
                BlendEdge::Bottom => [0.5, 1.0 - d],
            })
        };
        let width = self.pixels as f32;
        [
            sample(a, self.edge, (1.0 - t) * width / self.span as f32),
            sample(b, self.opposite, t * width / self.peer_span as f32),
        ]
    }
}
