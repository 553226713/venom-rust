use std::{path::PathBuf, time::Duration};

use crate::model::AssetRef;

pub(super) struct MediaRequest<'a> {
    pub cue_id: &'a str,
    pub path: PathBuf,
    pub content: &'a AssetRef,
    pub time: Duration,
}
