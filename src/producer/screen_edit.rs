use std::{io, num::NonZeroU32};

use crate::model::{Project, ScreenCalibration, Stage, StageOutput};

use super::{EditCommand, EditContext, EditLabel, MergeKey};

#[cfg(test)]
mod tests;

pub enum ScreenEdit {
    Add(StageOutput),
    Duplicate(String),
    Update(StageOutput),
    CommitDrag(StageOutput),
    /// Discrete point confirmations and solves must never merge with slider edits.
    Survey(StageOutput),
    SyncColor {
        id: String,
        targets: Vec<String>,
    },
    PairBlend {
        id: String,
        peer: Option<String>,
    },
    Calibrate {
        id: String,
        calibration: Option<ScreenCalibration>,
    },
    Move {
        id: String,
        up: bool,
    },
    Delete {
        id: String,
        move_cues_to_stage: bool,
    },
    ResizeStage {
        width: NonZeroU32,
        height: NonZeroU32,
    },
}

impl ScreenEdit {
    pub fn new_projector(stage: &Stage) -> StageOutput {
        let raster = Stage::default();
        let name = (1..)
            .map(|number| {
                crate::localization::message("Projector {number}", &[("number", &number)])
            })
            .find(|name| stage.outputs.iter().all(|o| o.display_name() != name))
            .unwrap();
        StageOutput {
            projector: Some(crate::model::Projector {
                enabled: true,
                ..Default::default()
            }),
            calibration: None,
            test_pattern: None,
            masks: Vec::new(),
            edge_blend: Default::default(),
            blend_partner: None,
            black_level: Default::default(),
            color: Default::default(),
            rotation: Default::default(),
            id: uuid::Uuid::new_v4().to_string(),
            name: Some(name),
            visible: true,
            x: 0,
            y: 0,
            width: raster.width,
            height: raster.height,
        }
    }

    pub(super) fn apply(self, project: &mut Project) -> io::Result<Option<String>> {
        let stage = &mut project.stage;
        match self {
            Self::Add(mut screen) => {
                if screen.id.is_empty() || stage.outputs.iter().any(|output| output.id == screen.id)
                {
                    return Err(invalid("Invalid or duplicate screen ID"));
                }
                validate_screen(stage, &mut screen)?;
                let id = screen.id.clone();
                screen.blend_partner = None;
                stage.outputs.push(screen);
                Ok(Some(id))
            }
            Self::Duplicate(id) => {
                let index = screen_index(stage, &id)?;
                let mut copy = stage.outputs[index].clone();
                copy.blend_partner = None;
                copy.name = Some(format!("{} copy", copy.display_name()));
                copy.id = uuid::Uuid::new_v4().to_string();
                let id = copy.id.clone();
                stage.outputs.insert(index + 1, copy);
                Ok(Some(id))
            }
            Self::SyncColor { id, targets } => {
                let color = stage.outputs[screen_index(stage, &id)?].color;
                if !color.validate() {
                    return Err(invalid("Color correction values are out of range"));
                }
                if targets.is_empty() || targets.contains(&id) {
                    return Err(invalid("Select other outputs to synchronize"));
                }
                let indices = targets
                    .iter()
                    .map(|target| screen_index(stage, target))
                    .collect::<io::Result<Vec<_>>>()?;
                for i in indices {
                    stage.outputs[i].color = color;
                }
                Ok(Some(id))
            }
            Self::PairBlend { id, peer } => {
                let i = screen_index(stage, &id)?;
                if let Some(other) = peer {
                    let j = screen_index(stage, &other)?;
                    let a = &stage.outputs[i];
                    let b = &stage.outputs[j];
                    if a.blend_partner.as_ref().is_some_and(|p| p != &other)
                        || b.blend_partner.as_ref().is_some_and(|p| p != &id)
                    {
                        return Err(invalid("Unlink the current blend pair first"));
                    }
                    let overlap = linked_overlap(a, b)?;
                    let gamma = a.edge_blend.gamma_for(overlap.edge);
                    let [a, b] = stage
                        .outputs
                        .get_disjoint_mut([i, j])
                        .map_err(|_| invalid("Invalid blend pair"))?;
                    overlap.sync(
                        &mut a.edge_blend,
                        &mut b.edge_blend,
                        overlap.pixels as f32,
                        gamma,
                    );
                    a.blend_partner = Some(other);
                    b.blend_partner = Some(id.clone());
                } else {
                    unlink(stage, i);
                }
                Ok(Some(id))
            }
            Self::CommitDrag(mut screen) | Self::Survey(mut screen) | Self::Update(mut screen) => {
                let index = screen_index(stage, &screen.id)?;
                validate_screen(stage, &mut screen)?;
                let id = screen.id.clone();
                let original = &stage.outputs[index];
                screen.blend_partner = original.blend_partner.clone();
                if let Some(peer) = &screen.blend_partner {
                    let j = screen_index(stage, peer)?;
                    let b = &stage.outputs[j];
                    let overlap = linked_overlap(&screen, b)?;
                    let old = linked_overlap(original, b)?;
                    if old.edge != overlap.edge {
                        return Err(invalid("Unlink the current blend pair first"));
                    }
                    let blend = &mut screen.edge_blend;
                    let gamma = if blend.gamma != original.edge_blend.gamma {
                        blend.gamma
                    } else {
                        blend.gamma_for(overlap.edge)
                    };
                    let pixels = if old != overlap {
                        overlap.pixels as f32
                    } else {
                        blend.width(overlap.edge) * overlap.span as f32
                    };
                    if old != overlap
                        || blend.width(overlap.edge) != original.edge_blend.width(overlap.edge)
                        || gamma != original.edge_blend.gamma_for(overlap.edge)
                    {
                        overlap.sync(blend, &mut stage.outputs[j].edge_blend, pixels, gamma);
                    }
                }
                stage.outputs[index] = screen;
                Ok(Some(id))
            }
            Self::Calibrate { id, calibration } => {
                let index = screen_index(stage, &id)?;
                let mut screen = stage.outputs[index].clone();
                screen.calibration = calibration;
                validate_screen(stage, &mut screen)?;
                stage.outputs[index] = screen;
                Ok(Some(id))
            }
            Self::Move { id, up } => {
                let index = screen_index(stage, &id)?;
                let other = if up {
                    index.saturating_sub(1)
                } else {
                    (index + 1).min(stage.outputs.len() - 1)
                };
                stage.outputs.swap(index, other);
                Ok(Some(id))
            }
            Self::Delete {
                id,
                move_cues_to_stage,
            } => {
                let index = screen_index(stage, &id)?;
                let cues = project.layers.iter_mut().flat_map(|layer| &mut layer.cues);
                for cue in cues.filter(|cue| cue.output_id.as_deref() == Some(id.as_str())) {
                    if !move_cues_to_stage {
                        return Err(invalid(
                            "Confirm moving this screen's cues to the full stage",
                        ));
                    }
                    cue.output_id = None;
                }
                unlink(stage, index);
                stage.outputs.remove(index);
                Ok(stage
                    .outputs
                    .get(index)
                    .or_else(|| stage.outputs.last())
                    .map(|screen| screen.id.clone()))
            }
            Self::ResizeStage { width, height } => {
                let proposed = Stage {
                    surfaces: Vec::new(),
                    legacy_cameras: Vec::new(),
                    width,
                    height,
                    outputs: Vec::new(),
                };
                if let Some(screen) = stage
                    .outputs
                    .iter()
                    .find(|screen| !proposed.contains(screen))
                {
                    return Err(invalid(format!(
                        "The new stage is too small for {}",
                        screen.display_name()
                    )));
                }
                stage.width = width;
                stage.height = height;
                Ok(None)
            }
        }
    }
}

impl EditCommand for ScreenEdit {
    type Output = Option<String>;

    fn label(&self) -> EditLabel {
        EditLabel::new(match self {
            Self::Add(_) => "Add screen",
            Self::Duplicate(_) => "Duplicate screen",
            Self::Update(_) | Self::CommitDrag(_) => "Update screen",
            Self::Survey(_) => "SPATIAL CALIBRATION",
            Self::SyncColor { .. } => "Sync output color",
            Self::PairBlend { .. } => "Edit blend pair",
            Self::Calibrate { .. } => "Calibrate screen",
            Self::Move { .. } => "Reorder screen",
            Self::Delete { .. } => "Delete screen",
            Self::ResizeStage { .. } => "Resize stage",
        })
    }

    fn apply(self, project: &mut Project, _context: &EditContext<'_>) -> io::Result<Self::Output> {
        ScreenEdit::apply(self, project)
    }

    fn merge_key(&self) -> Option<MergeKey> {
        match self {
            Self::Update(screen) => Some(MergeKey::new(&screen.id, "screen")),
            _ => None,
        }
    }
}

fn linked_overlap(a: &StageOutput, b: &StageOutput) -> io::Result<crate::model::BlendOverlap> {
    crate::model::BlendOverlap::between(a, b)
        .filter(|o| o.pixels as f32 <= o.max_pixels())
        .ok_or_else(|| {
            invalid("Align the outputs with a shared strip up to 50% wide, or unlink them")
        })
}

fn unlink(stage: &mut Stage, index: usize) {
    if let Some(peer) = stage.outputs[index].blend_partner.take()
        && let Some(other) = stage.outputs.iter_mut().find(|o| o.id == peer)
    {
        other.blend_partner = None;
    }
}

fn validate_screen(stage: &Stage, screen: &mut StageOutput) -> io::Result<()> {
    if let Some(p) = &screen.projector {
        p.validate()?;
    }
    let name = screen.display_name().trim();
    if name.is_empty() {
        return Err(invalid("Enter a screen name"));
    }
    screen.name = (name != screen.id).then(|| name.to_owned());
    if !stage.contains(screen) {
        if screen.projector.as_ref().is_some_and(|p| p.enabled) {
            return Err(invalid(
                "Projector resolution exceeds 16384 pixels per side",
            ));
        }
        return Err(invalid("The screen crop must fit inside the stage"));
    }
    if let Some(calibration) = &screen.calibration {
        calibration
            .validate()
            .map_err(|error| invalid(error.message()))?;
    }
    if !screen.edge_blend.validate() {
        return Err(invalid("Edge blend values are out of range"));
    }
    if !screen.black_level.validate() {
        return Err(invalid("Black level values are out of range"));
    }
    if !screen.color.validate() {
        return Err(invalid("Color correction values are out of range"));
    }
    Ok(())
}

fn screen_index(stage: &Stage, id: &str) -> io::Result<usize> {
    stage
        .outputs
        .iter()
        .position(|screen| screen.id == id)
        .ok_or_else(|| invalid("Screen no longer exists"))
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message.into())
}
