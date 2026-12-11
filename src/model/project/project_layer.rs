use super::{MediaCue, TrackSettings};

/// Layer order in the project is back to front. Cues are in start-frame order.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectLayer {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "TrackSettings::is_default")]
    pub settings: TrackSettings,
    pub cues: Vec<MediaCue>,
}

impl ProjectLayer {
    pub(crate) fn ensure_unlocked(&self) -> std::io::Result<()> {
        if self.settings.locked {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                format!("Track {:?} is locked", self.name),
            ));
        }
        Ok(())
    }
    /// Requires the ordered, non-overlapping intervals enforced by project validation.
    pub fn cue_at(&self, frame: u64) -> Option<&MediaCue> {
        let index = self.cues.partition_point(|cue| cue.start_frame <= frame);
        let cue = self.cues.get(index.checked_sub(1)?)?;
        cue.source_frame_at(frame).map(|_| cue)
    }
}
