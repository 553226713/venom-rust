use super::MediaCue;

#[derive(Clone, Copy)]
pub struct CueDraft<'a> {
    pub cue: &'a MediaCue,
    pub track_id: &'a str,
}
