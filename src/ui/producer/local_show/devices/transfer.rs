use super::*;
use std::io::Write;
use venom::{
    asset_manager::{cache_filename, sha256},
    model::{AssetManifest, Show},
};

type Package = (String, Show, bool);
const CHUNK: usize = 1024 * 1024;
#[derive(Serialize, Deserialize)]
enum Task {
    Inspect,
    Offset(String, u64),
    Append(String, u64),
    Stage(Box<Package>),
    Activate(String, Option<(u64, bool)>),
}
fn files(show: &Show) -> io::Result<Vec<String>> {
    let invalid = || io::Error::other(tr("Invalid deployment manifest"));
    let program = show.timeline.program.as_ref().ok_or_else(invalid)?;
    let manifest = show
        .asset_manifest
        .as_ref()
        .filter(|m| {
            m.is_valid()
                && m.version == AssetManifest::VERSION
                && m.show_revision == show.revision
                && m.show_id == program.project_id
        })
        .ok_or_else(invalid)?;
    if program
        .assets
        .values()
        .any(|a| a.content_id().is_some() && !manifest.assets.iter().any(|m| m.content == *a))
    {
        return Err(invalid());
    }
    manifest
        .assets
        .iter()
        .filter(|m| m.content.content_id().is_some())
        .map(|m| {
            cache_filename(
                m.content.content_id().unwrap(),
                m.content.extension().unwrap_or(""),
            )
            .ok_or_else(invalid)
        })
        .collect()
}
fn paths(id: &str, file: &str) -> io::Result<(PathBuf, PathBuf)> {
    let (hash, ext) = file.split_once('.').ok_or(io::ErrorKind::InvalidInput)?;
    if cache_filename(hash, ext).is_none() || ext.len() > 32 {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let cache = root()?.join("cache");
    fs::create_dir_all(&cache)?;
    Ok((cache.join(file), cache.join(format!(".{id}.{file}.part"))))
}
fn verify(id: &str, package: &Package) -> io::Result<()> {
    for file in files(&package.1)? {
        let (dest, part) = paths(id, &file)?;
        if dest.exists() && sha256(&dest)? == file[..64] {
            continue;
        }
        if !part.exists() || sha256(&part)? != file[..64] {
            let _ = fs::remove_file(part);
            return Err(io::Error::other(format!("SHA-256 · {file}")));
        }
        fs::rename(part, dest)?;
    }
    Ok(())
}
fn writable(id: &str) -> io::Result<()> {
    let d = Devices::load()?;
    if !d.enabled || d.access.get(id) != Some(&true) || !d.publishers.contains(id) {
        return Err(io::Error::other(tr("Remote deployment is not authorized")));
    }
    if Policy::load()?.maintenance || LocalShow::connect()?.is_some_and(|s| s.locked()) {
        return Err(io::Error::other(tr("Live controls locked")));
    }
    Ok(())
}
pub(super) fn handle(id: &str, bytes: &[u8]) -> io::Result<String> {
    valid_id(id)?;
    let split = bytes
        .iter()
        .position(|b| *b == 0)
        .ok_or(io::ErrorKind::InvalidData)?;
    let task: Task = serde_json::from_slice(&bytes[..split])?;
    let data = &bytes[split + 1..];
    if matches!(task, Task::Inspect) {
        let Some(live) = LocalShow::connect()? else {
            return Ok(String::new());
        };
        let Response::Status {
            playback, nodes, ..
        } = live.send(&Request::Status)?
        else {
            return Err(io::ErrorKind::InvalidData.into());
        };
        let ready = nodes.iter().filter(|n| n.ready).count();
        return Ok(format!(
            "{} · v{} · {} · {} · {ready}/{}",
            live.name,
            live.revision,
            live.session,
            playback.frame,
            nodes.len()
        ));
    }
    static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = SERIAL.try_lock().map_err(|_| io::ErrorKind::WouldBlock)?;
    writable(id)?;
    match task {
        Task::Inspect => unreachable!(),
        Task::Offset(file, size) => {
            let (dest, part) = paths(id, &file)?;
            if dest.exists() && dest.metadata()?.len() == size && sha256(&dest)? == file[..64] {
                return Ok(size.to_string());
            }
            let offset = part.metadata().map(|m| m.len()).unwrap_or(0);
            if offset > size {
                fs::remove_file(&part)?;
                return Ok("0".into());
            }
            if fs2::available_space(&root()?)? < size - offset {
                return Err(io::Error::other(tr("Insufficient deployment disk space")));
            }
            if size == 0 {
                fs::File::create(part)?;
            }
            Ok(offset.to_string())
        }
        Task::Append(file, offset) => {
            let (_, part) = paths(id, &file)?;
            let mut f = fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(part)?;
            if f.metadata()?.len() != offset || data.is_empty() || data.len() > CHUNK {
                return Err(io::ErrorKind::InvalidData.into());
            }
            f.write_all(data)?;
            Ok((offset + data.len() as u64).to_string())
        }
        Task::Stage(mut package) => {
            if let Some(audio) = settings::read::<bool>(&settings::file("runner-audio.json")?)? {
                package.2 = audio;
            }
            verify(id, &package)?;
            let source = uuid::Uuid::new_v4().to_string();
            write(&format!("{source}/show.json"), &package)?;
            Deployment::saved(source.clone())?.prepare(&source)?;
            if Devices::load()?.server_only
                && !Devices::load()?
                    .runners()
                    .iter()
                    .any(|(_, required)| *required)
            {
                return Err(io::Error::other(tr("Select a required remote Runner")));
            }
            write(
                &format!("staged-{id}.json"),
                &(&source, LocalShow::connect()?.map(|s| s.session)),
            )?;
            Ok(source)
        }
        Task::Activate(source, frame) => {
            let staged = root()?.join(format!("staged-{id}.json"));
            let current = LocalShow::connect()?;
            if settings::read::<(String, Option<u64>)>(&staged)?
                != Some((source.clone(), current.as_ref().map(|s| s.session)))
            {
                return Err(io::Error::other(tr("Live session changed")));
            }
            fs::remove_file(staged)?;
            let plan = Deployment::saved(source.clone())?;
            let deployment = uuid::Uuid::new_v4().to_string();
            let started = if let Some(live) = current {
                if frame.is_some() {
                    return Err(io::Error::other(tr("Target must be idle")));
                }
                live.queue(plan, false)?;
                live
            } else {
                if let Some(frame) = frame {
                    write(&format!("handover-{deployment}.json"), &frame)?;
                }
                LocalShow::launch(plan, deployment)?
            };
            for _ in 0..1250 {
                if read::<String>("active.json")?.as_ref() == Some(&source)
                    && LocalShow::connect()?.is_some()
                {
                    return Ok(tr("Ready").into());
                }
                if let Some(e) = started.failure().or_else(|| started.switch_error()) {
                    return Err(io::Error::other(e));
                }
                thread::sleep(Duration::from_millis(100));
            }
            Err(io::ErrorKind::TimedOut.into())
        }
    }
}
impl Devices {
    fn request(&self, task: Task, data: &[u8]) -> io::Result<String> {
        let addr = self.address.trim().parse().map_err(io::Error::other)?;
        let mut packet = b"manage:".to_vec();
        serde_json::to_writer(&mut packet, &task)?;
        packet.push(0);
        packet.extend_from_slice(data);
        let response = Peer::call(addr, self.code.trim(), &packet)?;
        serde_json::from_slice::<Result<String, String>>(&response)?.map_err(io::Error::other)
    }
    pub fn publish(&self, mode: &str) -> io::Result<String> {
        if mode == "status" {
            let status = self.request(Task::Inspect, &[])?;
            return Ok(if status.is_empty() {
                tr("Idle").into()
            } else {
                status
            });
        }
        let source = read::<String>("active.json")?
            .ok_or_else(|| io::Error::other(tr("No deployed show")))?;
        valid_id(&source)?;
        let mut package: Package =
            read(&format!("{source}/show.json"))?.ok_or(io::ErrorKind::NotFound)?;
        let handover = if mode == "handover" {
            let live =
                LocalShow::connect()?.ok_or_else(|| io::Error::other(tr("No running show")))?;
            if live.locked() || live.switching() || !self.request(Task::Inspect, &[])?.is_empty() {
                return Err(io::Error::other(tr("Target must be idle")));
            }
            if let Some(program) = &mut package.1.timeline.program {
                std::sync::Arc::make_mut(program).timeline_settings.looping = live.looping;
            }
            Some((source, live.session))
        } else {
            None
        };
        self.send_package(package, handover)
    }
    pub fn deploy_version(&self, doc: Document, revision: u64) -> io::Result<String> {
        let show = venom::director::prepare_revision(
            doc.project(),
            doc.path(),
            &root()?.join("cache"),
            revision,
        )?;
        self.send_package((doc.project().name.clone(), show, true), None)
    }
    pub fn target(&self) -> String {
        format!("{} · {}", self.venue, self.address)
    }
    fn send_package(
        &self,
        package: Package,
        handover: Option<(String, u64)>,
    ) -> io::Result<String> {
        let mut buffer = vec![0; CHUNK];
        for file in files(&package.1)? {
            let mut f = fs::File::open(root()?.join("cache").join(&file))?;
            let size = f.metadata()?.len();
            let mut offset = self
                .request(Task::Offset(file.clone(), size), &[])?
                .parse::<u64>()
                .map_err(io::Error::other)?;
            f.seek(io::SeekFrom::Start(offset))?;
            while offset < size {
                let n = f.read(&mut buffer)?;
                if n == 0 {
                    return Err(io::ErrorKind::UnexpectedEof.into());
                }
                self.request(Task::Append(file.clone(), offset), &buffer[..n])?;
                offset += n as u64;
            }
        }
        let staged = self.request(Task::Stage(Box::new(package)), &[])?;
        let mut frame = None;
        if let Some((source, session)) = handover {
            if !self.request(Task::Inspect, &[])?.is_empty() {
                return Err(io::Error::other(tr("Target must be idle")));
            }
            let live =
                LocalShow::connect()?.ok_or_else(|| io::Error::other(tr("No running show")))?;
            if live.session != session
                || live.locked()
                || live.switching()
                || read::<String>("active.json")? != Some(source)
            {
                return Err(io::Error::other(tr("Live session changed")));
            }
            let Response::Status { playback, .. } = live.send(&Request::Status)? else {
                return Err(io::ErrorKind::InvalidData.into());
            };
            frame = Some((
                playback.frame,
                playback.state == venom::playback::PlaybackState::Playing,
            ));
            write("handed-over.json", &live.session)?;
            LocalShow::end(&live.deployment)?;
            for _ in 0..100 {
                if !busy()? {
                    break;
                }
                thread::sleep(Duration::from_millis(100));
            }
            if busy()? {
                return Err(io::ErrorKind::TimedOut.into());
            }
        }
        self.request(Task::Activate(staged, frame), &[])
    }
}
