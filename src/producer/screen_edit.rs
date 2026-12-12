use std::{io, num::NonZeroU32};

use crate::model::{Project, ScreenCalibration, Stage, StageOutput};

use super::{EditCommand, EditContext, EditLabel, MergeKey};

#[cfg(test)]
mod tests;

pub enum ScreenEdit {
    Add(StageOutput),
    Duplicate(String),
    Update(StageOutput),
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
    pub fn new_screen(stage: &Stage) -> StageOutput {
        let name = (1..)
            .map(|number| format!("Screen {number}"))
            .find(|name| {
                stage
                    .outputs
                    .iter()
                    .all(|output| output.display_name() != name)
            })
            .unwrap();
        let mut screen = StageOutput {
            calibration: None,
            test_pattern: None,
            masks: Vec::new(),
            edge_blend: Default::default(),
            black_level: Default::default(),
            color: Default::default(),
            rotation: Default::default(),
            id: uuid::Uuid::new_v4().to_string(),
            name: Some(name),
            x: 0,
            y: 0,
            width: stage.width,
            height: stage.height,
        };
        if !stage.outputs.is_empty() {
            screen.width = NonZeroU32::new(stage.width.get() / 2).unwrap_or(NonZeroU32::MIN);
            screen.height = NonZeroU32::new(stage.height.get() / 2).unwrap_or(NonZeroU32::MIN);
            let right = stage.width.get() - screen.width.get();
            let bottom = stage.height.get() - screen.height.get();
            for (x, y) in [(0, 0), (right, 0), (0, bottom), (right, bottom)] {
                if stage.outputs.iter().all(|existing| {
                    x + screen.width.get() <= existing.x
                        || existing.x + existing.width.get() <= x
                        || y + screen.height.get() <= existing.y
                        || existing.y + existing.height.get() <= y
                }) {
                    (screen.x, screen.y) = (x, y);
                    break;
                }
            }
        }
        screen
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
                stage.outputs.push(screen);
                Ok(Some(id))
            }
            Self::Duplicate(id) => {
                let index = screen_index(stage, &id)?;
                let mut copy = stage.outputs[index].clone();
                copy.name = Some(format!("{} copy", copy.display_name()));
                copy.id = uuid::Uuid::new_v4().to_string();
                let id = copy.id.clone();
                stage.outputs.insert(index + 1, copy);
                Ok(Some(id))
            }
            Self::Update(mut screen) => {
                let index = screen_index(stage, &screen.id)?;
                validate_screen(stage, &mut screen)?;
                let id = screen.id.clone();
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
            Self::Update(_) => "Update screen",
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

fn validate_screen(stage: &Stage, screen: &mut StageOutput) -> io::Result<()> {
    let name = screen.display_name().trim();
    if name.is_empty() {
        return Err(invalid("Enter a screen name"));
    }
    screen.name = (name != screen.id).then(|| name.to_owned());
    if !stage.contains(screen) {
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
