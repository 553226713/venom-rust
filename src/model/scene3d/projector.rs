use glam::{EulerRot, Mat4, Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::io;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Projector {
    pub enabled: bool,
    pub position: Vec3,
    pub rotation: Vec3,
    pub throw_ratio: f32,
    pub shift: Vec2,
    pub auto_blend: bool,
    /// Surveyed world positions paired with normalized, unwarped image measurements.
    pub points: Vec<(Vec3, Vec2)>,
}
impl Default for Projector {
    fn default() -> Self {
        Self {
            enabled: false,
            position: Vec3::new(0., 1.5, 10.),
            rotation: Vec3::ZERO,
            throw_ratio: 1.,
            shift: Vec2::ZERO,
            auto_blend: false,
            points: vec![],
        }
    }
}
impl Projector {
    pub fn validate(&self) -> io::Result<()> {
        if !self.position.is_finite()
            || self.position.abs().max_element() > 10000.
            || !self.rotation.is_finite()
            || self.rotation.abs().max_element() > 360.
            || !(0.05..=20.).contains(&self.throw_ratio)
            || !self.shift.is_finite()
            || self.shift.abs().max_element() > 2.
            || self.points.len() > 128
            || self.points.iter().any(|(p, q)| {
                !p.is_finite()
                    || !q.is_finite()
                    || p.abs().max_element() > 10000.
                    || q.min_element() < 0.
                    || q.max_element() > 1.
            })
        {
            return Err(io::Error::other(crate::localization::tr(
                "Invalid projector parameters",
            )));
        }
        Ok(())
    }
    pub fn matrix(&self, aspect: f32) -> Mat4 {
        let [x, y, z] = self.rotation.to_array().map(f32::to_radians);
        let view = Mat4::from_quat(Quat::from_euler(EulerRot::ZYX, z, y, x).conjugate())
            * Mat4::from_translation(-self.position);
        let mut lens = Mat4::perspective_rh(
            2. * (0.5 / (aspect * self.throw_ratio)).atan(),
            aspect,
            0.05,
            50000.,
        );
        lens.z_axis.x = -2. * self.shift.x;
        lens.z_axis.y = 2. * self.shift.y;
        lens * view
    }
    pub fn project(&self, p: Vec3, size: Vec2) -> Option<Vec2> {
        let clip = self.matrix(size.x / size.y) * p.extend(1.);
        (clip.z > 0. && clip.w > 0.).then(|| {
            (clip.truncate().truncate() / clip.w * Vec2::new(0.5, -0.5) + Vec2::splat(0.5)) * size
        })
    }
    pub fn rms(&self, size: Vec2) -> Option<f32> {
        if self.points.is_empty() {
            return None;
        }
        let mut sum = 0.;
        for &(p, q) in &self.points {
            sum += self.project(p, size)?.distance_squared(q * size)
        }
        Some((sum / self.points.len() as f32).sqrt())
    }
    /// Damped least squares on pose with fixed, independently measured lens intrinsics.
    pub fn solve(&self, size: Vec2) -> Option<Self> {
        if self.points.len() < 4 {
            return None;
        }
        let (a, b) = self.points[0];
        let spread = self.points.iter().any(|(x, u)| {
            self.points.iter().any(|(y, v)| {
                (*x - a).cross(*y - a).length_squared() > 1e-10
                    && (*u - b).perp_dot(*v - b).abs() > 1e-7
            })
        });
        if !spread {
            return None;
        }
        let mut best = self.clone();
        let mut error = best.rms(size)?;
        let mut damping = 0.001;
        for _ in 0..60 {
            let mut a = [[0f64; 7]; 6];
            for &(world, target) in &self.points {
                let base = best.project(world, size)?;
                let residual = target * size - base;
                let mut j = [Vec2::ZERO; 6];
                for (k, col) in j.iter_mut().enumerate() {
                    let mut trial = best.clone();
                    let step = if k < 3 { 0.001 } else { 0.01 };
                    trial.adjust(k, step);
                    *col = (trial.project(world, size)? - base) / step;
                }
                for i in 0..6 {
                    for k in 0..6 {
                        a[i][k] += j[i].dot(j[k]) as f64;
                    }
                    a[i][6] += j[i].dot(residual) as f64;
                }
            }
            for (i, row) in a.iter_mut().enumerate() {
                row[i] += damping * row[i].max(1.);
            }
            for i in 0..6 {
                let pivot = a[i][i];
                if pivot.abs() < 1e-12 {
                    return None;
                }
                for v in &mut a[i] {
                    *v /= pivot;
                }
                let row = a[i];
                for (k, r) in a.iter_mut().enumerate() {
                    if k != i {
                        let factor = r[i];
                        for (x, y) in r.iter_mut().zip(row) {
                            *x -= factor * y;
                        }
                    }
                }
            }
            let mut trial = best.clone();
            for (k, row) in a.iter().enumerate() {
                trial.adjust(k, row[6] as f32);
            }
            if let Some(next) = trial.rms(size)
                && next < error
                && trial.validate().is_ok()
            {
                best = trial;
                error = next;
                damping = (damping * 0.3).max(1e-8);
                if error < 0.01 {
                    break;
                }
            } else {
                damping *= 10.;
                if damping > 1e8 {
                    break;
                }
            }
        }
        (error < self.rms(size)? || error < 0.01).then_some(best)
    }
    fn adjust(&mut self, i: usize, d: f32) {
        if i < 3 {
            self.position[i] += d
        } else {
            self.rotation[i - 3] += d
        }
    }
}

#[test]
fn solve_known_pose_with_pixel_residuals() {
    let size = Vec2::new(1920., 1080.);
    let mut p = Projector::default();
    assert!(p.project(Vec3::new(0., 1.5, 12.), size).is_none());
    assert_eq!(p.project(Vec3::new(0., 1.5, 0.), size), Some(size * 0.5));
    p.shift = Vec2::new(0.04, -0.02);
    for x in [-2., 0., 2.] {
        for y in [0., 3.] {
            let world = Vec3::new(x, y, x * x * 0.3);
            p.points
                .push((world, p.project(world, size).unwrap() / size));
        }
    }
    p.position += Vec3::new(0.2, -0.1, 0.4);
    p.rotation = Vec3::new(1., 2., -1.);
    assert!(p.rms(size).unwrap() > 10.);
    let solved = p.solve(size).unwrap();
    assert!(solved.rms(size).unwrap() < 0.05);
    assert!(solved.position.distance(Projector::default().position) < 0.002);
    p.points.fill((Vec3::ZERO, Vec2::splat(0.5)));
    assert!(p.solve(size).is_none());
    p.throw_ratio = 0.;
    assert!(p.validate().is_err());
}
