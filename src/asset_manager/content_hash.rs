use std::{fs::File, io, path::Path};

use sha2::{Digest, Sha256};

pub(crate) fn sha256(path: &Path) -> io::Result<String> {
    let mut hasher = Sha256::new();
    io::copy(&mut File::open(path)?, &mut hasher)?;
    Ok(format!("{:x}", hasher.finalize()))
}

pub(crate) fn cache_filename(id: &str, extension: &str) -> Option<String> {
    let valid = id.len() == 64
        && id
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
    valid.then(|| format!("{id}.{extension}"))
}
