use eframe::egui::Rect;
use venom::{
    model::{MediaCue, Project},
    producer::{CueAction, CueDraft, CueDragBounds, CueEdit},
};

use super::{timeline_snap::TimelineSnap, timeline_window::TimelineWindow};

pub struct CueDrag {
    pub cue_id: String,
    pub window: TimelineWindow,
    original: MediaCue,
    track: String,
    limits: CueDragBounds,
    press_x: f32,
    frames_per_point: f64,
    start_edge: bool,
    end_edge: bool,
    slip: bool,
    pub proposal: Option<Result<MediaCue, String>>,
    pub edit: Option<CueEdit>,
    pub snap_guide: Option<u64>,
}

const HANDLE_WIDTH: f32 = 7.0;

impl CueDrag {
    pub fn new(
        cue: &MediaCue,
        bounds: Rect,
        press_x: f32,
        track_width: f32,
        window: TimelineWindow,
        limits: CueDragBounds,
        track: &str,
    ) -> Self {
        let edges = bounds.width() >= HANDLE_WIDTH * 2.0 + 8.0;
        Self {
            cue_id: cue.id.clone(),
            window,
            original: cue.clone(),
            track: track.to_owned(),
            limits,
            press_x,
            frames_per_point: window.span as f64 / f64::from(track_width),
            start_edge: edges && press_x < bounds.left() + HANDLE_WIDTH,
            end_edge: edges && press_x >= bounds.right() - HANDLE_WIDTH,
            slip: false,
            proposal: None,
            edit: None,
            snap_guide: None,
        }
    }

    pub fn slipping(mut self) -> Option<Self> {
        self.limits.source_in.as_ref()?;
        self.slip = true;
        self.start_edge = false;
        self.end_edge = false;
        Some(self)
    }

    pub fn has_edge(bounds: Rect, x: f32) -> bool {
        bounds.width() >= HANDLE_WIDTH * 2.0 + 8.0
            && (x < bounds.left() + HANDLE_WIDTH || x >= bounds.right() - HANDLE_WIDTH)
    }

    pub fn update(
        &mut self,
        project: &Project,
        pointer_x: f32,
        track: Option<&str>,
        snap: &TimelineSnap<'_>,
    ) {
        let delta = (f64::from(pointer_x - self.press_x) * self.frames_per_point).round() as i128;
        let start = self.original.start_frame;
        let end = self.original.end_frame();
        let duration = self.original.duration_frames.get();
        if self.slip {
            let limit = self.limits.source_in.as_ref().unwrap();
            let source_in = (i128::from(self.original.source_in_frame) - delta)
                .clamp(i128::from(*limit.start()), i128::from(*limit.end()))
                as u64;
            self.edit = None;
            self.proposal = None;
            if source_in != self.original.source_in_frame {
                let edit = CueEdit {
                    cue_id: self.cue_id.clone(),
                    action: CueAction::SetRange {
                        start,
                        duration,
                        source_in,
                    },
                };
                self.proposal = Some(edit.propose(project).map_err(|error| error.to_string()));
                self.edit = Some(edit);
            }
            return;
        }
        let target = track.filter(|track| *track != self.track);
        let elsewhere = 0..=u64::MAX - duration;
        let (base, allowed) = if self.start_edge {
            (start, &self.limits.start)
        } else if self.end_edge {
            (end, &self.limits.end)
        } else {
            (
                start,
                if target.is_some() {
                    &elsewhere
                } else {
                    &self.limits.position
                },
            )
        };
        let raw = i128::from(base)
            .saturating_add(delta)
            .clamp(i128::from(*allowed.start()), i128::from(*allowed.end()))
            as u64;
        let (position, guide) = if self.start_edge || self.end_edge {
            snap.point(raw, allowed, Some(&self.cue_id))
        } else {
            snap.span(raw, duration, allowed, &self.cue_id)
        };
        let edit_at = |frame| CueEdit {
            cue_id: self.cue_id.clone(),
            action: if self.start_edge {
                CueAction::TrimStart(frame)
            } else if self.end_edge {
                CueAction::TrimEnd(frame)
            } else if let Some(track_id) = target {
                CueAction::MoveToTrack {
                    track_id: track_id.to_owned(),
                    start: frame,
                }
            } else {
                CueAction::Move(frame)
            },
        };
        let mut edit = edit_at(position);
        let mut proposed = edit.propose(project);
        self.snap_guide = guide;
        if proposed.is_err() && raw != position {
            edit = edit_at(raw);
            proposed = edit.propose(project);
            self.snap_guide = None;
        }
        if proposed.as_ref().is_ok_and(|cue| cue == &self.original)
            && !matches!(edit.action, CueAction::MoveToTrack { .. })
        {
            self.edit = None;
            self.proposal = None;
            return;
        }
        self.proposal = Some(proposed.map_err(|error| error.to_string()));
        self.edit = Some(edit);
    }

    pub fn preview(&self) -> Option<(CueDraft<'_>, u64)> {
        let cue = self.proposal.as_ref()?.as_ref().ok()?;
        let frame = if self.end_edge {
            cue.end_frame() - 1
        } else {
            cue.start_frame
        };
        let track_id = match &self.edit.as_ref()?.action {
            CueAction::MoveToTrack { track_id, .. } => track_id,
            _ => &self.track,
        };
        Some((CueDraft { cue, track_id }, frame))
    }
}
