use super::media_key::MediaKey;
use crate::model::{Timeline, scene_cues};
use std::{collections::HashSet, time::Duration};

/// Decoder residency follows the playhead. Disk verification has a separate lifetime.
#[derive(Default)]
pub(super) struct MediaWindow {
    pub entries: Vec<(MediaKey, Duration)>,
    pub pinned: usize,
}
impl MediaWindow {
    pub fn at(t: &Timeline, frame: u64, pending: Option<u64>) -> Self {
        let mut entries = Vec::new();
        let mut seen = HashSet::new();
        let mut add = |key: MediaKey, time| {
            if seen.insert(key.clone()) {
                entries.push((key, time));
            }
        };
        let Some(p) = &t.program else {
            if !t.hidden
                && let Some(key) = MediaKey::new(&t.cue.asset, None)
            {
                add(key, t.frame_rate.frame_time(frame));
            }
            return Self {
                pinned: entries.len(),
                entries,
            };
        };
        for o in p.scene_objects.iter().filter(|o| o.visible) {
            if let Some(key) = o
                .shape
                .asset_id()
                .and_then(|id| p.assets.get(id))
                .and_then(|a| MediaKey::new(a, None))
            {
                add(key, Duration::ZERO);
            }
        }
        for at in std::iter::once(frame).chain(pending) {
            for sample in scene_cues(
                &p.layers,
                &p.stage,
                at,
                &[],
                (t.frame_rate, |cue: &crate::model::MediaCue| {
                    p.video_duration(cue)
                }),
            ) {
                if let Some(key) = sample
                    .cue
                    .asset_id
                    .as_ref()
                    .and_then(|id| p.assets.get(id))
                    .and_then(|a| MediaKey::new(a, Some((sample.track_index, sample.cue_index))))
                {
                    add(key, sample.video_time.unwrap_or_default());
                }
            }
        }
        let pinned = entries.len();
        let horizon = t
            .frame_rate
            .covering_frames(Duration::from_secs(5))
            .min(u64::MAX as u128) as u64;
        let mut upcoming = Vec::new();
        let mut scan = |start: u64, end: u64, delay: u64| {
            for (track, layer) in p.layers.iter().enumerate() {
                let first = layer
                    .cues
                    .partition_point(|c| c.start_frame <= start)
                    .saturating_sub(1);
                for (index, cue) in layer.cues.iter().enumerate().skip(first) {
                    let lead = index
                        .checked_sub(1)
                        .and_then(|i| cue.crossfade_from(&layer.cues[i]))
                        .unwrap_or(0)
                        / 2;
                    let begin = cue.start_frame.saturating_sub(lead);
                    if begin >= end {
                        break;
                    }
                    if cue.end_frame() <= start {
                        continue;
                    }
                    if let Some(key) = cue
                        .asset_id
                        .as_ref()
                        .and_then(|id| p.assets.get(id))
                        .and_then(|a| MediaKey::new(a, Some((track, index))))
                    {
                        let time = t
                            .frame_rate
                            .frame_time(cue.source_frame_at(start).unwrap_or(cue.source_in_frame));
                        upcoming.push((
                            delay.saturating_add(begin.saturating_sub(start)),
                            key,
                            time,
                        ));
                    }
                }
            }
        };
        let end = frame.saturating_add(horizon);
        if let Some(range) = p
            .timeline_settings
            .loop_range(t.cue.duration_frames.get())
            .filter(|r| r.contains(frame) && r.end <= end)
        {
            scan(frame, range.end, 0);
            scan(
                range.start,
                range.start.saturating_add(end - range.end).min(range.end),
                range.end - frame,
            );
        } else {
            scan(frame, end, 0);
        }
        upcoming.sort_by_key(|item| item.0);
        // Upper bounds for 4K RGBA stills, video frame ring plus PCM track, in MiB.
        let mut remaining = 512u32;
        for (_, key, time) in upcoming {
            if !seen.insert(key.clone()) {
                continue;
            }
            let cost = if key.asset.is_video() { 160 } else { 32 };
            if cost > remaining {
                break;
            }
            remaining -= cost;
            entries.push((key, time));
        }
        Self { entries, pinned }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AssetRef, MediaCue, Program, ProjectLayer, Show};
    use std::sync::Arc;

    fn timeline() -> Timeline {
        let mut t = Show::test_pattern().timeline;
        let mut program = Program {
            scene_objects: vec![],
            project_id: String::new(),
            stage: Default::default(),
            layers: vec![],
            assets: Default::default(),
            video_durations: Default::default(),
            timeline_settings: Default::default(),
        };
        let mut layer = ProjectLayer {
            id: "layer".into(),
            name: "layer".into(),
            settings: Default::default(),
            cues: vec![],
        };
        for n in 0..1000u64 {
            let id = n.to_string();
            program.assets.insert(
                id.clone(),
                AssetRef::Image {
                    id: id.clone(),
                    format: crate::model::ImageFormat::Png,
                },
            );
            layer.cues.push(MediaCue {
                id: id.clone(),
                start_frame: n * 5,
                duration_frames: 5.try_into().unwrap(),
                source_in_frame: 0,
                asset_id: Some(id),
                surface_id: None,
                output_id: None,
                placement: None,
                group_id: None,
                effects: Default::default(),
            });
        }
        layer.cues[1].effects.crossfade_frames = 4;
        program.layers.push(layer);
        program.timeline_settings.looping = true;
        t.cue.duration_frames = 5000.try_into().unwrap();
        t.program = Some(Arc::new(program));
        t
    }
    #[test]
    fn preload_is_bounded_and_keeps_both_sides_of_a_transition() {
        let t = timeline();
        let w = MediaWindow::at(&t, 4, Some(3000));
        assert_eq!(w.pinned, 3);
        let ids: Vec<_> = w
            .entries
            .iter()
            .take(3)
            .filter_map(|(k, _)| k.asset.content_id())
            .collect();
        assert_eq!(ids, ["0", "1", "600"]);
        assert_eq!(w.entries.len(), w.pinned + 16);
        let w = MediaWindow::at(&t, 4999, None);
        assert_eq!(w.entries[0].0.asset.content_id(), Some("999"));
        assert_eq!(w.entries[1].0.asset.content_id(), Some("0"));
    }
    #[test]
    fn disk_verification_does_not_pin_media_after_a_seek() {
        use crate::runner::{media_catalog::MediaCatalog, prepared_media::PreparedMedia};
        let t = timeline();
        let mut c = MediaCatalog::default();
        c.refresh(&t);
        let (key, hot) = c.missing().unwrap();
        assert!(hot);
        c.complete(key.clone(), Ok(PreparedMedia::Verified));
        assert!(!c.ready());
        assert!(c.loaded.is_empty());
        c.seek(&t, 3000, None);
        assert_eq!(c.missing().unwrap().0.asset.content_id(), Some("600"));
        assert!(c.loaded.is_empty());
    }
}
