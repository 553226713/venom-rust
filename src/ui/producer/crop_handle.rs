use eframe::egui::{CursorIcon, Pos2, Rect, vec2};

#[derive(Clone, Copy)]
pub struct CropHandle {
    pub x: i8,
    pub y: i8,
}

impl CropHandle {
    pub const MOVE: Self = Self { x: 0, y: 0 };
    pub const EDGES: [Self; 8] = [
        Self { x: -1, y: -1 },
        Self { x: 0, y: -1 },
        Self { x: 1, y: -1 },
        Self { x: -1, y: 0 },
        Self { x: 1, y: 0 },
        Self { x: -1, y: 1 },
        Self { x: 0, y: 1 },
        Self { x: 1, y: 1 },
    ];

    pub fn position(self, rect: Rect) -> Pos2 {
        rect.center()
            + vec2(
                rect.width() * f32::from(self.x),
                rect.height() * f32::from(self.y),
            ) * 0.5
    }

    pub fn cursor(self) -> CursorIcon {
        match (self.x, self.y) {
            (0, 0) => CursorIcon::Move,
            (0, _) => CursorIcon::ResizeVertical,
            (_, 0) => CursorIcon::ResizeHorizontal,
            (x, y) if x == y => CursorIcon::ResizeNwSe,
            _ => CursorIcon::ResizeNeSw,
        }
    }
}
