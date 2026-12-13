use std::{
    io,
    time::{Duration, Instant},
};

use crate::{
    model::{AssetRef, scene_cues},
    playback::PlaybackSnapshot,
    protocol::{ClusterSnapshot, NodeAssetState, NodeReport},
};

use super::{
    ClusterView, audio_plan::AudioPlan, audio_source::AudioSource, clock_sample::ClockSample,
    cluster_content::ClusterContent, cluster_layer::ClusterLayer, cluster_scene::ClusterScene,
    media_catalog::MediaCatalog, media_key::MediaKey, prepared_media::PreparedMedia,
};

#[derive(Default)]
pub(super) struct ClusterState {
    staged: Option<Box<ClusterState>>,
    pub(super) peaks: Option<[u8; 2]>,
    pub(super) preparing_projection: bool,
    snapshot: Option<ClusterSnapshot>,
    clock: Option<ClockSample>,
    last_time: Duration,
    pub(super) connected: bool,
    media: MediaCatalog,
    rejection: Option<String>,
    pub(super) outputs: Vec<String>,
    pub(super) program_outputs: Vec<String>,
    pub(super) output_error: Option<String>,
}

impl ClusterState {
    pub(super) fn session(&self) -> Option<u64> {
        self.snapshot.as_ref().map(|s| s.session)
    }
    pub(super) fn incoming(&mut self) -> &mut Self {
        match self.staged {
            Some(ref mut next) => next,
            None => self,
        }
    }
    pub(super) fn staging(&mut self) -> Option<&mut Self> {
        self.staged.as_deref_mut()
    }
    pub(super) fn route(
        &mut self,
        snapshot: ClusterSnapshot,
        sample: ClockSample,
        switching: bool,
        outputs: Vec<String>,
    ) {
        if switching && self.session().is_some_and(|s| s != snapshot.session) {
            if self
                .staged
                .as_ref()
                .is_none_or(|s| s.session() != Some(snapshot.session))
            {
                self.staged = Some(Box::default());
            }
            let next = self.incoming();
            next.program_outputs = outputs;
            next.receive(snapshot, sample);
        } else {
            if let Some(next) = self.staged.take()
                && next.session() == Some(snapshot.session)
            {
                *self = *next;
            }
            self.program_outputs = outputs;
            self.receive(snapshot, sample);
        }
    }
    // Keep the previous scene and audio alive until the Director's scheduled cut.
    pub(super) fn activate_due(&mut self, now: Instant) {
        if let Some(next) = self.staged.as_mut() {
            next.update_time(now);
            if next.playback().is_some_and(|(sequence, _)| sequence > 0) {
                *self = *self.staged.take().unwrap();
            }
        }
    }
    pub(super) fn receive(&mut self, mut snapshot: ClusterSnapshot, sample: ClockSample) {
        let new_session = self
            .snapshot
            .as_ref()
            .is_none_or(|old| old.session != snapshot.session);
        let same_revision = !new_session
            && self
                .snapshot
                .as_ref()
                .is_some_and(|old| old.show.revision == snapshot.show.revision);
        if same_revision && snapshot.show.timeline.program.is_none() {
            snapshot.show.timeline.program = self
                .snapshot
                .as_ref()
                .and_then(|old| old.show.timeline.program.clone());
        }
        if same_revision && snapshot.show.asset_manifest.is_none() {
            snapshot.show.asset_manifest = self
                .snapshot
                .as_ref()
                .and_then(|old| old.show.asset_manifest.clone());
        }
        if new_session {
            self.last_time = Duration::ZERO;
        }
        if new_session || self.clock.is_none_or(|old| sample.prefer_over(old)) {
            self.clock = Some(sample);
        }
        if self
            .snapshot
            .as_ref()
            .is_none_or(|old| old.show.timeline != snapshot.show.timeline)
        {
            self.preparing_projection =
                snapshot
                    .show
                    .timeline
                    .program
                    .as_ref()
                    .is_some_and(|program| {
                        program
                            .stage
                            .outputs
                            .iter()
                            .any(|o| o.projector.as_ref().is_some_and(|p| p.enabled))
                    });
            self.media.refresh(&snapshot.show.timeline);
        }
        self.snapshot = Some(snapshot);
        self.connected = true;
        self.rejection = None;
    }

    pub(super) fn reject(&mut self, message: String) {
        self.connected = false;
        self.rejection = Some(message);
    }

    pub(super) fn report(&mut self, id: &str, now: Instant) -> NodeReport {
        self.update_time(now);
        let snapshot = self.snapshot.as_ref();
        let playback = self.playback();
        let asset_error = self.media.error();
        let manifest = snapshot.and_then(|snapshot| snapshot.show.asset_manifest.as_ref());
        let assets = manifest
            .map(|manifest| self.media.statuses(manifest))
            .unwrap_or_default();
        let manifest_ready = assets
            .iter()
            .all(|status| status.state == NodeAssetState::Ready);
        NodeReport {
            id: id.into(),
            session: snapshot.map(|snapshot| snapshot.session),
            prepared_revision: snapshot
                .filter(|_| {
                    !self.preparing_projection
                        && self.media.ready()
                        && asset_error.is_none()
                        && manifest_ready
                })
                .map(|snapshot| snapshot.show.revision),
            applied_sequence: playback.map(|(sequence, _)| sequence),
            sampled_at: playback.map(|_| self.last_time),
            playback: playback.map(|(_, playback)| playback),
            asset_error,
            manifest_digest: manifest.map(|manifest| manifest.digest.clone()),
            assets,
            outputs: self.outputs.clone().into_boxed_slice(),
            peaks: self.peaks.take(),
            output_error: self.output_error.clone(),
            supports_program: true,
            program_revision: snapshot
                .filter(|snapshot| snapshot.show.timeline.program.is_some())
                .map(|snapshot| snapshot.show.revision),
        }
    }

    pub(super) fn view(&mut self, now: Instant) -> ClusterView {
        self.update_time(now);
        let playback = self.playback().map(|(_, playback)| playback);
        let timeline = self
            .snapshot
            .as_ref()
            .map(|snapshot| &snapshot.show.timeline);
        let legacy_key = timeline
            .filter(|timeline| timeline.program.is_none() && !timeline.hidden)
            .and_then(|timeline| MediaKey::new(&timeline.cue.asset, None));
        let video_frame = legacy_key
            .as_ref()
            .and_then(|key| self.media.loaded.get(key))
            .zip(timeline)
            .zip(playback)
            .and_then(|((media, timeline), playback)| {
                media.frame_at(timeline.frame_rate.frame_time(playback.frame))
            });
        let scene = timeline.zip(playback).and_then(|(timeline, playback)| {
            let program = timeline.program.as_ref()?;
            let layers = scene_cues(
                &program.layers,
                &program.stage,
                playback.frame,
                &[],
                (timeline.frame_rate, |cue: &crate::model::MediaCue| {
                    program.video_duration(cue)
                }),
            )
            .map(|sample| {
                let content = match (sample.video_time, sample.cue.asset_id.as_ref()) {
                    (None, _) => ClusterContent::Transparent,
                    (Some(_), None) => ClusterContent::TestPattern,
                    (Some(video_time), Some(id)) => program
                        .assets
                        .get(id)
                        .and_then(|asset| {
                            MediaKey::new(asset, Some((sample.track_index, sample.cue_index)))
                        })
                        .and_then(|key| self.media.loaded.get(&key))
                        .and_then(|media| media.frame_at(video_time))
                        .map_or(ClusterContent::Unavailable, ClusterContent::Frame),
                };
                ClusterLayer {
                    output: sample.output.cloned(),
                    surface: sample.surface.cloned(),
                    placement: sample.placement,
                    gain: sample.gain,
                    blend_outgoing: sample.blend_outgoing,
                    content,
                }
            })
            .collect();
            Some(ClusterScene {
                models: program
                    .assets
                    .iter()
                    .filter_map(|(id, asset)| {
                        let key = MediaKey::new(asset, None)?;
                        let PreparedMedia::Model(model) = self.media.loaded.get(&key)? else {
                            return None;
                        };
                        Some((id.clone(), model.clone()))
                    })
                    .collect(),
                program: program.clone(),
                layers,
            })
        });
        ClusterView {
            session: self.session(),
            connected: self.connected,
            playback,
            expects_media: legacy_key.is_some(),
            hidden: timeline.is_some_and(|timeline| timeline.hidden),
            video_frame,
            scene,
            asset_error: self.rejection.clone().or_else(|| self.media.error()),
        }
    }

    pub(super) fn missing_media(&mut self) -> Option<(MediaKey, bool)> {
        self.update_time(Instant::now());
        if let Some(s) = &self.snapshot {
            let frame = s.playback_at(self.last_time).1.frame;
            let pending = s
                .pending
                .filter(|p| p.effective_at > self.last_time)
                .map(|p| s.playback_at(p.effective_at).1.frame);
            self.media.seek(&s.show.timeline, frame, pending);
        }
        self.media.missing()
    }

    pub(super) fn complete_media(&mut self, key: MediaKey, result: io::Result<PreparedMedia>) {
        self.media.complete(key, result);
    }

    pub(super) fn audio_plan(&self) -> Option<AudioPlan> {
        let snapshot = self.snapshot.as_ref()?;
        let timeline = &snapshot.show.timeline;
        let source = if let Some(program) = &timeline.program {
            AudioSource::Program {
                program: program.clone(),
                tracks: self.media.audio_tracks.clone(),
            }
        } else {
            if timeline.hidden || matches!(timeline.cue.asset, AssetRef::TestPattern) {
                return None;
            }
            let key = MediaKey::new(&timeline.cue.asset, None)?;
            AudioSource::Single(self.media.loaded.get(&key)?.audio()?)
        };
        Some(AudioPlan {
            clock: self.clock?,
            source,
            timeline: timeline.clone(),
            current: snapshot.current,
            pending: snapshot.pending,
        })
    }

    fn update_time(&mut self, now: Instant) {
        if let Some(clock) = self.clock {
            self.last_time = self.last_time.max(clock.at(now));
        }
    }

    fn playback(&self) -> Option<(u64, PlaybackSnapshot)> {
        self.snapshot
            .as_ref()
            .map(|snapshot| snapshot.playback_at(self.last_time))
    }
}

#[cfg(test)]
mod switch_tests {
    use super::*;
    use crate::{model::Show, protocol::ScheduledTransport};

    fn snapshot(session: u64) -> ClusterSnapshot {
        ClusterSnapshot {
            session,
            show: Show::test_pattern(),
            current: Default::default(),
            pending: None,
            server_time: Duration::ZERO,
        }
    }
    #[test]
    fn staged_scene_survives_until_the_scheduled_cut_and_cancel_keeps_old_session() {
        let mut state = ClusterState::default();
        let now = Instant::now();
        let sample = ClockSample::new(now, now, Duration::ZERO);
        state.route(snapshot(1), sample, false, vec!["old".into()]);
        state.route(snapshot(2), sample, true, vec!["candidate".into()]);
        assert_eq!(state.incoming().session(), Some(2));
        assert_eq!(state.session(), Some(1));
        state.route(snapshot(1), sample, false, vec![]);
        assert!(state.staging().is_none());
        assert_eq!(state.session(), Some(1));
        let mut next = snapshot(3);
        next.pending = Some(ScheduledTransport {
            sequence: 1,
            effective_at: Duration::from_millis(300),
            ..Default::default()
        });
        state.route(next, sample, true, vec!["new".into()]);
        state.activate_due(now + Duration::from_millis(299));
        assert_eq!(state.session(), Some(1));
        state.activate_due(now + Duration::from_millis(300));
        assert_eq!(state.session(), Some(3));
        assert_eq!(state.program_outputs, ["new"]);
    }
}
