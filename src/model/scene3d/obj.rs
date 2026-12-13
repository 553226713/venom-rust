use super::MeshModel;
use glam::{Vec2, Vec3};
use std::io;

fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        crate::localization::tr("Expected an OBJ mesh with valid faces"),
    )
}

impl MeshModel {
    pub(super) fn read_obj(mut reader: impl io::BufRead) -> io::Result<Self> {
        // Never resolve an OBJ's external material paths against the host filesystem.
        let (parts, _) = tobj::load_obj_buf(&mut reader, &tobj::GPU_LOAD_OPTIONS, |_| {
            Ok(Default::default())
        })
        .map_err(|_| invalid())?;
        let mut result = Self::default();
        for part in parts {
            let mesh = part.mesh;
            if mesh
                .positions
                .iter()
                .chain(&mesh.texcoords)
                .any(|v| !v.is_finite())
            {
                return Err(invalid());
            }
            let count = mesh.positions.len() / 3;
            if mesh.indices.iter().any(|&i| i as usize >= count)
                || (!mesh.texcoords.is_empty() && mesh.texcoords.len() != 2 * count)
            {
                return Err(invalid());
            }
            for face in mesh.indices.as_chunks::<3>().0 {
                let ids = [face[0], face[1], face[2]].map(|i| i as usize);
                let points = ids.map(|i| Vec3::from_slice(&mesh.positions[i * 3..]));
                let normal = (points[1] - points[0]).cross(points[2] - points[0]).abs();
                if normal.length_squared() == 0. {
                    continue;
                }
                let uv = if mesh.texcoords.is_empty() {
                    // Use the dominant projection plane for a diagnostic grid on unwrapped geometry.
                    points.map(|p| {
                        if normal.x >= normal.y && normal.x >= normal.z {
                            Vec2::new(p.z, -p.y)
                        } else if normal.y >= normal.z {
                            Vec2::new(p.x, p.z)
                        } else {
                            Vec2::new(p.x, -p.y)
                        }
                    })
                } else {
                    ids.map(|i| Vec2::new(mesh.texcoords[2 * i], 1. - mesh.texcoords[2 * i + 1]))
                };
                result.triangles.push((points, uv, None));
            }
        }
        if result.triangles.is_empty() {
            return Err(invalid());
        }
        Ok(result)
    }
}

#[test]
fn obj_handles_untextured_faces_and_rejects_invalid_meshes() {
    let model =
        MeshModel::read_obj(&b"mtllib missing.mtl\nv 0 0 0\nv 1 0 0\nv 0 1 0\nf -3 -2 -1\n"[..])
            .unwrap();
    assert_eq!(model.triangles.len(), 1);
    assert!(MeshModel::read_obj(&b"v 0 0 0\nf 1 2 8\n"[..]).is_err());
}
