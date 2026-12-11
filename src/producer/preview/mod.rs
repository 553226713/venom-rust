//! Bounded local media preparation for the Producer's timeline preview.

mod content;
mod frame;
mod request;
mod source;

pub use crate::model::CueDraft;
pub use content::PreviewContent;
pub use frame::PreviewFrame;

use std::{
    io,
    thread::{self, JoinHandle},
};

use crate::{
    media::VisualMedia,
    model::{MediaCue, ProjectAsset},
    project_file,
};

use super::Document;
use request::MediaRequest;
use source::PreviewSource;

#[derive(Default)]
pub struct Preview {
    loaded: Vec<PreviewSource<io::Result<VisualMedia>>>,
    opening: Option<PreviewSource<JoinHandle<io::Result<VisualMedia>>>>,
}

impl Preview {
    pub fn frames<'a>(
        &mut self,
        document: &'a Document,
        frame: u64,
        drafts: &[CueDraft<'a>],
        solo: Option<&str>,
    ) -> Vec<PreviewFrame<'a>> {
        let project = document.project();
        let active: Vec<_> = project
            .scene_at(frame, drafts, solo)
            .map(|sample| {
                let asset = project.asset_for(sample.cue);
                (sample, asset)
            })
            .collect();
        let mut next: Option<(u64, MediaRequest<'_>)> = None;
        for layer in project.visible_layers(solo) {
            let following = layer.cues.partition_point(|cue| cue.start_frame <= frame);
            if let Some(cue) = layer
                .cues
                .get(following)
                .filter(|cue| !drafts.iter().any(|draft| draft.cue.id == cue.id))
                && next
                    .as_ref()
                    .is_none_or(|(start, _)| cue.start_frame < *start)
                && let Some(asset) = project.asset_for(cue)
            {
                next = Some((
                    cue.start_frame,
                    Self::request(
                        document,
                        cue,
                        asset,
                        project.frame_rate.frame_time(cue.source_in_frame),
                    ),
                ));
            }
        }
        let mut requests: Vec<_> = active
            .iter()
            .filter_map(|(sample, asset)| {
                Some(Self::request(
                    document,
                    sample.cue,
                    (*asset)?,
                    sample.video_time?,
                ))
            })
            .collect();
        requests.extend(next.into_iter().map(|(_, request)| request));
        self.prepare(&requests);

        active
            .into_iter()
            .map(|(sample, asset)| {
                let cue = sample.cue;
                let (name, content) = if sample.source_frame.is_none() {
                    (
                        asset.map_or("Media", |asset| asset.name.as_str()),
                        PreviewContent::Transparent,
                    )
                } else if let Some(asset) = asset {
                    let request = requests
                        .iter()
                        .find(|request| request.cue_id == cue.id)
                        .expect("active media has a request");
                    (asset.name.as_str(), self.content(request))
                } else {
                    ("Test pattern", PreviewContent::Pattern)
                };
                PreviewFrame {
                    cue_id: &cue.id,
                    surface: sample.surface,
                    placement: sample.placement,
                    name,
                    output: sample.output,
                    gain: sample.gain,
                    blend_outgoing: sample.blend_outgoing,
                    content,
                }
            })
            .collect()
    }

    fn request<'a>(
        document: &Document,
        cue: &'a MediaCue,
        asset: &'a ProjectAsset,
        time: std::time::Duration,
    ) -> MediaRequest<'a> {
        MediaRequest {
            cue_id: &cue.id,
            path: project_file::asset_path(document.path(), asset),
            content: &asset.content,
            time,
        }
    }

    fn prepare(&mut self, requests: &[MediaRequest<'_>]) {
        if self
            .opening
            .as_ref()
            .is_some_and(|source| source.media.is_finished())
        {
            let opening = self.opening.take().unwrap();
            let PreviewSource {
                id,
                path,
                content,
                media,
            } = opening;
            let media = media
                .join()
                .unwrap_or_else(|_| Err(io::Error::other("media worker failed")));
            self.loaded.push(PreviewSource {
                id,
                path,
                content,
                media,
            });
        }
        self.loaded
            .retain(|source| requests.iter().any(|request| source.matches(request)));

        // Keep active cues and the nearest upcoming media. Only one open runs at a time.
        let wanted = requests
            .iter()
            .find(|request| !self.loaded.iter().any(|source| source.matches(request)));
        if self.opening.is_none()
            && let Some(request) = wanted
        {
            let path = request.path.clone();
            let content = request.content.clone();
            let time = request.time;
            match thread::Builder::new()
                .name("preview-media".into())
                .spawn(move || {
                    let media = VisualMedia::open(&path, &content)?;
                    media.frame_at(time);
                    Ok(media)
                }) {
                Ok(worker) => self.opening = Some(PreviewSource::new(request, worker)),
                Err(error) => self.loaded.push(PreviewSource::new(request, Err(error))),
            }
        }
    }

    fn content(&self, request: &MediaRequest<'_>) -> PreviewContent {
        match self
            .loaded
            .iter()
            .find(|source| source.matches(request))
            .map(|source| &source.media)
        {
            Some(Ok(media)) => match media.frame_at(request.time) {
                Some(frame) => PreviewContent::Media(frame),
                None => media
                    .error()
                    .map_or(PreviewContent::Loading, PreviewContent::Unavailable),
            },
            Some(Err(error)) => PreviewContent::Unavailable(error.to_string()),
            None => PreviewContent::Loading,
        }
    }
}
