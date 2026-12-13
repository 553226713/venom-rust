use crate::{
    asset_manager::{cache_filename, sha256},
    model::AssetRef,
    protocol::Peer,
};
use std::{
    fs,
    io::{self, Write},
    net::SocketAddr,
    path::Path,
};

pub(super) fn fetch(
    address: SocketAddr,
    token: &str,
    cache: &Path,
    asset: &AssetRef,
    progress: impl Fn(u64, u64),
) -> io::Result<()> {
    let Some((id, ext)) = asset.content_id().zip(asset.extension()) else {
        return Ok(());
    };
    let file = cache_filename(id, ext).ok_or_else(|| io::Error::other("Invalid media name"))?;
    let destination = cache.join(&file);
    if destination.is_file() && sha256(&destination)? == id {
        return Ok(());
    }
    fs::create_dir_all(cache)?;
    let part = cache.join(format!(".{file}.part"));
    let mut writer = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&part)?;
    writer.try_lock().map_err(io::Error::other)?;
    let mut offset = writer.metadata()?.len();
    loop {
        let mut request = b"asset:".to_vec();
        serde_json::to_writer(&mut request, &(&file, offset))?;
        let reply = Peer::call(address, token, &request)?;
        let (size, chunk) = reply
            .split_at_checked(8)
            .ok_or_else(|| io::Error::other("Incomplete transfer"))?;
        let total = u64::from_be_bytes(size.try_into().unwrap());
        if offset > total
            || chunk.len() as u64 > total - offset
            || (chunk.is_empty() && offset != total)
        {
            writer.set_len(0)?;
            return Err(io::Error::other("Invalid asset length"));
        }
        if fs2::available_space(cache)? < total - offset {
            return Err(io::Error::new(
                io::ErrorKind::StorageFull,
                crate::localization::tr("Insufficient deployment disk space"),
            ));
        }
        writer.write_all(chunk)?;
        offset += chunk.len() as u64;
        progress(offset, total);
        if offset == total {
            break;
        }
    }
    writer.sync_all()?;
    drop(writer);
    if sha256(&part)? != id {
        fs::remove_file(part)?;
        return Err(io::Error::other("SHA-256 mismatch"));
    }
    fs::rename(part, destination)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ImageFormat;
    use sha2::{Digest, Sha256};
    use std::net::TcpListener;
    #[test]
    fn resumes_partial_object_and_rejects_corruption_before_rename() {
        let cache = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        fs::create_dir(&cache).unwrap();
        let bytes = b"verified-content";
        let hash = format!("{:x}", Sha256::digest(bytes));
        let asset = AssetRef::Image {
            id: hash.clone(),
            format: ImageFormat::Png,
        };
        let target = cache.join(format!("{hash}.png"));
        let part = cache.join(format!(".{hash}.png.part"));
        fs::write(&part, &bytes[..4]).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let key = "a".repeat(64);
        let token = format!("{}.{key}", uuid::Uuid::new_v4());
        let server = std::thread::spawn(move || {
            for offset in [4, 0] {
                Peer::serve(
                    listener.accept().unwrap().0,
                    |_| Ok(key.clone()),
                    |_, request| {
                        let (file, requested): (String, usize) =
                            serde_json::from_slice(request.strip_prefix(b"asset:").unwrap())?;
                        assert_eq!(file, format!("{hash}.png"));
                        assert_eq!(requested, offset);
                        let mut response = (bytes.len() as u64).to_be_bytes().to_vec();
                        response.extend_from_slice(&bytes[offset..]);
                        if offset == 4 {
                            response[8] ^= 1
                        }
                        Ok(response)
                    },
                )
                .unwrap();
            }
        });
        assert!(fetch(address, &token, &cache, &asset, |_, _| {}).is_err());
        assert!(!part.exists() && !target.exists());
        fetch(address, &token, &cache, &asset, |done, total| {
            assert_eq!(done, total)
        })
        .unwrap();
        server.join().unwrap();
        assert_eq!(fs::read(&target).unwrap(), bytes);
        fetch(address, &token, &cache, &asset, |_, _| {
            panic!("cache hit should avoid transfer")
        })
        .unwrap();
        fs::remove_dir_all(cache).unwrap();
    }
}
