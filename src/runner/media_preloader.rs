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
    cache: PathBuf,
    rate: Option<NonZeroU32>,
    job: Option<(MediaKey, JoinHandle<io::Result<PreparedMedia>>)>,
    retry_after: Instant,
}

impl MediaPreloader {
    pub(super) fn new(cache: PathBuf, rate: Option<NonZeroU32>) -> Self {
        Self {
            cache,
            rate,
            job: None,
            retry_after: Instant::now(),
        }
    }

    pub(super) fn step(
        &mut self,
        missing: Option<MediaKey>,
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
            && let Some(id) = missing
        {
            let cache = self.cache.clone();
            let expected = id.clone();
            let rate = self.rate;
            match thread::Builder::new()
                .name("media-preload".into())
                .spawn(move || preload(&cache, &expected.asset, rate))
            {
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

fn preload(cache: &Path, asset: &AssetRef, rate: Option<NonZeroU32>) -> io::Result<PreparedMedia> {
    let (id, extension) = match asset {
        AssetRef::Media { id, format } => (id, format.extension()),
        AssetRef::Image { id, format } => (id, format.extension()),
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
    let media = PreparedMedia::open(&path, asset, rate)?;
    if sha256(&path)? != *id {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "cached file changed during preload",
        ));
    }
    Ok(media)
}
