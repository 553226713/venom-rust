use std::ops::RangeInclusive;

use venom::model::Project;

use super::timeline_window::TimelineWindow;

pub struct TimelineSnap<'a> {
    tolerance: u64,
    fixed: Vec<u64>,
    edges: Vec<(&'a str, u64)>,
}

impl<'a> TimelineSnap<'a> {
    pub fn new(
        project: &'a Project,
        playhead: u64,
        window: TimelineWindow,
        width: f32,
        enabled: bool,
        grid_steps: Option<u64>,
    ) -> Self {
        let tolerance = if enabled && width > 0.0 {
            (7.0 * window.span as f64 / f64::from(width)).floor() as u64
        } else {
            0
        };
        let mut fixed = Vec::new();
        let mut edges = Vec::new();
        if tolerance > 0 {
            fixed.push(playhead);
            fixed.extend(
                project
                    .timeline_settings
                    .markers
                    .iter()
                    .map(|marker| marker.frame),
            );
            fixed.extend(
                project
                    .timeline_settings
                    .sections
                    .iter()
                    .map(|section| section.start_frame),
            );
            if let Some(area) = project.timeline_settings.work_area {
                fixed.extend([area.start, area.end]);
            }
            if let Some(steps) = grid_steps {
                fixed.extend(window.ticks(steps));
            }
            let from = window.start.saturating_sub(tolerance);
            let through = window.end().saturating_add(tolerance);
            for track in &project.layers {
                let start = track.cues.partition_point(|cue| cue.end_frame() < from);
                for cue in track.cues[start..]
                    .iter()
                    .take_while(|cue| cue.start_frame <= through)
                {
                    edges.extend([
                        (cue.id.as_str(), cue.start_frame),
                        (cue.id.as_str(), cue.end_frame()),
                    ]);
                }
            }
        }
        Self {
            tolerance,
            fixed,
            edges,
        }
    }

    pub fn point(
        &self,
        frame: u64,
        allowed: &RangeInclusive<u64>,
        exclude: Option<&str>,
    ) -> (u64, Option<u64>) {
        self.point_excluding(frame, allowed, |id| Some(id) == exclude)
    }

    pub fn point_excluding(
        &self,
        frame: u64,
        allowed: &RangeInclusive<u64>,
        exclude: impl Fn(&str) -> bool,
    ) -> (u64, Option<u64>) {
        let hit = self
            .candidates(exclude)
            .filter(|target| allowed.contains(target))
            .filter(|target| target.abs_diff(frame) <= self.tolerance)
            .min_by_key(|target| target.abs_diff(frame));
        (hit.unwrap_or(frame), hit)
    }

    pub fn span(
        &self,
        start: u64,
        duration: u64,
        allowed: &RangeInclusive<u64>,
        exclude: &str,
    ) -> (u64, Option<u64>) {
        self.span_excluding(start, duration, allowed, |id| id == exclude)
    }

    pub fn span_excluding(
        &self,
        start: u64,
        duration: u64,
        allowed: &RangeInclusive<u64>,
        exclude: impl Fn(&str) -> bool,
    ) -> (u64, Option<u64>) {
        let end = start.saturating_add(duration);
        let hit = self
            .candidates(exclude)
            .flat_map(|target| {
                [
                    (Some(target), target, target.abs_diff(start)),
                    (target.checked_sub(duration), target, target.abs_diff(end)),
                ]
            })
            .filter_map(|(position, target, distance)| {
                let position = position.filter(|position| allowed.contains(position))?;
                (distance <= self.tolerance).then_some((position, target, distance))
            })
            .min_by_key(|(_, _, distance)| *distance);
        hit.map_or((start, None), |(position, target, _)| {
            (position, Some(target))
        })
    }

    fn candidates<'b>(
        &'b self,
        exclude: impl Fn(&str) -> bool + 'b,
    ) -> impl Iterator<Item = u64> + 'b {
        self.fixed.iter().copied().chain(
            self.edges
                .iter()
                .filter_map(move |(id, frame)| (!exclude(id)).then_some(*frame)),
        )
    }
}
