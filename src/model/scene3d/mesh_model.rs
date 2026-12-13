use super::super::ProjectAsset;
use glam::{Mat4, Vec2, Vec3};
use image::RgbImage;
use std::{io, path::Path};

#[derive(Default)]
pub struct MeshModel {
    pub triangles: Vec<([Vec3; 3], [Vec2; 3], Option<usize>)>,
    pub textures: Vec<RgbImage>,
}

fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        crate::localization::tr("Expected a self-contained triangle GLB with UV coordinates"),
    )
}

impl MeshModel {
    pub fn load(project: &Path, asset: &ProjectAsset) -> io::Result<Self> {
        let path = crate::project_file::asset_path(project, asset);
        crate::project_file::check_asset(asset, &path)?;
        Self::read(&path, asset.content.extension().unwrap_or_default())
    }
    pub fn cached(root: &Path, content: &crate::model::AssetRef) -> io::Result<Self> {
        let hash = content.content_id().ok_or_else(invalid)?;
        let ext = content
            .extension()
            .filter(|e| matches!(*e, "glb" | "obj"))
            .ok_or_else(invalid)?;
        let path = root.join(crate::asset_manager::cache_filename(hash, ext).ok_or_else(invalid)?);
        if crate::asset_manager::sha256(&path)? != hash {
            return Err(invalid());
        }
        Self::read(&path, ext)
    }
    fn read(path: &Path, ext: &str) -> io::Result<Self> {
        if ext == "obj" {
            return Self::read_obj(std::io::BufReader::new(std::fs::File::open(path)?));
        }
        let glb = gltf::Gltf::open(path).map_err(io::Error::other)?;
        let bytes = glb.blob.as_deref().ok_or_else(invalid)?;
        if glb.buffers().len() != 1
            || glb
                .images()
                .any(|i| matches!(i.source(), gltf::image::Source::Uri { .. }))
        {
            return Err(invalid());
        }
        let scene = glb
            .default_scene()
            .or_else(|| glb.scenes().next())
            .ok_or_else(invalid)?;
        let mut model = Self::default();
        let mut pending: Vec<_> = scene.nodes().map(|node| (node, Mat4::IDENTITY)).collect();
        let mut seen = std::collections::HashSet::new();
        let mut images = std::collections::HashMap::new();
        while let Some((node, parent)) = pending.pop() {
            if !seen.insert(node.index()) {
                return Err(invalid());
            }
            let matrix = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
            pending.extend(node.children().map(|child| (child, matrix)));
            let Some(mesh) = node.mesh() else { continue };
            for part in mesh.primitives() {
                if part.mode() != gltf::mesh::Mode::Triangles {
                    return Err(invalid());
                }
                let info = part
                    .material()
                    .pbr_metallic_roughness()
                    .base_color_texture();
                let reader = part.reader(|_| Some(bytes));
                let points: Vec<_> = reader
                    .read_positions()
                    .ok_or_else(invalid)?
                    .map(|p| matrix.transform_point3(p.into()))
                    .collect();
                let uv: Vec<_> = reader
                    .read_tex_coords(info.as_ref().map_or(0, |i| i.tex_coord()))
                    .ok_or_else(invalid)?
                    .into_f32()
                    .map(Vec2::from)
                    .collect();
                if uv.len() != points.len()
                    || points.iter().any(|p| !p.is_finite())
                    || uv.iter().any(|p| !p.is_finite())
                {
                    return Err(invalid());
                }
                let texture = if let Some(info) = info {
                    let source = info.texture().source();
                    let index = source.index();
                    if let std::collections::hash_map::Entry::Vacant(entry) = images.entry(index) {
                        let gltf::image::Source::View { view, .. } = source.source() else {
                            return Err(invalid());
                        };
                        let data = bytes
                            .get(
                                view.offset()
                                    ..view
                                        .offset()
                                        .checked_add(view.length())
                                        .ok_or_else(invalid)?,
                            )
                            .ok_or_else(invalid)?;
                        let image = image::load_from_memory(data).map_err(io::Error::other)?;
                        entry.insert(model.textures.len());
                        model.textures.push(image.thumbnail(1024, 1024).to_rgb8());
                    }
                    Some(images[&index])
                } else {
                    None
                };
                let indices: Vec<_> = match reader.read_indices() {
                    Some(i) => i.into_u32().collect(),
                    None => (0..points.len() as u32).collect(),
                };
                if indices.len() % 3 != 0 || indices.iter().any(|&i| i as usize >= points.len()) {
                    return Err(invalid());
                }
                for tri in indices.as_chunks::<3>().0 {
                    let ids = [tri[0], tri[1], tri[2]].map(|i| i as usize);
                    model
                        .triangles
                        .push((ids.map(|i| points[i]), ids.map(|i| uv[i]), texture));
                }
            }
        }
        if model.triangles.is_empty() {
            return Err(invalid());
        }
        Ok(model)
    }
}
