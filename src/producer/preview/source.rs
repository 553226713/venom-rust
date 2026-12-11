use std::path::PathBuf;

use crate::model::AssetRef;

use super::request::MediaRequest;

pub(super) struct PreviewSource<T> {
    pub id: String,
    pub path: PathBuf,
    pub content: AssetRef,
    pub media: T,
}

impl<T> PreviewSource<T> {
    pub fn new(request: &MediaRequest<'_>, media: T) -> Self {
        Self {
            id: request.cue_id.into(),
            path: request.path.clone(),
            content: request.content.clone(),
            media,
        }
    }

    pub fn matches(&self, request: &MediaRequest<'_>) -> bool {
        self.id == request.cue_id && self.path == request.path && &self.content == request.content
    }
}
