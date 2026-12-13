use super::*;
use crate::output_routing::LOCAL_RUNNER_ID;
use std::process::Child;
use venom::{
    director::LocalDirector, model::Show, playback::PlaybackCommand, protocol::CommandRequest,
};

pub(super) struct Running {
    _director: LocalDirector,
    pub wait: bool,
    pub play_after_seek: bool,
    pub seek: Option<u64>,
    child: Option<Child>,
    heartbeat: PathBuf,
    command: Command,
    retries: u32,
    since: Instant,
    pub info: LocalShow,
    log: PathBuf,
}
impl Running {
    pub fn start(id: &str, name: String, show: Show, audio: bool) -> io::Result<Self> {
        let program = show
            .timeline
            .program
            .as_ref()
            .ok_or_else(|| io::Error::other(tr("No deployed show")))?;
        let looping = program.timeline_settings.looping;
        let sections = program
            .timeline_settings
            .sections
            .iter()
            .take_while(|s| s.start_frame <= show.timeline.last_frame())
            .cloned()
            .collect();
        let last_frame = show.timeline.last_frame();
        let mut cues = vec![];
        for layer in &program.layers {
            for cue in &layer.cues {
                let title = show
                    .asset_manifest
                    .as_ref()
                    .and_then(|m| {
                        m.assets
                            .iter()
                            .find(|a| Some(&a.asset_id) == cue.asset_id.as_ref())
                    })
                    .map(|a| a.name.as_str())
                    .unwrap_or_else(|| tr("Test pattern"));
                cues.push((
                    cue.start_frame,
                    cue.end_frame(),
                    format!("{} · {title}", layer.name),
                ));
            }
        }
        cues.sort();
        write(&format!("{id}/cues.json"), &cues)?;
        let outputs = program
            .stage
            .outputs
            .iter()
            .map(|o| o.display_name().to_owned())
            .collect();
        let sources = program
            .stage
            .outputs
            .iter()
            .map(|o| {
                (
                    o.id.clone(),
                    o.projector.as_ref().is_some_and(|p| p.enabled),
                    o.test_pattern.is_some(),
                )
            })
            .collect();
        let rate = show.timeline.frame_rate;
        let key = uuid::Uuid::new_v4().to_string();
        let files = show
            .asset_manifest
            .iter()
            .flat_map(|m| &m.assets)
            .filter_map(|a| {
                let (hash, ext) = (a.content.content_id()?, a.content.extension()?);
                (hash.len() == 64
                    && hash.bytes().all(|b| b.is_ascii_hexdigit())
                    && ext.bytes().all(|b| b.is_ascii_alphanumeric()))
                .then(|| format!("{hash}.{ext}"))
            })
            .collect();
        let devices = Devices::load()?;
        let local = !devices.server_only;
        let director = LocalDirector::group(
            show,
            local.then_some(LOCAL_RUNNER_ID),
            key.clone(),
            devices.runners(),
        )?;
        let address = director.address();
        let Response::Status {
            session, revision, ..
        } = exchange_with_key(address, &Request::Status, Some(&key))?
        else {
            return Err(io::Error::other(tr("Unexpected Director response")));
        };
        let exe = std::env::current_exe()?
            .with_file_name(format!("venom-runner{}", std::env::consts::EXE_SUFFIX));
        if local && !exe.is_file() {
            return Err(io::Error::other(venom::localization::message(
                "Runner is missing at {path}",
                &[("path", &exe.display())],
            )));
        }
        let log = root()?.join(id).join("runner.log");
        let heartbeat = root()?.join(id).join("heartbeat");
        let mut command = Command::new(exe);
        command
            .env("VENOM_BLACKOUT_FILE", root()?.join("blackout"))
            .env("VENOM_PROGRAM_FILE", root()?.join(id).join("program.json"))
            .env("VENOM_HEARTBEAT", &heartbeat)
            .env("VENOM_LOCAL_KEY", &key)
            .arg(LOCAL_RUNNER_ID)
            .arg(address.to_string())
            .arg(root()?.join("cache"))
            .args(["--open-saved-outputs", "--hide-dashboard"])
            .stderr(fs::File::create(&log)?);
        if audio {
            command.arg("--audio");
        }
        let child = local.then(|| command.spawn()).transpose()?;
        Ok(Self {
            _director: director,
            wait: false,
            play_after_seek: false,
            seek: None,
            child,
            heartbeat,
            command,
            retries: 0,
            since: Instant::now(),
            log,
            info: LocalShow {
                looping,
                last_frame,
                sources,
                files,
                key,
                address,
                session,
                revision,
                name,
                rate,
                outputs,
                sections,
                deployment: id.to_owned(),
            },
        })
    }
    pub fn guard(&mut self) -> io::Result<()> {
        if let Err(error) = self.check() {
            let dir = root()?.join(&self.info.deployment);
            if self.since.elapsed() > Duration::from_secs(60) {
                self.retries = 0
            }
            settings::write(&dir.join("exit.json"), &error.to_string())?;
            if self.retries >= 3 || Policy::load()?.maintenance {
                return Err(error);
            }
            for _ in 0..(10 << self.retries) {
                if dir.join("stop.json").exists() {
                    return Ok(());
                }
                thread::sleep(Duration::from_millis(100));
            }
            self.retries += 1;
            self.child = Some(self.command.spawn()?);
            self.since = Instant::now();
        }
        Ok(())
    }
    pub fn check(&mut self) -> io::Result<()> {
        let Some(child) = self.child.as_mut() else {
            return Ok(());
        };
        if let Some(exit) = child.try_wait()? {
            let log = fs::read_to_string(&self.log).unwrap_or_default();
            return Err(io::Error::other(format!(
                "{} · {}",
                venom::localization::message("Runner closed ({exit})", &[("exit", &exit)]),
                log.lines().last().unwrap_or("")
            )));
        }
        if stalled(self.since, &self.heartbeat) {
            child.kill()?;
            child.wait()?;
            return Err(io::Error::other(tr("Runner interface stopped responding")));
        }
        Ok(())
    }
    pub fn play_when_ready(&mut self) -> io::Result<bool> {
        let Response::Status {
            nodes,
            session,
            revision,
            accepted_sequence,
            pending_at,
            ..
        } = self.info.send(&Request::Status)?
        else {
            return Ok(false);
        };
        if let Some(e) = nodes
            .iter()
            .filter(|n| !n.optional)
            .find_map(|n| n.asset_error.as_ref().or(n.output_error.as_ref()))
        {
            return Err(io::Error::other(e.clone()));
        }
        if nodes.is_empty()
            || nodes.iter().any(|n| !n.optional && (!n.online || !n.ready))
            || pending_at.is_some()
        {
            return Ok(false);
        }
        let seek = self.seek.take();
        if self.wait && seek.is_none() && accepted_sequence == 0 {
            return Ok(true);
        }
        if accepted_sequence == 0 || (accepted_sequence == 1 && self.play_after_seek && !self.wait)
        {
            self.info.send(&Request::Command(CommandRequest {
                session,
                revision,
                sequence: accepted_sequence + 1,
                command: seek.map_or(PlaybackCommand::Play, PlaybackCommand::Seek),
            }))?;
            return Ok(false);
        }
        Ok(accepted_sequence > 0
            && nodes
                .iter()
                .all(|n| n.optional || n.applied_sequence == Some(accepted_sequence)))
    }
}
impl Drop for Running {
    fn drop(&mut self) {
        if let Some(child) = &mut self.child {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

pub(super) fn stalled(since: Instant, path: &std::path::Path) -> bool {
    let limit = Duration::from_secs(30);
    since.elapsed() > limit
        && !path
            .metadata()
            .and_then(|m| m.modified())
            .is_ok_and(|t| t.elapsed().is_ok_and(|age| age < limit))
}
