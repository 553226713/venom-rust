use std::time::Duration;

use super::{
    CueDraft, FrameRate, MediaCue, MediaEnd, ProjectLayer, Stage, StageOutput, VisualPlacement,
};

pub struct SceneCue<'a> {
    pub track_index: usize,
    pub cue_index: usize,
    pub cue: &'a MediaCue,
    pub source_frame: Option<u64>,
    pub audio_frame: Option<u64>,
    pub video_time: Option<Duration>,
    pub output: Option<&'a StageOutput>,
    pub surface: Option<&'a super::ProjectionShape>,
    pub placement: Option<VisualPlacement>,
    pub gain: f32,
    pub blend_outgoing: bool,
}

pub fn scene_cues<'a, 'd, I, F>(
    layers: I,
    stage: &'a Stage,
    frame: u64,
    drafts: &'d [CueDraft<'a>],
    media_timing: (FrameRate, F),
) -> impl Iterator<Item = SceneCue<'a>> + use<'a, 'd, I, F>
where
    I: IntoIterator<Item = &'a ProjectLayer>,
    F: Fn(&MediaCue) -> Option<Duration>,
{
    layers
        .into_iter()
        .enumerate()
        .flat_map(move |(track_index, layer)| {
            let next = layer.cues.partition_point(|cue| cue.start_frame <= frame);
            let current = next.checked_sub(1).and_then(|index| layer.cues.get(index));
            let previous = next.checked_sub(2).and_then(|index| layer.cues.get(index));
            let active = current.filter(|cue| frame < cue.end_frame());
            let affected = drafts.iter().any(|draft| {
                draft.track_id == layer.id || layer.cues.iter().any(|cue| cue.id == draft.cue.id)
            });
            let (rate, ref video_duration) = media_timing;
            let sample = |index: usize, cue, weight, blend_outgoing| {
                let adjacent = |left, right| !affected && transition_length(left, right).is_some();
                let incoming = adjacent(
                    index.checked_sub(1).and_then(|index| layer.cues.get(index)),
                    Some(cue),
                );
                let outgoing = adjacent(Some(cue), layer.cues.get(index.saturating_add(1)));
                let mut value = evaluate(
                    cue,
                    stage,
                    frame,
                    (rate, video_duration(cue)),
                    incoming,
                    outgoing,
                );
                value.track_index = track_index;
                value.cue_index = index;
                value.placement = cue.placement.or(layer.settings.placement);
                value.gain *= weight;
                value.blend_outgoing = blend_outgoing;
                value
            };

            if !affected
                && let Some((index, left, right, mix)) = transition(previous, current, frame)
                    .map(|(left, right, mix)| (next - 2, left, right, mix))
                    .or_else(|| {
                        transition(current, layer.cues.get(next), frame)
                            .map(|(left, right, mix)| (next - 1, left, right, mix))
                    })
            {
                return [
                    Some(sample(index, left, 1.0 - mix, true)),
                    Some(sample(index + 1, right, mix, false)),
                ]
                .into_iter()
                .flatten();
            }

            let cue = drafts
                .iter()
                .find(|draft| {
                    draft.track_id == layer.id && draft.cue.source_frame_at(frame).is_some()
                })
                .map(|draft| (0, draft.cue))
                .or_else(|| {
                    active
                        .filter(|cue| !drafts.iter().any(|draft| draft.cue.id == cue.id))
                        .map(|cue| (next - 1, cue))
                });
            [cue.map(|(index, cue)| sample(index, cue, 1.0, false)), None]
                .into_iter()
                .flatten()
        })
}

fn transition<'a>(
    left: Option<&'a MediaCue>,
    right: Option<&'a MediaCue>,
    frame: u64,
) -> Option<(&'a MediaCue, &'a MediaCue, f32)> {
    let length = transition_length(left, right)?;
    let (left, right) = left.zip(right)?;
    let cut = right.start_frame;
    let start = cut - length / 2;
    let offset = frame.checked_sub(start)?;
    (offset < length).then_some((left, right, (offset as f64 / length as f64) as f32))
}

fn transition_length(left: Option<&MediaCue>, right: Option<&MediaCue>) -> Option<u64> {
    let (left, right) = left.zip(right)?;
    right.crossfade_from(left)
}

fn evaluate<'a>(
    cue: &'a MediaCue,
    stage: &'a Stage,
    frame: u64,
    media_timing: (FrameRate, Option<Duration>),
    incoming: bool,
    outgoing: bool,
) -> SceneCue<'a> {
    let raw = i128::from(cue.source_in_frame) + i128::from(frame) - i128::from(cue.start_frame);
    let source = u64::try_from(raw.max(0)).unwrap_or(u64::MAX);
    let audio = (raw >= 0).then_some(source);
    let (rate, duration) = media_timing;
    let length = duration.and_then(|duration| u64::try_from(rate.covering_frames(duration)).ok());
    let (source_frame, audio_frame) = match length {
        Some(0) => (None, None),
        Some(end) if source >= end => match cue.effects.media_end {
            MediaEnd::Stop => (None, None),
            MediaEnd::Fit | MediaEnd::Hold => (Some(end - 1), None),
            MediaEnd::Loop => {
                let start = cue
                    .effects
                    .loop_in_frame
                    .unwrap_or(cue.source_in_frame)
                    .min(end - 1);
                let frame = start + (source - start) % (end - start);
                (Some(frame), Some(frame))
            }
        },
        _ => (Some(source), audio),
    };
    SceneCue {
        track_index: 0,
        cue_index: 0,
        cue,
        source_frame,
        audio_frame,
        video_time: source_frame.map(|frame| {
            if audio_frame.is_none()
                && let Some(duration) = duration
                && length.is_some_and(|length| source >= length)
            {
                duration.saturating_sub(Duration::from_nanos(1))
            } else {
                rate.frame_time(frame)
            }
        }),
        output: cue
            .output_id
            .as_deref()
            .and_then(|id| stage.outputs.iter().find(|output| output.id == id)),
        surface: cue
            .surface_id
            .as_deref()
            .and_then(|id| stage.surfaces.iter().find(|surface| surface.id == id)),
        placement: None,
        gain: cue.effects.gain(
            frame.saturating_sub(cue.start_frame),
            cue.duration_frames.get(),
            incoming,
            outgoing,
        ),
        blend_outgoing: false,
    }
}
