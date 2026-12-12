use std::{
    fs, io,
    path::{Path, PathBuf},
};

use crate::{
    asset_manager::{ProjectAssetStore, sha256},
    model::{AssetRef, Project, ProjectAsset},
};

use super::storage::parent;

pub fn asset_path(project_path: &Path, asset: &ProjectAsset) -> PathBuf {
    parent(project_path).join(&asset.source)
}

pub fn check_assets(project: &Project, project_path: &Path) -> io::Result<()> {
    for asset in &project.assets {
        check_asset(asset, &asset_path(project_path, asset))?;
    }
    Ok(())
}

/// Relinks the same content. Importing different content is a separate edit.
pub fn relink_asset(
    project: &mut Project,
    project_path: &Path,
    id: &str,
    source: &Path,
) -> io::Result<()> {
    let asset = project
        .assets
        .iter_mut()
        .find(|asset| asset.id == id)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, format!("Unknown asset {id:?}")))?;
    if asset.managed {
        return ProjectAssetStore::new(project_path)?.restore(asset, source);
    }
    let reference = source_reference(project_path, source)?;
    check_asset(asset, &parent(project_path).join(&reference))?;
    asset.source = reference;
    Ok(())
}

pub fn source_reference(project_path: &Path, source: &Path) -> io::Result<PathBuf> {
    let directory = fs::canonicalize(parent(project_path))?;
    let source = fs::canonicalize(source)?;
    if let Ok(relative) = source.strip_prefix(directory) {
        // Keep descendant paths portable in the JSON on both platforms.
        let portable = relative
            .iter()
            .map(|part| part.to_str())
            .collect::<Option<Vec<_>>>();
        if let Some(parts) = portable {
            return Ok(PathBuf::from(parts.join("/")));
        }
    }
    Ok(source)
}

pub(crate) fn check_asset(asset: &ProjectAsset, path: &Path) -> io::Result<()> {
    let result = (|| {
        if !path.metadata()?.is_file() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Expected a regular file",
            ));
        }
        let expected = match &asset.content {
            AssetRef::Image { id, .. } | AssetRef::Media { id, .. } | AssetRef::File { id, .. } => {
                id
            }
            AssetRef::TestPattern => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Expected hashed media",
                ));
            }
        };
        if sha256(path)? != *expected {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "SHA-256 mismatch",
            ));
        }
        Ok(())
    })();
    result.map_err(|error: io::Error| {
        io::Error::new(
            error.kind(),
            format!("Asset {:?} at {}: {error}", asset.id, path.display()),
        )
    })
}
