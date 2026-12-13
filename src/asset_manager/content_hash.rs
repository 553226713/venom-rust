use std::{
    fs::File,
    io::{self, Read, Write},
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

use sha2::{Digest, Sha256};

pub fn sha256(path: &Path) -> io::Result<String> {
    let mut hasher = Sha256::new();
    io::copy(&mut File::open(path)?, &mut hasher)?;
    Ok(format!("{:x}", hasher.finalize()))
}

/// Copies a file while hashing the exact bytes written to the destination.
pub(crate) fn copy_with_hash(
    source: &Path,
    destination: &Path,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> io::Result<String> {
    let mut reader = File::open(source)?;
    let mut writer = File::create(destination)?;
    let total = reader.metadata()?.len();
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1024 * 1024];
    let mut copied = 0u64;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "Media import was cancelled",
            ));
        }
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        writer.write_all(&buffer[..read])?;
        copied += read as u64;
        progress(copied, total);
    }
    writer.sync_all()?;
    Ok(format!("{:x}", hasher.finalize()))
}

pub fn cache_filename(id: &str, extension: &str) -> Option<String> {
    if extension.is_empty() || !extension.bytes().all(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    let valid = id.len() == 64
        && id
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
    valid.then(|| format!("{id}.{extension}"))
}
