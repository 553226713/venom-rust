use super::*;

pub(crate) fn gpu() -> Option<Gpu> {
    let instance = Instance::default();
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&RequestAdapterOptions {
        power_preference: PowerPreference::HighPerformance,
        ..Default::default()
    })) else {
        eprintln!("no GPU adapter");
        return None;
    };
    eprintln!("{:?}", adapter.get_info());
    let (d, q) = pollster::block_on(adapter.request_device(&DeviceDescriptor::default())).unwrap();
    Some(Gpu::new(d, q))
}
pub(crate) fn sample(g: &Gpu, t: &Texture, x: u32, y: u32) -> [u8; 8] {
    let mut enc = g.device.create_command_encoder(&Default::default());
    let buf = g.device.create_buffer(&BufferDescriptor {
        label: None,
        size: 8,
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut src = t.as_image_copy();
    src.origin = Origin3d { x, y, z: 0 };
    enc.copy_texture_to_buffer(
        src,
        TexelCopyBufferInfo {
            buffer: &buf,
            layout: Default::default(),
        },
        Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
    );
    g.queue.submit([enc.finish()]);
    buf.slice(..).map_async(MapMode::Read, |r| r.unwrap());
    g.device.poll(PollType::wait_indefinitely()).unwrap();
    let bytes = buf.slice(..).get_mapped_range().unwrap();
    bytes[..].try_into().unwrap()
}
#[test]
fn nearest_plane_is_picked_even_when_drawn_first() {
    let Some(g) = gpu() else { return };
    let mut near = SceneObject::new(venom::model::Primitive::TEMPLATES[1].clone(), "near".into());
    near.position.z = -1.;
    let mut far = near.clone();
    far.position.z = -2.;
    let mut scene = Scene::default();
    scene.update(&g, &[near, far], |_| None, false).unwrap();
    assert_eq!(scene.meshes.len(), 1);
    let s = Surface::new(&g, [32, 32]);
    s.render(
        &g,
        &scene,
        glam::Mat4::orthographic_rh(-3., 3., 0., 3., 0., 10.),
        None,
        false,
        false,
    );
    let hit = sample(&g, &s.hits, 16, 16);
    assert_eq!(u32::from_le_bytes(hit[..4].try_into().unwrap()), 1);
    assert!((f32::from_le_bytes(hit[4..].try_into().unwrap()) - 0.1).abs() < 0.0001);
}

#[test]
#[ignore = "requires an idle GPU for timing"]
fn million_triangle_geometry_timing() {
    use glam::{Mat4, vec2, vec3};
    let g = gpu().expect("GPU timing requires an adapter");
    let mut model = MeshModel::default();
    let point = |x: u32, y: u32| vec2(x as f32 / 1024., y as f32 / 512.);
    for y in 0..512 {
        for x in 0..1024 {
            let a = point(x, y);
            let b = point(x + 1, y);
            let c = point(x + 1, y + 1);
            let d = point(x, y + 1);
            for tri in [[a, b, c], [a, c, d]] {
                model.triangles.push((
                    tri.map(|q| vec3(q.x * 2. - 1., q.y * 2. - 1., -1.)),
                    tri,
                    None,
                ));
            }
        }
    }
    let obj = SceneObject::new(
        venom::model::Primitive::Obj {
            asset_id: "grid".into(),
        },
        "grid".into(),
    );
    let mut scene = Scene::default();
    scene.update(&g, &[obj], |_| Some(&model), false).unwrap();
    drop(model);
    let target = Surface::new(&g, [1920, 1080]);
    let mut timings = Vec::new();
    for i in 0..220 {
        let matrix = Mat4::orthographic_rh(-1., 1., -1., 1., 0., 10.)
            * Mat4::from_rotation_z(i as f32 * 0.001);
        let start = std::time::Instant::now();
        target.render(&g, &scene, matrix, None, true, false);
        g.device.poll(PollType::wait_indefinitely()).unwrap();
        if i >= 20 {
            timings.push(start.elapsed().as_secs_f64() * 1000.);
        }
    }
    timings.sort_by(f64::total_cmp);
    eprintln!(
        "1080p geometry (submission through completion), ms: median {:.3}, p95 {:.3}, p99 {:.3}, >16.67ms {}/200",
        timings[99],
        timings[189],
        timings[197],
        timings.iter().filter(|v| **v > 16.67).count()
    );
}
