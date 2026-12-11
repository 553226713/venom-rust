use std::{collections::HashSet, ops::RangeInclusive};

use eframe::egui::Rect;
use venom::{
    model::{MediaCue, Project, ProjectLayer},
    producer::{CueCut, CueDraft, CutAction},
};

use super::{
    timeline_snap::TimelineSnap, timeline_tool::TimelineTool, timeline_window::TimelineWindow,
};

pub struct CutDrag {
    pub window: TimelineWindow,
    edit: CueCut,
    bounds: RangeInclusive<i128>,
    track_id: String,
    first: usize,
    moving_ids: HashSet<String>,
    edge: u64,
    press: f32,
    scale: f64,
    proposals: Vec<MediaCue>,
    pub guide: Option<u64>,
}

impl CutDrag {
    pub fn target(
        tool: TimelineTool,
        layer: &ProjectLayer,
        index: usize,
        rect: Rect,
        x: f32,
    ) -> Option<(usize, CutAction)> {
        let threshold = (rect.width() / 2.0).min(8.0);
        let left = x - rect.left() <= threshold;
        let right = rect.right() - x <= threshold;
        match tool {
            TimelineTool::Ripple if left => Some((index, CutAction::RippleIn)),
            TimelineTool::Ripple if right => Some((index, CutAction::RippleOut)),
            TimelineTool::Roll
                if left
                    && index > 0
                    && layer.cues[index - 1].end_frame() == layer.cues[index].start_frame =>
            {
                Some((index - 1, CutAction::Roll))
            }
            TimelineTool::Roll
                if right
                    && layer
                        .cues
                        .get(index + 1)
                        .is_some_and(|next| next.start_frame == layer.cues[index].end_frame()) =>
            {
                Some((index, CutAction::Roll))
            }
            _ => None,
        }
    }

    pub fn new(
        project: &Project,
        layer: &ProjectLayer,
        target: (usize, CutAction),
        press: f32,
        window: TimelineWindow,
        width: f32,
    ) -> std::io::Result<Self> {
        let (first, action) = target;
        let cue = &layer.cues[first];
        let edit = CueCut {
            cue_id: cue.id.clone(),
            action,
            delta: 0,
        };
        let bounds = edit.bounds(project)?;
        let edge = if matches!(action, CutAction::RippleIn) {
            cue.start_frame
        } else {
            cue.end_frame()
        };
        let count = if matches!(action, CutAction::Roll) {
            2
        } else {
            layer.cues.len() - first
        };
        let moving_ids = layer.cues[first..first + count]
            .iter()
            .map(|cue| cue.id.clone())
            .collect();
        Ok(Self {
            window,
            edit,
            bounds,
            track_id: layer.id.clone(),
            first,
            moving_ids,
            edge,
            press,
            scale: window.span as f64 / f64::from(width),
            proposals: Vec::new(),
            guide: None,
        })
    }

    pub fn update(
        &mut self,
        project: &Project,
        x: f32,
        snap: &TimelineSnap<'_>,
    ) -> std::io::Result<()> {
        let raw_delta = (f64::from(x - self.press) * self.scale).round() as i128;
        let mut delta = raw_delta.clamp(*self.bounds.start(), *self.bounds.end());
        let origin = i128::from(self.edge);
        let to_frame =
            |delta: i128| u64::try_from((origin + delta).clamp(0, i128::from(u64::MAX))).unwrap();
        self.guide = None;
        if origin + delta >= 0 {
            let span = to_frame(*self.bounds.start())..=to_frame(*self.bounds.end());
            let (snapped, guide) =
                snap.point_excluding(to_frame(delta), &span, |id| self.moving_ids.contains(id));
            delta = i128::from(snapped) - origin;
            self.guide = guide;
        }
        if delta != self.edit.delta {
            self.proposals.clear();
            self.edit.delta = delta;
            if delta != 0 {
                self.proposals = match self.edit.propose(project) {
                    Ok(proposals) => proposals,
                    Err(error) => {
                        self.edit.delta = 0;
                        return Err(error);
                    }
                };
            }
        }
        Ok(())
    }

    pub fn affects(&self, track: &str, index: usize) -> bool {
        track == self.track_id && (self.first..self.first + self.proposals.len()).contains(&index)
    }

    pub fn preview(&self) -> Option<(Vec<CueDraft<'_>>, u64)> {
        let cue = self.proposals.first()?;
        let frame = match self.edit.action {
            CutAction::RippleIn => cue.start_frame,
            CutAction::RippleOut => cue.end_frame() - 1,
            CutAction::Roll => cue.end_frame(),
        };
        let drafts = self
            .proposals
            .iter()
            .map(|cue| CueDraft {
                cue,
                track_id: &self.track_id,
            })
            .collect();
        Some((drafts, frame))
    }

    pub fn commit(self) -> Option<(CueCut, u64)> {
        let frame = self.preview()?.1;
        Some((self.edit, frame))
    }

    pub fn anchor(&self) -> &str {
        &self.edit.cue_id
    }
}
