use std::{
    io,
    num::NonZeroU32,
    path::{Path, PathBuf},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use crate::{
    asset_manager::{cache_filename, sha256},
    model::AssetRef,
};

use super::{media_key::MediaKey, prepared_media::PreparedMedia};

pub(super) struct MediaPreloader {
    pub(super) peer: Option<(std::net::SocketAddr, String)>,
    cache: PathBuf,
    rate: Option<NonZeroU32>,
    job: Option<(MediaKey, JoinHandle<io::Result<PreparedMedia>>)>,
    progress: std::sync::Arc<std::sync::Mutex<Option<(u64, u64)>>>,
    retry_after: Instant,
}

impl MediaPreloader {
    pub(super) fn new(cache: PathBuf, rate: Option<NonZeroU32>) -> Self {
        Self {
            peer: None,
            cache,
            rate,
            job: None,
            progress: Default::default(),
            retry_after: Instant::now(),
        }
    }

    pub(super) fn report(&self, report: &mut crate::protocol::NodeReport) {
        if let Some((key, _)) = &self.job
            && let Some(id) = key.asset.content_id()
            && let Some(asset) = report
                .assets
                .iter_mut()
                .find(|asset| asset.content_id == id)
        {
            asset.transfer = *self.progress.lock().unwrap();
        }
    }

    pub(super) fn step(
        &mut self,
        missing: Option<(MediaKey, bool)>,
    ) -> Option<(MediaKey, io::Result<PreparedMedia>)> {
        if self.job.as_ref().is_some_and(|(_, job)| job.is_finished()) {
            let (id, job) = self.job.take().unwrap();
            let result = job
                .join()
                .unwrap_or_else(|_| Err(io::Error::other("media preload worker failed")));
            if result.is_err() {
                self.retry_after = Instant::now() + Duration::from_secs(1);
            }
            return Some((id, result));
        }
        if self.job.is_none()
            && Instant::now() >= self.retry_after
            && let Some((id, resident)) = missing
        {
            let cache = self.cache.clone();
            let expected = id.clone();
            let rate = self.rate;
            let peer = self.peer.clone();
            let progress = self.progress.clone();
            *progress.lock().unwrap() = None;
            match thread::Builder::new()
                .name("media-preload".into())
                .spawn(move || {
                    if let Some((address, token)) = peer {
                        super::download::fetch(
                            address,
                            &token,
                            &cache,
                            &expected.asset,
                            |offset, total| *progress.lock().unwrap() = Some((offset, total)),
                        )?;
                    }
                    preload(&cache, &expected.asset, rate, resident)
                }) {
                Ok(job) => self.job = Some((id, job)),
                Err(error) => {
                    self.retry_after = Instant::now() + Duration::from_secs(1);
                    return Some((id, Err(error)));
                }
            }
        }
        None
    }
}

fn preload(
    cache: &Path,
    asset: &AssetRef,
    rate: Option<NonZeroU32>,
    resident: bool,
) -> io::Result<PreparedMedia> {
    let (id, extension) = match asset {
        AssetRef::Media { id, format } => (id, format.extension()),
        AssetRef::Image { id, format } => (id, format.extension()),
        AssetRef::File { extension, .. } if matches!(extension.as_str(), "glb" | "obj") => {
            return crate::model::MeshModel::cached(cache, asset)
                .map(|m| PreparedMedia::Model(std::sync::Arc::new(m)));
        }
        AssetRef::File { .. } => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "file assets are not playable",
            ));
        }
        AssetRef::TestPattern => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "no asset to preload",
            ));
        }
    };
    let filename = cache_filename(id, extension)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "invalid asset hash"))?;
    let path = cache.join(filename);
    let actual = sha256(&path)
        .map_err(|error| io::Error::new(error.kind(), format!("{}: {error}", path.display())))?;
    if actual != *id {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{}: SHA-256 mismatch", path.display()),
        ));
    }
    if !resident {
        match asset {
            AssetRef::Media { format, .. }
                if crate::media::VideoProbe::open(&path)?.format == *format => {}
            AssetRef::Image { format, .. } if crate::media::image_format(&path)? == *format => {
                let (w, h) = image::image_dimensions(&path).map_err(io::Error::other)?;
                if w > 3840 || h > 2160 {
                    return Err(io::Error::other("image exceeds playback size limit"));
                }
            }
            _ => return Err(io::Error::other("cached media format mismatch")),
        }
        return Ok(PreparedMedia::Verified);
    }
    let media = PreparedMedia::open(&path, asset, rate)?;
    if sha256(&path)? != *id {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "cached file changed during preload",
        ));
    }
    Ok(media)
}
