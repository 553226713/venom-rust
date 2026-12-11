use eframe::egui::Pos2;
use venom::localization::tr;
use venom::{
    model::Project,
    producer::{BatchCueMove, CueDraft, CuePlacement},
};

use super::{timeline_snap::TimelineSnap, timeline_window::TimelineWindow};

pub struct BatchDrag {
    pub movement: BatchCueMove,
    pub anchor: String,
    pub window: TimelineWindow,
    pub proposal: Option<Result<Vec<CuePlacement>, String>>,
    pub snap_guide: Option<u64>,
    origin: Pos2,
    lane: usize,
    frames_per_point: f64,
    preview_frame: u64,
}

impl BatchDrag {
    pub fn new(
        ids: Vec<String>,
        anchor: String,
        origin: Pos2,
        lane: usize,
        window: TimelineWindow,
        width: f32,
    ) -> Self {
        Self {
            movement: BatchCueMove {
                ids,
                frame_delta: 0,
                track_delta: 0,
            },
            anchor,
            window,
            proposal: None,
            snap_guide: None,
            origin,
            lane,
            frames_per_point: window.span as f64 / f64::from(width),
            preview_frame: 0,
        }
    }

    pub fn update(
        &mut self,
        project: &Project,
        pointer: Pos2,
        target: Option<usize>,
        snap: &TimelineSnap<'_>,
    ) {
        self.snap_guide = None;
        let Some(target) = target else {
            self.proposal = Some(Err(tr("Drop the selection onto a track").into()));
            return;
        };
        let Some(anchor) = project.cue(&self.anchor) else {
            return;
        };
        let raw = (f64::from(pointer.x - self.origin.x) * self.frames_per_point).round() as i128;
        let width = anchor.duration_frames.get();
        let base = i128::from(anchor.start_frame);
        let allowed = 0..=u64::MAX - width;
        let requested = base
            .saturating_add(raw)
            .clamp(0, i128::from(*allowed.end())) as u64;
        let (snapped, guide) = snap.span_excluding(requested, width, &allowed, |id| {
            self.movement.ids.iter().any(|selected| selected == id)
        });
        self.movement.track_delta = target as i64 - self.lane as i64;
        self.movement.frame_delta = if guide.is_some() {
            i128::from(snapped) - base
        } else {
            raw
        };
        if self.movement.track_delta == 0 && self.movement.frame_delta == 0 {
            self.proposal = None;
            self.snap_guide = guide;
            return;
        }
        let mut proposed = self.movement.propose(project);
        self.snap_guide = guide;
        if proposed.is_err() && self.movement.frame_delta != raw {
            self.movement.frame_delta = raw;
            proposed = self.movement.propose(project);
            self.snap_guide = None;
        }
        self.preview_frame = proposed
            .as_ref()
            .ok()
            .and_then(|items| items.iter().find(|item| item.cue.id == self.anchor))
            .map_or(anchor.start_frame, |item| item.cue.start_frame);
        self.proposal = Some(proposed.map_err(|error| error.to_string()));
    }

    pub fn preview<'a>(&'a self, project: &'a Project) -> Option<(Vec<CueDraft<'a>>, u64)> {
        let items = self.proposal.as_ref()?.as_ref().ok()?;
        Some((
            items
                .iter()
                .map(|item| CueDraft {
                    cue: &item.cue,
                    track_id: &project.layers[item.lane].id,
                })
                .collect(),
            self.preview_frame,
        ))
    }
}
