use super::*;
use eframe::egui;

#[derive(Default, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Policy {
    pub autoplay: bool,
    pub clock: bool,
    pub previous: bool,
    pub wait: bool,
    pub black: bool,
    pub looping: bool,
    pub maintenance: bool,
    pub resume: bool,
}
impl Policy {
    pub fn load() -> io::Result<Self> {
        Ok(read("policy.json")?.unwrap_or_default())
    }
    pub fn draw(ui: &mut egui::Ui) -> io::Result<()> {
        let original = Self::load()?;
        let mut policy = original;
        ui.heading(tr("Startup and operation"));
        ui.checkbox(
            &mut policy.autoplay,
            tr("Automatically play the deployed show at startup"),
        );
        ui.label(tr(
            "Outputs start at graphical login. Director-only mode uses the system startup task.",
        ));
        #[cfg(any(target_os = "linux", windows))]
        {
            let mut feedback =
                ui.data(|d| d.get_temp::<String>(egui::Id::unique("startup-registration")));
            for (on, label) in [
                (true, tr("Register startup service")),
                (false, tr("Remove startup service")),
            ] {
                if ui.button(label).clicked() {
                    feedback = Some(match super::startup::register(on) {
                        Ok(()) => format!("{label} · {}", tr("Ready")),
                        Err(e) => e.to_string(),
                    });
                    ui.data_mut(|d| {
                        d.insert_temp(
                            egui::Id::unique("startup-registration"),
                            feedback.clone().unwrap(),
                        )
                    });
                }
            }
            #[cfg(target_os = "linux")]
            if Devices::load()?.server_only {
                ui.label(tr("Linux requires user lingering for startup before login. This affects all services of this user."));
                if ui.button(tr("Enable lingering for this user")).clicked() {
                    feedback = Some(match super::startup::enable_linger() {
                        Ok(()) => tr("Ready").to_owned(),
                        Err(e) => e.to_string(),
                    });
                    ui.data_mut(|d| {
                        d.insert_temp(
                            egui::Id::unique("startup-registration"),
                            feedback.clone().unwrap(),
                        )
                    });
                }
            }
            if let Some(message) = feedback {
                ui.label(message);
            }
        }
        if let Some(error) = read::<String>("startup-error.json")? {
            ui.colored_label(egui::Color32::LIGHT_RED, error);
        }
        ui.checkbox(
            &mut policy.previous,
            tr("Load previous deployment instead of active"),
        );
        ui.checkbox(&mut policy.wait, tr("Load and wait for Play"));
        ui.checkbox(&mut policy.black, tr("Start with black output"));
        ui.checkbox(&mut policy.looping, tr("Force looping"));
        ui.checkbox(&mut policy.resume, tr("Resume last position"));
        ui.add_enabled_ui(policy.resume, |ui| {
            ui.checkbox(
                &mut policy.clock,
                tr("Advance by elapsed time while offline"),
            );
        });
        ui.separator();
        ui.checkbox(
            &mut policy.maintenance,
            tr("Maintenance · disable automatic restart"),
        );
        if policy != original {
            write("policy.json", &policy)?
        }
        if ui
            .add_enabled(
                !policy.maintenance && !busy()? && LocalShow::has_saved(),
                egui::Button::new(tr("Test startup")),
            )
            .clicked()
        {
            Command::new(std::env::current_exe()?)
                .arg("--run-deployed")
                .spawn()
                .map(|mut child| {
                    thread::spawn(move || {
                        let _ = child.wait();
                    })
                })?;
        }
        Ok(())
    }
}

pub(super) fn position(
    frame: u64,
    elapsed_ms: u64,
    rate: FrameRate,
    last: u64,
    looping: Option<venom::model::FrameRange>,
) -> u64 {
    let delta = u128::from(elapsed_ms) * u128::from(rate.numerator().get())
        / (1000 * u128::from(rate.denominator().get()));
    let next = u128::from(frame) + delta;
    if let Some(range) = looping
        && next >= u128::from(range.end)
        && range.end > range.start
    {
        return range.start
            + ((next - u128::from(range.start)) % u128::from(range.end - range.start)) as u64;
    }
    next.min(u128::from(last)) as u64
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recovery_uses_fractional_fps_and_preserves_work_area() {
        let rate = FrameRate::new(30000.try_into().unwrap(), 1001.try_into().unwrap());
        let range = venom::model::FrameRange { start: 20, end: 70 };
        assert_eq!(position(50, 1001, rate, 100, Some(range)), 30);
        assert_eq!(position(50, 1000, rate, 100, None), 79);
        assert_eq!(position(50, 0, rate, 100, None), 50);
    }
}
