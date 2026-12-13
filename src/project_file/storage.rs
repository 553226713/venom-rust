use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

use crate::model::Project;

use super::validate;

const MAX_BYTES: u64 = 16 * 1024 * 1024;
static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

pub(crate) fn parent(path: &Path) -> &Path {
    path.parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}

pub fn load(path: &Path) -> io::Result<Project> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Project file is too large",
        ));
    }
    // Read the header first so future versions get a version error even if their body changes.
    #[derive(serde::Deserialize)]
    struct Header {
        format_version: u32,
    }
    let header: Header = serde_json::from_slice(&bytes).map_err(json_error)?;
    if header.format_version != Project::FORMAT_VERSION {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "Unsupported project version {} (expected {})",
                header.format_version,
                Project::FORMAT_VERSION
            ),
        ));
    }
    let project: Project = serde_json::from_slice(&bytes).map_err(json_error)?;
    validate(&project)?;
    Ok(project)
}

/// Creates a project without overwriting an existing file.
pub fn create(path: &Path, project: &Project) -> io::Result<()> {
    write_project(path, project, false)
}

/// Atomically replaces the project file after validation and a complete write.
pub fn save(path: &Path, project: &Project) -> io::Result<()> {
    write_project(path, project, true)
}

fn write_project(path: &Path, project: &Project, replace: bool) -> io::Result<()> {
    validate(project)?;
    write_json(path, project, replace)
}

pub fn load_preset(path: &Path) -> io::Result<crate::model::CalibrationPreset> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Calibration preset is too large",
        ));
    }
    let preset = serde_json::from_slice(&bytes)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "Invalid calibration preset"))?;
    super::validate_preset(&preset)?;
    Ok(preset)
}

pub fn export_preset(path: &Path, preset: &crate::model::CalibrationPreset) -> io::Result<()> {
    super::validate_preset(preset)?;
    write_json(path, preset, false)
}

fn write_json(path: &Path, value: &impl serde::Serialize, replace: bool) -> io::Result<()> {
    let mut bytes = serde_json::to_vec_pretty(value).map_err(json_error)?;
    bytes.push(b'\n');
    if bytes.len() as u64 > MAX_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Project file is too large",
        ));
    }

    let (temporary, mut file) = loop {
        let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let temporary = parent(path).join(format!(".venom-{}-{sequence}.tmp", std::process::id()));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
        {
            Ok(file) => break (temporary, file),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    };
    let written = file.write_all(&bytes).and_then(|()| file.sync_all());
    drop(file);
    let result = written.and_then(|()| {
        if replace {
            fs::rename(&temporary, path)
        } else {
            fs::hard_link(&temporary, path)
        }
    });
    if !replace || result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
}

fn json_error(error: serde_json::Error) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error)
}
