use std::{collections::BTreeMap, io, path::Path};

use crate::{
    media::{VideoProbe, image_format, read_image},
    model::{AssetRef, Project, ProjectAsset},
    project_file,
};

use super::{AssetHealth, AssetStatus};

/// Derives library health and usage without persisting runtime state.
pub struct AssetCatalog;

impl AssetCatalog {
    pub fn statuses(
        project: &Project,
        project_path: &Path,
        verify: bool,
    ) -> BTreeMap<String, AssetStatus> {
        project
            .assets
            .iter()
            .map(|asset| {
                (
                    asset.id.clone(),
                    Self::status(project, project_path, asset, verify),
                )
            })
            .collect()
    }

    pub fn status(
        project: &Project,
        project_path: &Path,
        asset: &ProjectAsset,
        verify: bool,
    ) -> AssetStatus {
        let cue_ids = project
            .asset_usage(&asset.id)
            .into_iter()
            .map(str::to_owned)
            .collect();
        let path = project_file::asset_path(project_path, asset);
        let result = Self::inspect(asset, &path, verify);
        let (health, detail) = match result {
            Ok(()) => (AssetHealth::Ready, None),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                (AssetHealth::Missing, Some(error.to_string()))
            }
            Err(error) if error.kind() == io::ErrorKind::InvalidData => {
                (AssetHealth::Corrupt, Some(error.to_string()))
            }
            Err(error) => (AssetHealth::Unreadable, Some(error.to_string())),
        };
        AssetStatus {
            health,
            detail,
            cue_ids,
        }
    }

    fn inspect(asset: &ProjectAsset, path: &Path, verify: bool) -> io::Result<()> {
        let metadata = path.metadata()?;
        if !metadata.is_file() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Expected a regular media file",
            ));
        }
        if asset
            .size_bytes
            .is_some_and(|expected| expected != metadata.len())
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Managed media size differs from the project",
            ));
        }
        if !verify {
            return Ok(());
        }
        project_file::check_asset(asset, path)?;
        match &asset.content {
            AssetRef::Image { format, .. } => {
                image_format(path)?;
                read_image(path, *format)?;
            }
            AssetRef::Media { .. } => {
                VideoProbe::open(path)?;
            }
            AssetRef::File { .. } => {}
            AssetRef::TestPattern => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Expected file-backed media",
                ));
            }
        }
        Ok(())
    }
}
