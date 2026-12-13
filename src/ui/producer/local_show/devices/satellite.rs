use super::*;

/// Pin the login connection independently of the operator's selected venue.
pub(super) fn run(pair: (String, String)) -> io::Result<()> {
    let device = Devices {
        address: pair.0.clone(),
        code: pair.1.clone(),
        ..Default::default()
    };
    let mut command = device.runner_command()?;
    let heartbeat = root()?.join("paired-heartbeat");
    command
        .arg("--hide-dashboard")
        .env("VENOM_HEARTBEAT", &heartbeat)
        .stderr(fs::File::create(root()?.join("paired-runner.log"))?);
    let mut failures = 0;
    loop {
        let mut child = command.spawn()?;
        let since = Instant::now();
        loop {
            thread::sleep(Duration::from_secs(1));
            if child.try_wait()?.is_some() {
                break;
            }
            let enabled = Devices::load()
                .is_ok_and(|d| d.satellite.as_ref() == Some(&pair) && !d.server_only);
            let stalled = super::super::running::stalled(since, &heartbeat);
            if !enabled || stalled {
                child.kill()?;
                child.wait()?;
                if !enabled {
                    return Ok(());
                }
                break;
            }
        }
        if since.elapsed() > Duration::from_secs(60) {
            failures = 0;
        }
        if failures >= 3 || Policy::load()?.maintenance {
            return Err(io::Error::other(tr("Runner offline")));
        }
        thread::sleep(Duration::from_secs(1 << failures));
        failures += 1;
    }
}
