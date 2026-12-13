use super::running::Running;
use super::*;

pub fn serve(id: &str) -> io::Result<()> {
    valid_id(id)?;
    let guard = lock()?;
    let result = guard
        .try_lock()
        .map_err(|_| {
            io::Error::other(tr(
                "A live session already exists. Reconnect to control it.",
            ))
        })
        .and_then(|_| {
            let current = root()?.join("current.json");
            let _ = fs::remove_file(&current);
            let _ = fs::remove_file(root()?.join("route.json"));
            let result = run(id);
            let _ = fs::remove_file(current);
            result
        });
    if let Err(e) = &result {
        write(&format!("{id}/error.json"), &e.to_string())?;
    }
    result
}
fn run(id: &str) -> io::Result<()> {
    Devices::load()?.ensure_host()?;
    let dir = root()?.join(id);
    let stop = dir.join("stop.json");
    let request = dir.join("request.json");
    let plan: Deployment =
        settings::read(&request)?.ok_or_else(|| io::Error::other(tr("No deployed show")))?;
    fs::remove_file(request)?;
    if stop.exists() {
        return Ok(());
    }
    let (name, mut show, audio, source) = plan.prepare(id)?;
    let policy = read::<Policy>(&format!("startup-{id}.json"))?.unwrap_or_default();
    if policy.looping
        && let Some(program) = &mut show.timeline.program
    {
        std::sync::Arc::make_mut(program).timeline_settings.looping = true;
    }
    let last = show.timeline.last_frame();
    let looping = show
        .timeline
        .program
        .as_ref()
        .and_then(|p| p.timeline_settings.loop_range(last.saturating_add(1)));
    if stop.exists() {
        return Ok(());
    }
    let mut running = Running::start(id, name, show, audio)?;
    running.wait = policy.wait;
    if policy.resume
        && let Some((saved, frame, at, playing)) =
            read::<(String, u64, i64, bool)>("position.json")?
        && saved == source
        && frame < last
    {
        let elapsed = if policy.clock && playing {
            chrono::Utc::now()
                .timestamp_millis()
                .saturating_sub(at)
                .max(0) as u64
        } else {
            0
        };
        running.seek = Some(super::policy::position(
            frame,
            elapsed,
            running.info.rate,
            last,
            looping,
        ));
        running.play_after_seek = true;
    }
    if let Some((frame, playing)) = read::<(u64, bool)>(&format!("handover-{id}.json"))? {
        running.seek = Some(frame.min(last));
        running.play_after_seek = playing;
        running.wait = !playing;
    }
    if policy.black {
        LocalShow::set_blackout(true)?
    }
    write("current.json", &running.info)?;
    if !ready(&mut running, &stop, None)? {
        return Ok(());
    }
    commit(&source)?;
    let _ = fs::remove_file(root()?.join("handed-over.json"));
    let mut checkpoint = Instant::now();
    loop {
        let dir = root()?.join(&running.info.deployment);
        let stop = dir.join("stop.json");
        if stop.exists() {
            checkpoint_position(&running);
            if !Devices::load()?.runners().is_empty() {
                thread::sleep(Duration::from_millis(400));
            }
            return Ok(());
        }
        if let Err(e) = running.guard() {
            write(
                &format!("{}/error.json", running.info.deployment),
                &e.to_string(),
            )?;
            return Err(e);
        }
        if checkpoint.elapsed() >= Duration::from_secs(2) {
            checkpoint = Instant::now();
            if let Err(e) = Schedule::tick(&running.info, chrono::Utc::now()) {
                let _ = settings::write(&dir.join("switch-error.json"), &e.to_string());
            }
            checkpoint_position(&running);
        }
        let next = dir.join("next.json");
        if next.exists() {
            let result = switch(&mut running, &stop, &next);
            let _ = fs::remove_file(root()?.join("route.json"));
            match result {
                Ok(Some(candidate)) => running = candidate,
                Ok(None) => return Ok(()),
                Err(e) => {
                    let _ = settings::write(&dir.join("switch-error.json"), &e.to_string());
                }
            }
            let _ = fs::remove_file(next);
        }
        thread::sleep(Duration::from_millis(100));
    }
}
fn commit(source: &str) -> io::Result<()> {
    if let Some(previous) = read::<String>("active.json")? {
        if previous == source {
            return Ok(());
        }
        write("previous.json", &previous)?;
    }
    write("active.json", source)
}
fn switch(
    old: &mut Running,
    stop: &std::path::Path,
    next: &std::path::Path,
) -> io::Result<Option<Running>> {
    let (plan, boundary): (Deployment, bool) =
        settings::read(next)?.ok_or_else(|| io::Error::other(tr("No deployed show")))?;
    let id = uuid::Uuid::new_v4().to_string();
    fs::create_dir(root()?.join(&id))?;
    let (name, show, audio, source) = plan.prepare(&id)?;
    if stop.exists() {
        return Ok(None);
    }
    if stop.with_file_name("cancel.json").exists() {
        return Err(io::Error::other(tr("Deployment cancelled")));
    }
    let mut candidate = Running::start(&id, name, show, audio)?;
    if !ready(&mut candidate, stop, Some((old, boundary)))? {
        return Ok(None);
    }
    if stop.exists() {
        return Ok(None);
    }
    write("current.json", &candidate.info)?;
    if let Err(e) = commit(&source) {
        write("current.json", &old.info)?;
        return Err(e);
    }
    Ok(Some(candidate))
}
fn ready(
    running: &mut Running,
    stop: &std::path::Path,
    mut previous: Option<(&mut Running, bool)>,
) -> io::Result<bool> {
    use venom::playback::PlaybackState;
    let mut deadline = Instant::now() + Duration::from_secs(120);
    let mut last = None;
    let cancel = stop.with_file_name("cancel.json");
    while !stop.exists() {
        if cancel.exists() {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                tr("Deployment cancelled"),
            ));
        }
        running.guard()?;
        if let Some((old, boundary)) = previous.as_mut() {
            old.guard()?;
            if let Response::Status { nodes, .. } = running.info.send(&Request::Status)? {
                let local = nodes
                    .iter()
                    .find(|n| n.id == crate::output_routing::LOCAL_RUNNER_ID);
                if let Some(e) =
                    local.and_then(|n| n.asset_error.as_ref().or(n.output_error.as_ref()))
                {
                    return Err(io::Error::other(e.clone()));
                }
                if local.is_none_or(|n| n.ready)
                    && let Response::Status {
                        playback,
                        accepted_sequence,
                        nodes,
                        ..
                    } = old.info.send(&Request::Status)?
                {
                    if nodes.iter().any(|n| !n.optional && !n.ready) {
                        return Err(io::Error::other(tr("Runner offline")));
                    }
                    let wrapped = last.is_some_and(|(seq, frame)| {
                        seq == accepted_sequence && playback.frame < frame
                    });
                    last = Some((accepted_sequence, playback.frame));
                    deadline = Instant::now() + Duration::from_secs(120);
                    if !*boundary || playback.state != PlaybackState::Playing || wrapped {
                        write("route.json", &running.info)?;
                        previous = None;
                    }
                }
            }
        }
        if previous.is_none() && running.play_when_ready()? {
            return Ok(true);
        }
        if Instant::now() >= deadline {
            return Err(io::Error::other(tr("Local playback startup timed out")));
        }
        thread::sleep(Duration::from_millis(100));
    }
    Ok(false)
}
fn checkpoint_position(running: &Running) {
    if let Ok(Response::Status { playback, .. }) = running.info.send(&Request::Status)
        && let Ok(Some(source)) = read::<String>("active.json")
    {
        let _ = write(
            "position.json",
            &(
                source,
                playback.frame,
                chrono::Utc::now().timestamp_millis(),
                playback.state == venom::playback::PlaybackState::Playing,
            ),
        );
    }
}
