use std::{
    fs, io,
    path::{Path, PathBuf},
};
use venom::localization::tr;

use sha2::{Digest, Sha256};

use super::Bindings;

pub(crate) fn config_path(project_id: &str, runner_id: &str) -> io::Result<PathBuf> {
    let root = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                tr("No local configuration directory"),
            )
        })?;
    let key = Sha256::digest(serde_json::to_vec(&(project_id, runner_id))?);
    Ok(root
        .join("venom")
        .join("displays")
        .join(format!("{key:x}.json")))
}

pub(crate) fn read(path: &Path) -> io::Result<Bindings> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(io::Error::from),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Bindings::new()),
        Err(error) => Err(error),
    }
}

pub(crate) fn save(path: &Path, bindings: &Bindings) -> io::Result<()> {
    let directory = path.parent().unwrap();
    fs::create_dir_all(directory)?;
    let temporary = directory.join(format!(".{}.tmp", uuid::Uuid::new_v4()));
    let bytes = serde_json::to_vec_pretty(bindings)?;
    let result = fs::write(&temporary, bytes).and_then(|()| fs::rename(&temporary, path));
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
}
