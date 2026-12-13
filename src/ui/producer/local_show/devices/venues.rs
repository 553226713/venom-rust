use super::*;
use std::sync::Mutex;

type VenueJob = thread::JoinHandle<io::Result<(String, Vec<SocketAddr>)>>;

#[derive(Default)]
struct Panel {
    worker: Option<VenueJob>,
    found: Vec<SocketAddr>,
    result: String,
    confirm: Option<(String, String, String)>,
}
impl Devices {
    pub(super) fn venue_panel(&mut self, ui: &mut egui::Ui) -> io::Result<()> {
        static PANEL: Mutex<Option<Panel>> = Mutex::new(None);
        let mut guard = PANEL.lock().unwrap();
        let panel = guard.get_or_insert_default();
        if panel.worker.as_ref().is_some_and(|w| w.is_finished()) {
            match panel
                .worker
                .take()
                .unwrap()
                .join()
                .map_err(|_| io::Error::other(tr("Service unavailable")))?
            {
                Ok((message, found)) => {
                    panel.result = message;
                    panel.found = found;
                }
                Err(e) => panel.result = e.to_string(),
            }
        }
        ui.label(tr("Venue"));
        ui.text_edit_singleline(&mut self.venue);
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("Save venue")).clicked() && !self.venue.trim().is_empty() {
                self.venues.insert(
                    self.venue.clone(),
                    (self.address.clone(), self.code.clone()),
                );
            }
            if ui.button(tr("Forget venue")).clicked() {
                self.venues.remove(&self.venue);
                self.code.clear();
                self.address.clear();
            }
        });
        for (name, (address, code)) in &self.venues {
            if ui
                .selectable_label(
                    self.venue == *name && self.address == *address && self.code == *code,
                    format!("{name} · {address}"),
                )
                .clicked()
            {
                self.venue = name.clone();
                self.address = address.clone();
                self.code = code.clone();
            }
        }
        for addr in &panel.found {
            if ui.button(addr.to_string()).clicked() {
                self.address = addr.to_string();
                self.code.clear();
                self.venue.clear();
            }
        }
        if panel.worker.is_some() {
            ui.spinner();
            ui.ctx().request_repaint_after(Duration::from_millis(150));
        } else {
            if !self.venues.is_empty() && ui.button(tr("Refresh all venues")).clicked() {
                let venues = self.venues.clone();
                panel.worker = Some(thread::spawn(move || {
                    let mut results = vec![];
                    for (name, (address, code)) in venues {
                        let device = Devices {
                            address,
                            code,
                            ..Default::default()
                        };
                        let state = device.publish("status").unwrap_or_else(|e| e.to_string());
                        results.push(format!("{name} · {} · {state}", device.address));
                    }
                    Ok((results.join("\n"), vec![]))
                }));
            } else if ui.button(tr("Find LAN devices")).clicked() {
                panel.worker = Some(thread::spawn(|| {
                    let found = discovery::search()?;
                    Ok((format!("{} · {}", tr("Devices"), found.len()), found))
                }));
            } else {
                let target = (self.venue.clone(), self.address.clone(), self.code.clone());
                if panel.confirm.as_ref() != Some(&target) {
                    panel.confirm = None;
                }
                let mode = if ui.button(tr("Check remote status")).clicked() {
                    Some("status")
                } else if ui
                    .button(tr("Publish active show and play remotely"))
                    .clicked()
                {
                    Some("publish")
                } else if panel.confirm.is_some() {
                    ui.label(tr("Stop local playback after verification. If contact is lost, check the target before restarting."));
                    if ui.button(tr("Confirm handover")).clicked() {
                        Some("handover")
                    } else {
                        if ui.button(tr("Cancel")).clicked() {
                            panel.confirm = None;
                        }
                        None
                    }
                } else {
                    if ui.button(tr("Hand over Director…")).clicked() {
                        panel.confirm = Some(target);
                    }
                    None
                };
                if let Some(mode) = mode {
                    let d = self.clone();
                    panel.confirm = None;
                    panel.result = format!(
                        "{} · {} · {}",
                        self.venue,
                        self.address,
                        tr("Preparing deployment…")
                    );
                    panel.worker = Some(thread::spawn(move || {
                        let result = d.publish(mode).unwrap_or_else(|e| e.to_string());
                        Ok((format!("{} · {} · {result}", d.venue, d.address), vec![]))
                    }));
                }
            }
        }
        ui.label(&panel.result);
        Ok(())
    }
}
