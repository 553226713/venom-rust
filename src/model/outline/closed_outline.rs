use super::BezierNode;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Outline {
    pub contours: Vec<Vec<BezierNode>>,
}

impl Outline {
    pub const MAX_NODES: usize = 256;

    pub fn sample(curve: [[f64; 2]; 4], t: f64) -> [f64; 2] {
        let (_, right) = Self::split(curve, t);
        right[0]
    }

    pub fn split(curve: [[f64; 2]; 4], t: f64) -> ([[f64; 2]; 4], [[f64; 2]; 4]) {
        let mix = |a: [f64; 2], b: [f64; 2]| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t);
        let [a, b, c, d] = curve;
        let (e, f, g) = (mix(a, b), mix(b, c), mix(c, d));
        let (h, i) = (mix(e, f), mix(f, g));
        let j = mix(h, i);
        ([a, e, h, j], [j, i, g, d])
    }

    pub fn insert(nodes: &mut Vec<BezierNode>, index: usize, t: f64) {
        let next = (index + 1) % nodes.len();
        let (left, right) = Self::split(nodes[index].segment(nodes[next]), t);
        let offset =
            |a: [f64; 2], b: [f64; 2]| std::array::from_fn(|i| (a[i] - b[i]).round() as i32);
        nodes[index].outgoing = offset(left[1], left[0]);
        nodes[next].incoming = offset(right[2], right[3]);
        nodes.insert(
            index + 1,
            BezierNode {
                position: right[0].map(|v| v.round() as i32),
                incoming: offset(left[2], left[3]),
                outgoing: offset(right[1], right[0]),
                smooth: true,
            },
        );
    }

    pub fn flattened(&self, precision: f64) -> Vec<Vec<[f64; 2]>> {
        self.contours
            .iter()
            .map(|nodes| {
                let mut points = Vec::new();
                for (node, next) in segments(nodes) {
                    flatten(node.segment(*next), precision, 0, &mut points);
                }
                points
            })
            .collect()
    }

    pub fn validate(&self) -> bool {
        if self.contours.is_empty()
            || self.contours.iter().map(Vec::len).sum::<usize>() > Self::MAX_NODES
            || self.contours.iter().any(|nodes| {
                nodes.len() < 3 || segments(nodes).any(|(a, b)| a.position == b.position)
            })
            || self.contours.iter().flatten().any(|node| {
                [node.position, node.incoming, node.outgoing]
                    .into_iter()
                    .flatten()
                    .any(|v| v.unsigned_abs() > 1_000_000_000)
            })
        {
            return false;
        }
        let paths = self.flattened(3.0);
        if paths.iter().any(|path| {
            segments(path)
                .map(|(a, b)| a[0] * b[1] - a[1] * b[0])
                .sum::<f64>()
                .abs()
                < 1.0
        }) {
            return false;
        }
        let mut edges: Vec<_> = paths
            .iter()
            .enumerate()
            .flat_map(|(path, points)| {
                segments(points)
                    .enumerate()
                    .map(move |(index, (a, b))| (path, index, *a, *b))
            })
            .collect();
        if edges.len() > 8192 {
            return false;
        }
        edges.sort_unstable_by(|(_, _, a, b), (_, _, c, d)| {
            a[0].min(b[0]).total_cmp(&c[0].min(d[0]))
        });
        for (i, &(path, edge, a, b)) in edges.iter().enumerate() {
            for &(other, next, c, d) in &edges[i + 1..] {
                if c[0].min(d[0]) > a[0].max(b[0]) {
                    break;
                }
                let separation = edge.abs_diff(next);
                if path == other && (separation == 1 || separation + 1 == paths[path].len()) {
                    continue;
                }
                if intersects(a, b, c, d) {
                    return false;
                }
            }
        }
        let holes = &paths[1..];
        holes.iter().enumerate().all(|(index, hole)| {
            inside(&paths[0], hole[0])
                && holes
                    .iter()
                    .enumerate()
                    .all(|(other, contour)| index == other || !inside(contour, hole[0]))
        })
    }
}

pub fn segments<T>(points: &[T]) -> impl Iterator<Item = (&T, &T)> {
    points.iter().zip(points.iter().cycle().skip(1))
}

fn flatten(curve: [[f64; 2]; 4], tolerance: f64, depth: u8, points: &mut Vec<[f64; 2]>) {
    let [a, b, c, d] = curve;
    let excess = distance(a, b) + distance(b, c) + distance(c, d) - distance(a, d);
    let baseline = distance(a, d).max(1.0);
    let deviation = cross(a, d, b).abs().max(cross(a, d, c).abs()) / baseline;
    if depth == 7 || excess.max(deviation) <= tolerance {
        points.push(a);
    } else {
        let (left, right) = Outline::split(curve, 0.5);
        flatten(left, tolerance, depth + 1, points);
        flatten(right, tolerance, depth + 1, points);
    }
}

fn inside(path: &[[f64; 2]], point: [f64; 2]) -> bool {
    segments(path)
        .filter(|(a, b)| {
            (a[1] > point[1]) != (b[1] > point[1])
                && point[0] < a[0] + (b[0] - a[0]) * (point[1] - a[1]) / (b[1] - a[1])
        })
        .count()
        % 2
        == 1
}

fn distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn cross(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn intersects(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> bool {
    (0..2).all(|i| a[i].min(b[i]) <= c[i].max(d[i]) && c[i].min(d[i]) <= a[i].max(b[i]))
        && cross(a, b, c) * cross(a, b, d) <= 0.0
        && cross(c, d, a) * cross(c, d, b) <= 0.0
}
