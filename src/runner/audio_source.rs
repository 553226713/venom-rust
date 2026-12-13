use std::{collections::HashMap, sync::Arc, time::Duration};

use crate::{
    media::{PcmTrack, mix_audio, sample_at},
    model::{AssetRef, FrameRate, Program, scene_cues},
};

pub(super) enum AudioSource {
    Single(Arc<PcmTrack>),
    Program {
        program: Arc<Program>,
        tracks: Arc<HashMap<AssetRef, Arc<PcmTrack>>>,
    },
}

impl AudioSource {
    pub(super) fn sample(
        &self,
        position: Duration,
        frame_rate: FrameRate,
        rate: u32,
    ) -> (f32, f32) {
        match self {
            Self::Single(track) => track.sample(sample_at(position, rate)),
            Self::Program { program, tracks } => {
                let frame = u64::try_from(frame_rate.elapsed_frames(position)).unwrap_or(u64::MAX);
                let fractional = position.saturating_sub(frame_rate.frame_time(frame));
                let cues = scene_cues(
                    &program.layers,
                    &program.stage,
                    frame,
                    &[],
                    (frame_rate, |cue: &crate::model::MediaCue| {
                        program.video_duration(cue)
                    }),
                );
                mix_audio(
                    cues,
                    |sample| {
                        let asset = program.assets.get(sample.cue.asset_id.as_deref()?)?;
                        let track = tracks.get(asset)?;
                        Some((sample, track.as_ref()))
                    },
                    fractional,
                    frame_rate,
                    rate,
                )
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{
        collections::BTreeMap,
        num::{NonZeroU32, NonZeroU64},
    };

    use crate::model::{MediaCue, ProjectLayer, Stage};

    use super::*;

    #[test]
    fn programme_mixes_source_offsets_and_leaves_gaps_silent() {
        let asset = AssetRef::Media {
            id: "a".repeat(64),
            format: Default::default(),
        };
        let clip = |id: &str, source_in_frame| MediaCue {
            id: id.into(),
            start_frame: 1,
            duration_frames: NonZeroU64::new(1).unwrap(),
            source_in_frame,
            asset_id: Some("sound".into()),
            surface_id: None,
            output_id: None,
            placement: None,
            group_id: None,
            effects: Default::default(),
        };
        let program = Arc::new(Program {
            scene_objects: vec![],
            project_id: String::new(),
            stage: Stage::default(),
            timeline_settings: Default::default(),
            video_durations: Default::default(),
            layers: vec![
                ProjectLayer {
                    id: "a".into(),
                    name: "A".into(),
                    cues: vec![clip("one", 0)],
                    settings: Default::default(),
                },
                ProjectLayer {
                    id: "b".into(),
                    name: "B".into(),
                    cues: vec![clip("two", 1)],
                    settings: Default::default(),
                },
            ],
            assets: BTreeMap::from([("sound".into(), asset.clone())]),
        });
        let mut pcm = PcmTrack::default();
        pcm.insert(0, &[(0.25, 0.125), (0.5, 0.25)]).unwrap();
        let source = AudioSource::Program {
            program,
            tracks: Arc::new(HashMap::from([(asset, Arc::new(pcm))])),
        };
        let fps = FrameRate::new(NonZeroU32::new(30).unwrap(), NonZeroU32::MIN);
        assert_eq!(source.sample(Duration::ZERO, fps, 30), (0.0, 0.0));
        assert_eq!(source.sample(fps.frame_time(1), fps, 30), (0.75, 0.375));
        assert_eq!(source.sample(fps.frame_time(2), fps, 30), (0.0, 0.0));
    }

    #[test]
    fn fades_crossfades_and_source_end_have_the_same_audio_positions_as_the_scene() {
        use crate::model::{CueEffects, MediaEnd};

        let asset = AssetRef::Media {
            id: "b".repeat(64),
            format: Default::default(),
        };
        let clip = |id: &str, start_frame, source_in_frame, effects| MediaCue {
            id: id.into(),
            start_frame,
            source_in_frame,
            effects,
            duration_frames: NonZeroU64::new(10).unwrap(),
            asset_id: Some("sound".into()),
            surface_id: None,
            output_id: None,
            placement: None,
            group_id: None,
        };
        let program = Arc::new(Program {
            scene_objects: vec![],
            project_id: String::new(),
            stage: Stage::default(),
            timeline_settings: Default::default(),
            layers: vec![ProjectLayer {
                id: "picture".into(),
                name: "Picture".into(),
                settings: Default::default(),
                cues: vec![
                    clip(
                        "fade",
                        0,
                        0,
                        CueEffects {
                            fade_in_frames: 4,
                            ..Default::default()
                        },
                    ),
                    clip(
                        "cross",
                        10,
                        12,
                        CueEffects {
                            crossfade_frames: 4,
                            media_end: MediaEnd::Hold,
                            ..Default::default()
                        },
                    ),
                    clip(
                        "loop",
                        20,
                        13,
                        CueEffects {
                            media_end: MediaEnd::Loop,
                            ..Default::default()
                        },
                    ),
                    clip(
                        "stop",
                        30,
                        13,
                        CueEffects {
                            media_end: MediaEnd::Stop,
                            ..Default::default()
                        },
                    ),
                ],
            }],
            assets: BTreeMap::from([("sound".into(), asset.clone())]),
            video_durations: BTreeMap::from([("sound".into(), Duration::from_secs(2))]),
        });
        let mut pcm = PcmTrack::default();
        let samples: Vec<_> = (0..16).map(|sample| (sample as f32 / 16.0, 0.0)).collect();
        pcm.insert(0, &samples).unwrap();
        let source = AudioSource::Program {
            program,
            tracks: Arc::new(HashMap::from([(asset, Arc::new(pcm))])),
        };
        let fps = FrameRate::new(NonZeroU32::new(8).unwrap(), NonZeroU32::MIN);
        for (frame, amplitude) in [
            (2, 1.0),
            (10, 11.0),
            (13, 15.0),
            (14, 0.0),
            (23, 13.0),
            (33, 0.0),
        ] {
            assert_eq!(
                source.sample(fps.frame_time(frame), fps, 8),
                (amplitude / 16.0, 0.0)
            );
        }
    }
}
