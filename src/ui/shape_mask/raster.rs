use venom::model::ProjectionShape;

pub fn rasterize(
    shape: &ProjectionShape,
    size: [usize; 2],
    extent: [f64; 2],
    pixels: [usize; 2],
) -> Vec<u8> {
    let [width, height] = size;
    let scale: [f64; 2] = std::array::from_fn(|axis| size[axis] as f64 / extent[axis]);
    let paths = shape.outline.flattened(0.22 / scale[0].max(scale[1]));
    let edges: Vec<_> = paths
        .iter()
        .flat_map(|path| {
            path.iter().zip(path.iter().cycle().skip(1)).map(|(a, b)| {
                let map =
                    |point: &[f64; 2]| std::array::from_fn::<_, 2, _>(|i| point[i] * scale[i]);
                (map(a), map(b))
            })
        })
        .collect();
    let mut coverage = vec![0_u8; width * height];
    let mut crossings = Vec::new();
    for (row, line) in coverage.chunks_exact_mut(width).enumerate() {
        for subpixel in [0.125, 0.375, 0.625, 0.875] {
            let y = row as f64 + subpixel;
            crossings.clear();
            for (a, b) in &edges {
                if (a[1] > y) != (b[1] > y) {
                    crossings.push(a[0] + (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]));
                }
            }
            crossings.sort_unstable_by(f64::total_cmp);
            for pair in crossings.as_chunks::<2>().0 {
                let start = pair[0].clamp(0.0, width as f64);
                let end = pair[1].clamp(0.0, width as f64);
                let first = start.floor() as usize;
                let past_last = end.ceil() as usize;
                let Some((first_alpha, rest)) = line[first..past_last].split_first_mut() else {
                    continue;
                };
                let first_coverage = (end.min(first as f64 + 1.0) - start).max(0.0);
                *first_alpha = first_alpha.saturating_add((first_coverage * 63.75).round() as u8);
                if let Some((last_alpha, interior)) = rest.split_last_mut() {
                    for alpha in interior {
                        *alpha = alpha.saturating_add(64);
                    }
                    let last_coverage = end - (past_last - 1) as f64;
                    *last_alpha = last_alpha.saturating_add((last_coverage * 63.75).round() as u8);
                }
            }
        }
    }
    if shape.feather > 0 {
        let radius = |axis: usize| {
            (f64::from(shape.feather) * size[axis] as f64 / pixels[axis] as f64 * 0.5).round()
                as usize
        };
        let mut scratch = vec![0; coverage.len()];
        for _ in 0..2 {
            blur(&coverage, &mut scratch, width, height, 1, radius(0));
            blur(&scratch, &mut coverage, height, width, width, radius(1));
        }
    }
    coverage
}

fn blur(source: &[u8], dest: &mut [u8], length: usize, lines: usize, stride: usize, radius: usize) {
    for line in 0..lines {
        let offset = if stride == 1 { line * length } else { line };
        let read = |index: usize| u32::from(source[offset + index * stride]);
        let divisor = (radius * 2 + 1) as u32;
        let mut sum: u32 = (0..=radius.min(length - 1)).map(read).sum();
        for i in 0..length {
            dest[offset + i * stride] = ((sum + divisor / 2) / divisor) as u8;
            if let Some(index) = i.checked_sub(radius) {
                sum -= read(index);
            }
            if i + radius + 1 < length {
                sum += read(i + radius + 1);
            }
        }
    }
}

pub fn resolution(pixels: [usize; 2], longest_edge: usize) -> [usize; 2] {
    let scale = (longest_edge as f64 / pixels[0].max(pixels[1]) as f64).min(1.0);
    pixels.map(|value| ((value as f64 * scale).round() as usize).max(1))
}

#[cfg(test)]
mod tests;
