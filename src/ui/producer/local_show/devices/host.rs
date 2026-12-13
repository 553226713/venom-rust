use super::*;

fn host_lock() -> io::Result<fs::File> {
    let _ = lock()?;
    fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(root()?.join("host.lock"))
}
fn alive() -> io::Result<bool> {
    match host_lock()?.try_lock() {
        Ok(()) => Ok(false),
        Err(fs::TryLockError::WouldBlock) => Ok(true),
        Err(fs::TryLockError::Error(e)) => Err(e),
    }
}
impl Devices {
    pub fn ensure_host(&self) -> io::Result<()> {
        if !self.enabled || alive()? {
            return Ok(());
        }
        let mut command = Command::new(std::env::current_exe()?);
        command
            .arg("--host")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(fs::File::create(root()?.join("host.log"))?);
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
        thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
    pub(super) fn host_status(&self, ui: &mut egui::Ui) -> io::Result<()> {
        ui.ctx().request_repaint_after(Duration::from_secs(1));
        if alive()? {
            if let Some(status) = read::<String>("host-status.json")? {
                ui.label(status);
            }
        } else if ui.button(tr("Start background service")).clicked() {
            self.ensure_host()?
        }
        Ok(())
    }
    pub fn host(login: bool) -> io::Result<()> {
        let guard = host_lock()?;
        if let Err(e) = guard.try_lock() {
            return match e {
                fs::TryLockError::WouldBlock => Ok(()),
                fs::TryLockError::Error(e) => Err(e),
            };
        }
        let mut workers: Vec<thread::JoinHandle<()>> = vec![];
        let mut listener = None;
        let mut last = String::new();
        let mut beacon = discovery::Beacon::default();
        let mut devices = Self::load()?;
        let policy = Policy::load()?;
        let mut startup = None;
        if login && !busy()? && !policy.maintenance {
            let _ = fs::remove_file(root()?.join("startup-error.json"));
            let paired = devices.satellite.clone().filter(|_| !devices.server_only);
            if paired.is_some() || (policy.autoplay && !root()?.join("handed-over.json").exists()) {
                startup = Some(thread::spawn(move || {
                    let result = match paired {
                        Some(pair) => super::satellite::run(pair),
                        None => LocalShow::test_start(),
                    };
                    if let Err(e) = result {
                        let _ = write("startup-error.json", &e.to_string());
                    }
                }));
            }
        }
        let mut updated = Instant::now();
        loop {
            if updated.elapsed() >= Duration::from_millis(300) {
                devices = Self::load()?;
                updated = Instant::now();
            }
            if !devices.enabled {
                if login && (busy()? || startup.as_ref().is_some_and(|job| !job.is_finished())) {
                    listener = None;
                    thread::sleep(Duration::from_millis(500));
                    continue;
                }
                return Ok(());
            }
            let address = devices.listen.trim().parse::<SocketAddr>();
            if listener.as_ref().is_some_and(|l: &TcpListener| {
                l.local_addr().ok() != address.as_ref().ok().copied()
            }) {
                listener = None;
            }
            let result = (|| -> io::Result<SocketAddr> {
                let addr = address.map_err(io::Error::other)?;
                if addr.port() == 0 {
                    return Err(io::ErrorKind::InvalidInput.into());
                }
                if listener.is_none() {
                    let socket = TcpListener::bind(addr)?;
                    socket.set_nonblocking(true)?;
                    listener = Some(socket);
                }
                let socket = listener.as_ref().unwrap();
                workers.retain(|w| !w.is_finished());
                while workers.len() < 16 {
                    match socket.accept() {
                        Ok((stream, _)) => workers.push(thread::spawn(move || {
                            let _ = Peer::serve(stream, Self::secret, Self::handle);
                        })),
                        Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                        Err(e) => return Err(e),
                    }
                }
                Ok(addr)
            })();
            let status = match result {
                Ok(addr) => {
                    let mut status = format!("{} · {addr}", tr("Listening"));
                    if let Err(e) = beacon.poll(devices.discoverable, addr) {
                        status.push_str(&format!(" · UDP · {e}"));
                    }
                    status
                }
                Err(e) => format!("{} · {e}", tr("Service unavailable")),
            };
            if last != status {
                write("host-status.json", &status)?;
                last = status;
            }
            thread::sleep(Duration::from_millis(8));
        }
    }
}
