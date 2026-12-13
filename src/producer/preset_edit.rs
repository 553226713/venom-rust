use super::{EditCommand, EditContext, EditLabel};
use crate::{
    model::{CalibrationPreset, Project},
    project_file,
};
use std::{io, sync::Arc};

pub enum PresetEdit {
    Save(String),
    Import(CalibrationPreset),
    Apply(String),
    Delete(String),
}

impl PresetEdit {
    fn add(project: &mut Project, preset: CalibrationPreset) -> io::Result<()> {
        project_file::validate_preset(&preset)?;
        if project
            .calibration_presets
            .iter()
            .any(|p| p.name == preset.name)
        {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "This calibration preset name is already in use",
            ));
        }
        project.calibration_presets.push(Arc::new(preset));
        Ok(())
    }
}

impl EditCommand for PresetEdit {
    type Output = ();
    fn label(&self) -> EditLabel {
        EditLabel::new(match self {
            Self::Save(_) => "Save calibration preset",
            Self::Import(_) => "Import calibration preset",
            Self::Apply(_) => "Apply calibration preset",
            Self::Delete(_) => "Delete calibration preset",
        })
    }
    fn apply(self, project: &mut Project, _: &EditContext<'_>) -> io::Result<()> {
        match self {
            Self::Save(name) => {
                Self::add(project, CalibrationPreset::capture(&name, &project.stage))
            }
            Self::Import(mut preset) => {
                let outputs = preset.resolve(&project.stage)?;
                preset.stage.outputs = outputs;
                for o in &mut preset.stage.outputs {
                    o.test_pattern = None;
                }
                Self::add(project, preset)
            }
            Self::Apply(ref name) | Self::Delete(ref name) => {
                let i = project
                    .calibration_presets
                    .iter()
                    .position(|p| p.name == *name)
                    .ok_or_else(|| {
                        io::Error::new(io::ErrorKind::NotFound, "Calibration preset not found")
                    })?;
                if matches!(self, Self::Apply(_)) {
                    project.stage.outputs =
                        project.calibration_presets[i].resolve(&project.stage)?;
                } else {
                    project.calibration_presets.remove(i);
                }
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests;
