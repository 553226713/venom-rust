use super::*;
mod discovery;
mod host;
mod satellite;
mod transfer;
mod venues;
use eframe::egui;
use std::{
    collections::BTreeMap,
    io::{Read, Seek},
    net::TcpListener,
};
use venom::protocol::Peer;

#[derive(Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Devices {
    #[serde(default)]
    pub server_only: bool,
    #[serde(default)]
    discoverable: bool,
    #[serde(default)]
    venues: BTreeMap<String, (String, String)>,
    #[serde(default)]
    venue: String,
    #[serde(default)]
    publishers: std::collections::BTreeSet<String>,
    #[serde(default)]
    satellite: Option<(String, String)>,
    pub enabled: bool,
    listen: String,
    #[serde(default)]
    access: BTreeMap<String, bool>,
    peers: BTreeMap<String, (String, String, bool)>,
    address: String,
    code: String,
}
impl Devices {
    pub fn has_target(&self) -> bool {
        !self.address.trim().is_empty() && !self.code.trim().is_empty()
    }
    pub fn web_link(&self) -> io::Result<String> {
        super::web::open(
            self.address.trim().parse().map_err(io::Error::other)?,
            self.code.trim().to_owned(),
        )
    }
    pub fn load() -> io::Result<Self> {
        Ok(read("devices.json")?.unwrap_or_default())
    }
    pub fn runners(&self) -> Vec<(String, bool)> {
        self.peers
            .iter()
            .filter(|(id, _)| self.enabled && !self.access.contains_key(*id))
            .map(|(id, (_, _, required))| (id.clone(), *required))
            .collect()
    }
    pub fn draw(ui: &mut egui::Ui) -> io::Result<()> {
        let original = Self::load()?;
        let mut devices = original.clone();
        ui.heading(tr("Devices"));
        ui.label(format!(
            "{} · Venom {}",
            tr("This computer"),
            env!("CARGO_PKG_VERSION")
        ));
        ui.checkbox(&mut devices.enabled, tr("Run background network service"));
        if devices.enabled {
            if devices.listen.is_empty() {
                devices.listen = "127.0.0.1:7321".into()
            }
            ui.label(tr(
                "Listen address · use this computer’s LAN IP for other computers",
            ));
            ui.text_edit_singleline(&mut devices.listen);
            ui.checkbox(
                &mut devices.server_only,
                tr("Director only · no local Runner"),
            );
            ui.checkbox(&mut devices.discoverable, tr("Announce on LAN"));
            devices.host_status(ui)?;
            if ui.button(tr("Pair a Runner")).clicked() {
                let key = format!(
                    "{}{}",
                    uuid::Uuid::new_v4().simple(),
                    uuid::Uuid::new_v4().simple()
                );
                devices.peers.insert(
                    uuid::Uuid::new_v4().to_string(),
                    ("Runner".to_owned(), key, false),
                );
            }
            devices.peers.retain(|id, (name, secret, required)| {
                ui.text_edit_singleline(name);
                let mut role = devices.access.get(id).copied();
                ui.horizontal_wrapped(|ui| {
                    ui.radio_value(&mut role, None, tr("Runner"));
                    ui.radio_value(&mut role, Some(false), tr("Viewer"));
                    ui.radio_value(&mut role, Some(true), tr("Operator"));
                });
                if let Some(control) = role {
                    devices.access.insert(id.clone(), control);
                    if control {
                        let mut publisher = devices.publishers.contains(id);
                        ui.checkbox(&mut publisher, tr("Allow remote deployment"));
                        if publisher {
                            devices.publishers.insert(id.clone());
                        } else {
                            devices.publishers.remove(id);
                        }
                    }
                } else {
                    devices.access.remove(id);
                }

                if role != Some(true) {
                    devices.publishers.remove(id);
                }
                ui.horizontal_wrapped(|ui| {
                    if role.is_none() {
                        ui.checkbox(required, tr("Required"));
                    }
                    if ui.button(tr("Copy pairing code")).clicked() {
                        ui.ctx().copy_text(format!("{id}.{secret}"))
                    }
                    if ui.button(tr("Revoke")).clicked() {
                        devices.publishers.remove(id);
                        devices.access.remove(id);
                        false
                    } else {
                        true
                    }
                })
                .inner
            });
        }
        ui.separator();
        ui.label(tr("Connect this computer as a Runner"));
        ui.label(tr("Director address"));
        ui.text_edit_singleline(&mut devices.address);
        ui.label(tr("Pairing code"));
        ui.add(egui::TextEdit::singleline(&mut devices.code).password(true));
        devices.venue_panel(ui)?;
        if let Some((addr, _)) = &devices.satellite {
            ui.label(format!("{} · {addr}", tr("Paired Runner at login")));
            if ui.button(tr("Disable paired startup")).clicked() {
                devices.satellite = None;
            }
        } else if !devices.server_only && ui.button(tr("Use this pairing at login")).clicked() {
            devices.runner_command()?;
            devices.satellite = Some((devices.address.clone(), devices.code.clone()));
        }
        if !devices.enabled {
            devices.server_only = false;
        }
        if devices != original {
            let _file = lock()?;
            write("devices.json", &devices)?;
            if devices.enabled && !original.enabled {
                devices.ensure_host()?;
            }
        }
        if ui.button(tr("Open remote Web control")).clicked() {
            let address = devices
                .address
                .trim()
                .parse::<SocketAddr>()
                .map_err(io::Error::other)?;
            let link = super::web::open(address, devices.code.trim().to_owned())?;
            ui.ctx().open_url(egui::OpenUrl::new_tab(link));
        }
        if ui.button(tr("Open paired Runner")).clicked() {
            let mut child = devices.runner_command()?.spawn()?;
            thread::spawn(move || {
                let _ = child.wait();
            });
        }
        Ok(())
    }
    fn runner_command(&self) -> io::Result<Command> {
        let address = self
            .address
            .trim()
            .parse::<SocketAddr>()
            .map_err(io::Error::other)?;
        let code = self.code.trim();
        let (id, key) = code
            .split_once('.')
            .ok_or_else(|| io::Error::other(tr("Invalid pairing code")))?;
        valid_id(id)?;
        if key.len() != 64 || !key.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(io::Error::other(tr("Invalid pairing code")));
        }
        let exe = std::env::current_exe()?
            .with_file_name(format!("venom-runner{}", std::env::consts::EXE_SUFFIX));
        let mut cmd = Command::new(exe);
        cmd.arg(id)
            .arg(address.to_string())
            .arg(root()?.join("peers").join(id))
            .arg("--open-saved-outputs")
            .env("VENOM_PAIR", code);
        Ok(cmd)
    }
    fn secret(id: &str) -> io::Result<String> {
        let devices = Self::load()?;
        devices
            .peers
            .get(id)
            .filter(|_| devices.enabled)
            .map(|(_, secret, _)| secret.clone())
            .ok_or_else(|| io::Error::new(io::ErrorKind::PermissionDenied, "Unpaired"))
    }
    fn handle(id: &str, bytes: &[u8]) -> io::Result<Vec<u8>> {
        let devices = Self::load()?;
        if !devices.enabled || !devices.peers.contains_key(id) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        if let Some(request) = bytes.strip_prefix(b"manage:") {
            if !devices.access.contains_key(id) {
                return Ok(serde_json::to_vec(&Result::<String, _>::Err(tr(
                    "Remote deployment is not authorized",
                )))?);
            }
            return Ok(serde_json::to_vec(
                &transfer::handle(id, request).map_err(|e| e.to_string()),
            )?);
        }
        let show = LocalShow::connect()?.ok_or_else(|| io::Error::other(tr("No running show")))?;
        if let Some(control) = devices.access.get(id) {
            return super::web::relay(&show, id, *control, bytes);
        }
        let route = read::<LocalShow>("route.json")?;
        let switching = route.as_ref().is_some_and(|s| s.session != show.session);
        let show = route.unwrap_or(show);
        if let Some(data) = bytes.strip_prefix(b"asset:") {
            let (filename, offset): (String, u64) = serde_json::from_slice(data)?;
            if !show.files.contains(&filename) {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "Unknown object",
                ));
            }
            let mut file = fs::File::open(root()?.join("cache").join(&filename))?;
            let len = file.metadata()?.len();
            if offset > len {
                return Ok(len.to_be_bytes().to_vec());
            }
            file.seek(io::SeekFrom::Start(offset))?;
            let mut result = len.to_be_bytes().to_vec();
            file.take(1024 * 1024).read_to_end(&mut result)?;
            return Ok(result);
        }
        let Request::Poll(mut report) = serde_json::from_slice(bytes)? else {
            return Err(io::Error::other("Runner access only"));
        };
        if report.outputs.is_empty() {
            report.prepared_revision = None;
        }
        if report.id != id {
            return Err(io::Error::other("Wrong device"));
        }
        let black =
            LocalShow::blackout() || root()?.join(&show.deployment).join("stop.json").exists();
        Ok(serde_json::to_vec(&(
            black,
            switching,
            show.overrides(),
            show.send(&Request::Poll(report))?,
        ))?)
    }
}
