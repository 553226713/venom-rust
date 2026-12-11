use venom::{
    localization::tr,
    model::{BezierNode, Outline},
};

#[derive(Clone, Copy)]
pub enum Preset {
    Rectangle,
    Rounded,
    Ellipse,
    Triangle,
    Trapezoid,
    Hexagon,
    Arch,
}

impl Preset {
    pub const ALL: [Self; 7] = [
        Self::Rectangle,
        Self::Rounded,
        Self::Ellipse,
        Self::Triangle,
        Self::Trapezoid,
        Self::Hexagon,
        Self::Arch,
    ];

    pub fn label(self) -> &'static str {
        tr(match self {
            Self::Rectangle => "Rectangle",
            Self::Rounded => "Rounded rectangle",
            Self::Ellipse => "Ellipse",
            Self::Triangle => "Triangle",
            Self::Trapezoid => "Trapezoid",
            Self::Hexagon => "Hexagon",
            Self::Arch => "Arch",
        })
    }

    pub fn outline(self, origin: [i32; 2], size: [i32; 2]) -> Outline {
        let nodes = match self {
            Self::Rectangle => polygon(&[[0, 0], [1000, 0], [1000, 1000], [0, 1000]]),
            Self::Triangle => polygon(&[[500, 0], [1000, 1000], [0, 1000]]),
            Self::Trapezoid => polygon(&[[200, 0], [800, 0], [1000, 1000], [0, 1000]]),
            Self::Hexagon => polygon(&[
                [250, 0],
                [750, 0],
                [1000, 500],
                [750, 1000],
                [250, 1000],
                [0, 500],
            ]),
            Self::Ellipse => vec![
                node([500, 0], [-276, 0], [276, 0], true),
                node([1000, 500], [0, -276], [0, 276], true),
                node([500, 1000], [276, 0], [-276, 0], true),
                node([0, 500], [0, 276], [0, -276], true),
            ],
            Self::Rounded => vec![
                node([150, 0], [-83, 0], [0, 0], true),
                node([850, 0], [0, 0], [83, 0], true),
                node([1000, 150], [0, -83], [0, 0], true),
                node([1000, 850], [0, 0], [0, 83], true),
                node([850, 1000], [83, 0], [0, 0], true),
                node([150, 1000], [0, 0], [-83, 0], true),
                node([0, 850], [0, 83], [0, 0], true),
                node([0, 150], [0, 0], [0, -83], true),
            ],
            Self::Arch => vec![
                node([0, 500], [0, 0], [0, -276], true),
                node([500, 0], [-276, 0], [276, 0], true),
                node([1000, 500], [0, -276], [0, 0], true),
                BezierNode::corner([1000, 1000]),
                BezierNode::corner([0, 1000]),
            ],
        };
        let scale = |coords: [i32; 2]| {
            std::array::from_fn(|i| {
                (f64::from(coords[i]) * f64::from(size[i]) / 1000.0).round() as i32
            })
        };
        Outline {
            contours: vec![
                nodes
                    .into_iter()
                    .map(|mut node| {
                        let pos = scale(node.position);
                        node.position = std::array::from_fn(|i| origin[i] + pos[i]);
                        node.incoming = scale(node.incoming);
                        node.outgoing = scale(node.outgoing);
                        node
                    })
                    .collect(),
            ],
        }
    }
}

fn node(position: [i32; 2], incoming: [i32; 2], outgoing: [i32; 2], smooth: bool) -> BezierNode {
    BezierNode {
        position,
        incoming,
        outgoing,
        smooth,
    }
}

fn polygon(points: &[[i32; 2]]) -> Vec<BezierNode> {
    points.iter().copied().map(BezierNode::corner).collect()
}
