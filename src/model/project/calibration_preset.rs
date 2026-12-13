use super::{Stage, StageOutput};
use std::{collections::HashMap, io};

/// A complete named calibration. Playback state and stage surfaces are excluded.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CalibrationPreset {
    pub version: u32,
    pub name: String,
    pub stage: Stage,
}

impl CalibrationPreset {
    pub fn capture(name: &str, stage: &Stage) -> Self {
        let mut outputs = stage.outputs.clone();
        for o in &mut outputs {
            o.test_pattern = None;
        }
        Self {
            version: 1,
            name: name.trim().to_owned(),
            stage: Stage {
                width: stage.width,
                height: stage.height,
                outputs,
                surfaces: vec![],
                legacy_cameras: vec![],
            },
        }
    }

    pub fn matches(&self, stage: &Stage) -> bool {
        stage.width == self.stage.width
            && stage.height == self.stage.height
            && stage.outputs.len() == self.stage.outputs.len()
            && self.stage.outputs.iter().all(|saved| {
                stage.outputs.iter().any(|current| {
                    current.id == saved.id
                        && current.x == saved.x
                        && current.y == saved.y
                        && current.width == saved.width
                        && current.height == saved.height
                        && current.rotation == saved.rotation
                        && current.projector == saved.projector
                        && current.edge_blend == saved.edge_blend
                        && current.blend_partner == saved.blend_partner
                        && current.black_level == saved.black_level
                        && current.color == saved.color
                        && current.masks == saved.masks
                        && current.calibration == saved.calibration
                })
            })
    }

    /// Build the whole replacement before mutating the project. Never assume
    /// two installations enumerate projectors in the same order.
    pub fn resolve(&self, stage: &Stage) -> io::Result<Vec<StageOutput>> {
        let mismatch = || {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "Match the stage size and output IDs or unique names before applying this preset",
            )
        };
        if self.stage.width != stage.width
            || self.stage.height != stage.height
            || self.stage.outputs.len() != stage.outputs.len()
        {
            return Err(mismatch());
        }
        let mut mapping = HashMap::new();
        let mut slots = vec![None; stage.outputs.len()];
        for saved in &self.stage.outputs {
            let index = if let Some(i) = stage.outputs.iter().position(|o| o.id == saved.id) {
                i
            } else {
                let mut candidates = stage
                    .outputs
                    .iter()
                    .enumerate()
                    .filter(|(_, o)| o.display_name() == saved.display_name());
                let (i, _) = candidates.next().ok_or_else(mismatch)?;
                if candidates.next().is_some()
                    || self
                        .stage
                        .outputs
                        .iter()
                        .filter(|o| o.display_name() == saved.display_name())
                        .count()
                        != 1
                {
                    return Err(mismatch());
                }
                i
            };
            if slots[index].replace(saved).is_some() {
                return Err(mismatch());
            }
            mapping.insert(saved.id.as_str(), &stage.outputs[index].id);
        }
        slots
            .into_iter()
            .zip(&stage.outputs)
            .map(|(saved, current)| {
                let mut next = saved.ok_or_else(mismatch)?.clone();
                next.id = current.id.clone();
                next.name = current.name.clone();
                next.test_pattern = current.test_pattern;
                if let Some(peer) = &next.blend_partner {
                    next.blend_partner =
                        Some((*mapping.get(peer.as_str()).ok_or_else(mismatch)?).clone());
                }
                Ok(next)
            })
            .collect()
    }
}
