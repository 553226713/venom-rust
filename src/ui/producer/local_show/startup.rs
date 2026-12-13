use super::*;

fn run(command: &mut Command) -> io::Result<()> {
    let result = command.output()?;
    if result.status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "{} · {}",
            result.status,
            String::from_utf8_lossy(&result.stderr)
        )))
    }
}

#[cfg(target_os = "linux")]
fn unit(exe: &std::path::Path, headless: bool) -> io::Result<String> {
    let path = exe
        .to_str()
        .filter(|s| !s.chars().any(char::is_control))
        .ok_or(io::ErrorKind::InvalidInput)?;
    let path = path
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('%', "%%")
        .replace('$', "$$");
    let target = if headless {
        "default.target"
    } else {
        "graphical-session.target"
    };
    Ok(format!(
        r#"[Unit]
Description=Venom playback host
PartOf={target}

[Service]
Type=simple
ExecStart="{path}" --login
Restart=on-failure
RestartSec=5

[Install]
WantedBy={target}
"#
    ))
}

#[cfg(target_os = "linux")]
pub(super) fn register(enable: bool) -> io::Result<()> {
    let path = settings::file("")?
        .parent()
        .unwrap()
        .join("systemd/user/venom-host.service");
    let systemctl = |args: &[&str]| run(Command::new("systemctl").arg("--user").args(args));
    if enable {
        let headless = Devices::load()?.server_only;
        let content = unit(&std::env::current_exe()?, headless)?;
        fs::create_dir_all(path.parent().unwrap())?;
        if path.exists() {
            systemctl(&["disable", "venom-host.service"])?;
        }
        fs::write(&path, content)?;
        systemctl(&["daemon-reload"])?;
        systemctl(&["enable", "venom-host.service"])?;
    } else if path.exists() {
        systemctl(&["disable", "venom-host.service"])?;
        fs::remove_file(path)?;
        systemctl(&["daemon-reload"])?;
    }
    Ok(())
}

#[cfg(target_os = "linux")]
pub(super) fn enable_linger() -> io::Result<()> {
    run(Command::new("loginctl").arg("enable-linger"))
}

#[cfg(windows)]
pub(super) fn register(enable: bool) -> io::Result<()> {
    let script = if enable {
        r#"
$ErrorActionPreference='Stop'
$user=[Security.Principal.WindowsIdentity]::GetCurrent().Name
$action=New-ScheduledTaskAction -Execute $env:VENOM_EXE -Argument '--login'
if ($env:VENOM_HEADLESS -eq 'true') {
    $trigger=New-ScheduledTaskTrigger -AtStartup
    $principal=New-ScheduledTaskPrincipal -UserId $user -LogonType S4U
} else {
    $trigger=New-ScheduledTaskTrigger -AtLogOn -User $user
    $principal=New-ScheduledTaskPrincipal -UserId $user -LogonType Interactive
}
$settings=New-ScheduledTaskSettingsSet -ExecutionTimeLimit ([TimeSpan]::Zero) -RestartCount 3 -RestartInterval (New-TimeSpan -Minutes 1) -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries
Register-ScheduledTask -TaskName 'Venom Host' -Action $action -Trigger $trigger -Principal $principal -Settings $settings -Force
"#
    } else {
        r#"$ErrorActionPreference='Stop'; Unregister-ScheduledTask -TaskName 'Venom Host' -Confirm:$false"#
    };
    run(Command::new("powershell.exe")
        .env("VENOM_EXE", std::env::current_exe()?)
        .env("VENOM_HEADLESS", Devices::load()?.server_only.to_string())
        .args(["-NoProfile", "-NonInteractive", "-Command", script]))
}

#[cfg(all(test, target_os = "linux"))]
#[test]
fn escaped_unit_keeps_graphical_and_server_sessions_separate() {
    let path = std::path::Path::new("/tmp/test %u $var/venom");
    assert!(
        unit(path, true)
            .unwrap()
            .contains("WantedBy=default.target")
    );
    let gui = unit(path, false).unwrap();
    assert!(gui.contains("WantedBy=graphical-session.target"));
    assert!(gui.contains(r#"ExecStart="/tmp/test %%u $$var/venom" --login"#));
}
