#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BezierNode {
    pub position: [i32; 2],
    pub incoming: [i32; 2],
    pub outgoing: [i32; 2],
    #[serde(default)]
    pub smooth: bool,
}

impl BezierNode {
    pub fn corner(position: [i32; 2]) -> Self {
        Self {
            position,
            incoming: [0; 2],
            outgoing: [0; 2],
            smooth: false,
        }
    }

    pub fn segment(self, next: Self) -> [[f64; 2]; 4] {
        let add = |p: [i32; 2], offset: [i32; 2]| {
            std::array::from_fn(|axis| f64::from(p[axis]) + f64::from(offset[axis]))
        };
        [
            self.position.map(f64::from),
            add(self.position, self.outgoing),
            add(next.position, next.incoming),
            next.position.map(f64::from),
        ]
    }
}
