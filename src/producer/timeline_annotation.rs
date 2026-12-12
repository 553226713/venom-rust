use std::io;

use crate::model::{FrameRange, Project, TimelineMarker};

use super::{EditCommand, EditContext, EditLabel, MergeKey};

pub enum TimelineAnnotation {
    AddMarker(u64),
    MoveMarker { id: String, frame: u64 },
    RenameMarker { id: String, name: String },
    RemoveMarker(String),
    SetIn(u64),
    SetOut(u64),
    ClearRange,
    SetLoop(bool),
}

impl TimelineAnnotation {
    pub(super) fn apply_to(self, project: &mut Project) -> io::Result<()> {
        let duration = project.duration_frames();
        let current = &project.timeline_settings;
        let mut settings = current.clone();
        let range = settings
            .work_area
            .and_then(|area| area.bounded(duration))
            .unwrap_or(FrameRange {
                start: 0,
                end: duration,
            });
        let missing = || io::Error::new(io::ErrorKind::NotFound, "Marker no longer exists");
        match self {
            Self::AddMarker(frame) => {
                let frame = frame.min(duration.saturating_sub(1));
                let number = (1..)
                    .find(|index| {
                        !settings
                            .markers
                            .iter()
                            .any(|marker| marker.name == format!("Marker {index}"))
                    })
                    .unwrap();
                settings.markers.push(TimelineMarker {
                    id: uuid::Uuid::new_v4().to_string(),
                    frame,
                    name: format!("Marker {number}"),
                });
            }
            Self::MoveMarker { id, frame } => {
                settings
                    .markers
                    .iter_mut()
                    .find(|marker| marker.id == id)
                    .ok_or_else(missing)?
                    .frame = frame.min(duration.saturating_sub(1));
            }
            Self::RenameMarker { id, name } => {
                if name.trim().is_empty() {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "Enter a marker name",
                    ));
                }
                settings
                    .markers
                    .iter_mut()
                    .find(|marker| marker.id == id)
                    .ok_or_else(missing)?
                    .name = name.trim().into();
            }
            Self::RemoveMarker(id) => {
                let index = settings
                    .markers
                    .iter()
                    .position(|marker| marker.id == id)
                    .ok_or_else(missing)?;
                settings.markers.remove(index);
            }
            Self::SetIn(frame) if frame < duration => {
                settings.work_area = Some(FrameRange {
                    start: frame,
                    end: if range.end > frame {
                        range.end
                    } else {
                        duration
                    },
                });
            }
            Self::SetOut(frame) if frame > 0 && frame <= duration => {
                settings.work_area = Some(FrameRange {
                    start: if range.start < frame { range.start } else { 0 },
                    end: frame,
                });
            }
            Self::SetIn(_) | Self::SetOut(_) => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "Set the loop boundary within the programme",
                ));
            }
            Self::ClearRange => settings.work_area = None,
            Self::SetLoop(value) => settings.looping = value,
        }
        if &settings != current {
            settings.markers.sort_by_key(|marker| marker.frame);
            project.timeline_settings = settings;
        }
        Ok(())
    }
}

impl EditCommand for TimelineAnnotation {
    type Output = ();

    fn label(&self) -> EditLabel {
        EditLabel::new(match self {
            Self::AddMarker(_) => "Add marker",
            Self::MoveMarker { .. } => "Move marker",
            Self::RenameMarker { .. } => "Rename marker",
            Self::RemoveMarker(_) => "Delete marker",
            Self::SetIn(_) => "Set loop in",
            Self::SetOut(_) => "Set loop out",
            Self::ClearRange => "Clear loop range",
            Self::SetLoop(true) => "Enable looping",
            Self::SetLoop(false) => "Disable looping",
        })
    }

    fn apply(self, project: &mut Project, _context: &EditContext<'_>) -> io::Result<Self::Output> {
        self.apply_to(project)
    }

    fn merge_key(&self) -> Option<MergeKey> {
        match self {
            Self::MoveMarker { id, .. } => Some(MergeKey::new(id, "marker-frame")),
            Self::RenameMarker { id, .. } => Some(MergeKey::new(id, "marker-name")),
            Self::SetIn(_) | Self::SetOut(_) => Some(MergeKey::new("timeline", "loop-range")),
            Self::AddMarker(_) | Self::RemoveMarker(_) | Self::ClearRange | Self::SetLoop(_) => {
                None
            }
        }
    }
}
