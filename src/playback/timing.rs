use crate::model::{FrameRange, FrameRate, Project, ShowSection, Timeline};

#[derive(Clone, Copy)]
pub(crate) struct Timing<'a> {
    pub(crate) frame_rate: FrameRate,
    pub(crate) last_frame: u64,
    pub(crate) looping: Option<FrameRange>,
    pub(crate) sections: &'a [ShowSection],
}

impl<'a> From<&'a Timeline> for Timing<'a> {
    fn from(timeline: &'a Timeline) -> Self {
        Self {
            frame_rate: timeline.frame_rate,
            last_frame: timeline.last_frame(),
            sections: timeline
                .program
                .as_ref()
                .map_or(&[], |program| &program.timeline_settings.sections),
            looping: timeline.program.as_ref().and_then(|program| {
                program
                    .timeline_settings
                    .loop_range(timeline.cue.duration_frames.get())
            }),
        }
    }
}

impl<'a> From<&'a Project> for Timing<'a> {
    fn from(project: &'a Project) -> Self {
        Self {
            frame_rate: project.frame_rate,
            last_frame: project.duration_frames().saturating_sub(1),
            sections: &project.timeline_settings.sections,
            looping: project
                .timeline_settings
                .loop_range(project.duration_frames()),
        }
    }
}

impl<'a> Timing<'a> {
    pub(crate) fn has_section(self, frame: u64) -> bool {
        frame <= self.last_frame
            && self
                .sections
                .binary_search_by_key(&frame, |section| section.start_frame)
                .is_ok()
    }

    pub(crate) fn active_sections(self) -> &'a [ShowSection] {
        &self.sections[..self
            .sections
            .partition_point(|section| section.start_frame <= self.last_frame)]
    }

    pub(crate) fn section_at(self, frame: u64) -> Option<(&'a ShowSection, u64)> {
        let sections = self.active_sections();
        let next = sections.partition_point(|section| section.start_frame <= frame);
        let active = sections.get(next.checked_sub(1)?)?;
        let end = sections
            .get(next)
            .map_or(self.last_frame + 1, |section| section.start_frame);
        Some((active, end))
    }
}
