//! The editor owns a connection, never the formal playback processes.
mod devices;
mod startup;
pub use devices::Devices;
mod policy;
pub use policy::Policy;
mod deployment;
mod running;
mod schedule;
mod service;
pub use schedule::Schedule;
mod web;
use deployment::Deployment;
use serde::{Deserialize, Serialize};
pub use service::serve;
use std::{
    fs, io,
    net::SocketAddr,
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};
use venom::{
    local_settings as settings,
    localization::tr,
    model::{FrameRate, ShowSection},
    producer::Document,
    protocol::{Request, Response, exchange_with_key},
};

#[derive(Clone, Serialize, Deserialize)]
pub struct LocalShow {
    #[serde(default)]
    looping: bool,
    pub last_frame: u64,
    pub sources: Vec<(String, bool, bool)>,
    files: Vec<String>,
    key: String,
    pub address: SocketAddr,
    pub session: u64,
    pub name: String,
    pub rate: FrameRate,
    pub sections: Vec<ShowSection>,
    pub deployment: String,
    pub outputs: Vec<String>,
    pub revision: u64,
}
fn root() -> io::Result<PathBuf> {
    settings::file("runtime")
}
fn read<T: serde::de::DeserializeOwned>(name: &str) -> io::Result<Option<T>> {
    settings::read(&root()?.join(name))
}
fn write<T: Serialize + ?Sized>(name: &str, value: &T) -> io::Result<()> {
    settings::write(&root()?.join(name), value)
}
fn lock() -> io::Result<fs::File> {
    let dir = root()?;
    fs::create_dir_all(&dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if dir.metadata()?.permissions().mode() & 0o077 != 0 {
            fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))?;
        }
    }
    fs::File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("service.lock"))
}
fn busy() -> io::Result<bool> {
    match lock()?.try_lock() {
        Ok(()) => Ok(false),
        Err(fs::TryLockError::WouldBlock) => Ok(true),
        Err(fs::TryLockError::Error(e)) => Err(e),
    }
}
fn valid_id(id: &str) -> io::Result<()> {
    uuid::Uuid::parse_str(id).map_err(io::Error::other)?;
    Ok(())
}
impl LocalShow {
    pub fn connect() -> io::Result<Option<Self>> {
        if !root()?.join("current.json").exists() || !busy()? {
            return Ok(None);
        }
        let Some(show) = read::<Self>("current.json")? else {
            return Ok(None);
        };
        valid_id(&show.deployment)?;
        if !show.address.ip().is_loopback() {
            return Err(io::Error::other(tr("Invalid local playback address")));
        }
        Ok(Some(show))
    }
    pub fn start(document: Document, audio: bool, id: String) -> io::Result<Self> {
        Self::launch(Deployment::from_document(document, audio, None), id)
    }
    pub fn resume(id: String) -> io::Result<Self> {
        let active: String =
            read("active.json")?.ok_or_else(|| io::Error::other(tr("No deployed show")))?;
        Self::launch(Deployment::saved(active)?, id)
    }
    pub fn has_saved() -> bool {
        root().is_ok_and(|r| r.join("active.json").exists())
    }
    fn launch(plan: Deployment, id: String) -> io::Result<Self> {
        valid_id(&id)?;
        if busy()? {
            return Err(io::Error::other(tr(
                "A live session already exists. Reconnect to control it.",
            )));
        }
        let dir = root()?.join(&id);
        fs::create_dir(&dir)?;
        settings::write(&dir.join("request.json"), &plan)?;
        let mut command = Command::new(std::env::current_exe()?);
        command
            .arg("--local-service")
            .arg(&id)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(fs::File::create(dir.join("service.log"))?);
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            command.process_group(0);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        let mut child = command.spawn()?;
        let deadline = Instant::now() + Duration::from_secs(120);
        loop {
            if let Some(show) = Self::connect()?
                && show.deployment == id
            {
                thread::spawn(move || {
                    let _ = child.wait();
                });
                return Ok(show);
            }
            if child.try_wait()?.is_some() {
                let error = settings::read::<String>(&dir.join("error.json"))?
                    .unwrap_or_else(|| tr("Local service stopped").to_owned());
                return Err(io::Error::other(error));
            }
            if Instant::now() > deadline {
                Self::end(&id)?;
                thread::spawn(move || {
                    let _ = child.wait();
                });
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    tr("Local playback startup timed out"),
                ));
            }
            thread::sleep(Duration::from_millis(60));
        }
    }
    pub fn failure(&self) -> Option<String> {
        read(&format!("{}/error.json", self.deployment))
            .ok()
            .flatten()
    }
    pub fn end(id: &str) -> io::Result<()> {
        valid_id(id)?;
        write(&format!("{id}/stop.json"), &true)
    }
    pub fn send(&self, request: &Request) -> io::Result<Response> {
        if matches!(request, Request::Command(_)) && self.locked() {
            return Err(io::Error::other(tr("Live controls locked")));
        }
        match exchange_with_key(self.address, request, Some(&self.key))? {
            Response::Status { session, .. } if session != self.session => {
                Err(io::Error::other(tr("Live session changed")))
            }
            Response::Rejected(message) => Err(io::Error::other(message)),
            response => Ok(response),
        }
    }
}

impl LocalShow {
    pub fn deploy(
        doc: Document,
        audio: bool,
        revision: u64,
        id: String,
        live: Option<Self>,
        boundary: bool,
    ) -> io::Result<Self> {
        let plan = Deployment::from_document(doc, audio, Some(revision));
        match live {
            Some(show) => {
                show.queue(plan, boundary)?;
                Ok(show)
            }
            None => Self::launch(plan, id),
        }
    }
    fn queue(&self, plan: Deployment, boundary: bool) -> io::Result<()> {
        if self.locked() {
            return Err(io::Error::other(tr("Live controls locked")));
        }
        let dir = root()?.join(&self.deployment);
        let guard = fs::File::options()
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join("queue.lock"))?;
        guard.try_lock().map_err(io::Error::other)?;
        if Self::connect()?.is_none_or(|s| s.session != self.session) {
            return Err(io::Error::other(tr("Live session changed")));
        }
        if dir.join("next.json").exists() {
            return Err(io::Error::other(tr("Preparing deployment…")));
        }
        let _ = fs::remove_file(dir.join("cancel.json"));
        let _ = fs::remove_file(dir.join("switch-error.json"));
        settings::write(&dir.join("next.json"), &(plan, boundary))
    }
    pub fn cues(&self) -> Vec<(u64, u64, String)> {
        read(&format!("{}/cues.json", self.deployment))
            .ok()
            .flatten()
            .unwrap_or_default()
    }
    pub fn locked(&self) -> bool {
        root().is_ok_and(|r| r.join(&self.deployment).join("locked").exists())
    }
    pub fn set_lock(&self, on: bool) -> io::Result<()> {
        if on {
            write(&format!("{}/locked", self.deployment), &true)
        } else {
            fs::remove_file(root()?.join(&self.deployment).join("locked"))
        }
    }
    pub fn overrides(&self) -> Vec<String> {
        read(&format!("{}/program.json", self.deployment))
            .ok()
            .flatten()
            .unwrap_or_default()
    }
    pub fn set_overrides(&self, ids: &[String]) -> io::Result<()> {
        if self.locked() {
            return Err(io::Error::other(tr("Live controls locked")));
        }
        write(&format!("{}/program.json", self.deployment), ids)
    }
    pub fn rollback(&self) -> io::Result<()> {
        let source =
            read("previous.json")?.ok_or_else(|| io::Error::other(tr("No deployed show")))?;
        self.queue(Deployment::saved(source)?, false)
    }
    pub fn switching(&self) -> bool {
        root().is_ok_and(|r| r.join(&self.deployment).join("next.json").exists())
    }
    pub fn cancel_switch(&self) -> io::Result<()> {
        if self.locked() {
            return Err(io::Error::other(tr("Live controls locked")));
        }
        write(&format!("{}/cancel.json", self.deployment), &true)
    }
    pub fn switch_error(&self) -> Option<String> {
        read(&format!("{}/switch-error.json", self.deployment))
            .ok()
            .flatten()
    }
}
impl LocalShow {
    pub fn test_start() -> io::Result<()> {
        let policy = Policy::load()?;
        if policy.maintenance {
            return Err(io::Error::other(tr(
                "Maintenance · disable automatic restart",
            )));
        }
        let id = uuid::Uuid::new_v4().to_string();
        let _guard = lock()?;
        let plan = if policy.previous {
            let previous = read::<String>("previous.json")?
                .ok_or_else(|| io::Error::other(tr("No deployed show")))?;
            Deployment::saved(previous)?
        } else {
            Deployment::saved(
                read("active.json")?.ok_or_else(|| io::Error::other(tr("No deployed show")))?,
            )?
        };
        write(&format!("startup-{id}.json"), &policy)?;
        let result = Self::launch(plan, id.clone());
        let _ = fs::remove_file(root()?.join(format!("startup-{id}.json")));
        result.map(|_| ())
    }
    pub fn blackout() -> bool {
        root().is_ok_and(|r| r.join("blackout").exists() || r.join("scheduled-black").exists())
    }
    pub fn set_blackout(on: bool) -> io::Result<()> {
        if on {
            write("blackout", &true)
        } else {
            Schedule::reveal()?;
            match fs::remove_file(root()?.join("blackout")) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
                r => r,
            }
        }
    }
}
