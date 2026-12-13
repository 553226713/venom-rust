use eframe::egui::Pos2;

/// Sutherland–Hodgman clipping of a convex polygon against a convex polygon.
/// Used to keep projector footprints inside the screen they land on.
pub(super) fn clip(subject: &[Pos2], clip: &[Pos2]) -> Vec<Pos2> {
    if subject.len() < 3 || clip.len() < 3 {
        return Vec::new();
    }
    let signed_area: f32 = (0..clip.len())
        .map(|index| {
            let a = clip[index];
            let b = clip[(index + 1) % clip.len()];
            a.x * b.y - b.x * a.y
        })
        .sum();
    let sign = if signed_area >= 0. { 1. } else { -1. };
    let mut output = subject.to_vec();
    for index in 0..clip.len() {
        let a = clip[index];
        let b = clip[(index + 1) % clip.len()];
        let inside =
            |p: Pos2| sign * ((b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)) >= -1e-4;
        let input = std::mem::take(&mut output);
        if input.is_empty() {
            break;
        }
        for current_index in 0..input.len() {
            let current = input[current_index];
            let previous = input[(current_index + input.len() - 1) % input.len()];
            let current_inside = inside(current);
            let previous_inside = inside(previous);
            if current_inside {
                if !previous_inside && let Some(point) = intersection(previous, current, a, b) {
                    output.push(point);
                }
                output.push(current);
            } else if previous_inside && let Some(point) = intersection(previous, current, a, b) {
                output.push(point);
            }
        }
    }
    output
}

fn intersection(p: Pos2, q: Pos2, a: Pos2, b: Pos2) -> Option<Pos2> {
    let r = q - p;
    let s = b - a;
    let denominator = r.x * s.y - r.y * s.x;
    if denominator.abs() < 1e-6 {
        return None;
    }
    let t = ((a - p).x * s.y - (a - p).y * s.x) / denominator;
    Some(p + r * t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::pos2;

    #[test]
    fn clips_a_polygon_to_a_square() {
        let bounds = [pos2(0., 0.), pos2(1., 0.), pos2(1., 1.), pos2(0., 1.)];
        let subject = [
            pos2(-1., 0.25),
            pos2(0.5, 0.25),
            pos2(0.5, 0.75),
            pos2(-1., 0.75),
        ];
        let result = clip(&subject, &bounds);
        assert!(result.len() >= 3);
        assert!(
            result
                .iter()
                .all(|point| point.x >= -1e-4 && point.x <= 1. + 1e-4)
        );
        assert!(
            result
                .iter()
                .all(|point| point.y >= -1e-4 && point.y <= 1. + 1e-4)
        );
        assert!(result.iter().any(|point| (point.x - 0.5).abs() < 1e-4));
    }
}
