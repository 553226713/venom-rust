use super::*;
use chrono::{DateTime, Datelike, FixedOffset, NaiveDate, Utc};
use eframe::egui;
use venom::localization::message;

#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub struct Schedule {
    enabled: bool,
    days: [bool; 7],
    offset: i32,
    holidays: String,
    events: Vec<(u32, String)>,
    until: i64,
}
impl Default for Schedule {
    fn default() -> Self {
        Self {
            enabled: false,
            days: [true; 7],
            offset: chrono::Local::now().offset().local_minus_utc() / 60,
            holidays: String::new(),
            events: vec![(540, "Play".into()), (1080, "Blackout".into())],
            until: 0,
        }
    }
}
impl Schedule {
    fn load() -> io::Result<Self> {
        Ok(read("schedule.json")?.unwrap_or_default())
    }
    fn now(&self, utc: DateTime<Utc>) -> DateTime<FixedOffset> {
        utc.with_timezone(&FixedOffset::east_opt(self.offset.clamp(-720, 840) * 60).unwrap())
    }
    fn holidays(&self) -> io::Result<Vec<NaiveDate>> {
        self.holidays
            .split([',', ' '])
            .filter(|s| !s.is_empty())
            .map(|s| s.parse().map_err(io::Error::other))
            .collect()
    }
    fn next(&self, utc: DateTime<Utc>) -> io::Result<Vec<(i64, String)>> {
        let holidays = self.holidays()?;
        let now = self.now(utc);
        let mut events = vec![];
        for day in 0..=14 {
            let date = now.date_naive() + chrono::Days::new(day);
            if self.days[date.weekday().num_days_from_monday() as usize]
                && !holidays.contains(&date)
            {
                for (minute, action) in &self.events {
                    let Some(t) = date.and_hms_opt(minute / 60, minute % 60, 0) else {
                        return Err(io::Error::other(tr("Invalid time")));
                    };
                    events.push((
                        t.and_local_timezone(*now.offset()).unwrap().timestamp(),
                        action.clone(),
                    ));
                }
            }
        }
        events.sort();
        if events.windows(2).any(|pair| pair[0].0 == pair[1].0) {
            return Err(io::Error::other(tr("Schedule conflict")));
        }
        Ok(events)
    }
    fn due(&self, utc: DateTime<Utc>, last: i64) -> io::Result<Option<(i64, String)>> {
        if utc.timestamp() < self.until {
            return Ok(None);
        }
        Ok(self
            .next(utc)?
            .into_iter()
            .rev()
            .find(|(at, _)| *at <= utc.timestamp() && *at > last))
    }
    pub fn tick(show: &LocalShow, utc: DateTime<Utc>) -> io::Result<()> {
        let schedule = Self::load()?;
        if !schedule.enabled
            || Policy::load()?.maintenance
            || utc.timestamp() < schedule.until
            || show.locked()
            || show.switching()
        {
            return Ok(());
        }
        let last = read::<i64>("executed.json")?.unwrap_or(0);
        let Some((at, action)) = schedule.due(utc, last)? else {
            return Ok(());
        };
        write("executed.json", &at)?;
        match action.as_str() {
            "Blackout" => write("scheduled-black", &true),
            "Play" => {
                let Response::Status {
                    session,
                    revision,
                    accepted_sequence,
                    playback,
                    ..
                } = show.send(&Request::Status)?
                else {
                    return Err(io::Error::other(tr("No running show")));
                };
                if playback.state != venom::playback::PlaybackState::Playing {
                    show.send(&Request::Command(venom::protocol::CommandRequest {
                        session,
                        revision,
                        sequence: accepted_sequence + 1,
                        command: venom::playback::PlaybackCommand::Play,
                    }))?;
                }
                Self::reveal()
            }
            _ => show.queue(Deployment::saved(action)?, false),
        }
    }
    pub fn reveal() -> io::Result<()> {
        let path = root()?.join("scheduled-black");
        if path.exists() {
            fs::remove_file(path)?
        }
        Ok(())
    }
    pub fn draw(ui: &mut egui::Ui) -> io::Result<()> {
        let original = Self::load()?;
        let mut s = original.clone();
        let now = Utc::now();
        ui.checkbox(&mut s.enabled, tr("Enable schedule during live sessions"));
        ui.horizontal_wrapped(|ui| {
            for (day, key) in s
                .days
                .iter_mut()
                .zip(["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"])
            {
                ui.checkbox(day, tr(key));
            }
        });
        ui.horizontal(|ui| {
            ui.label(tr("UTC offset (minutes)"));
            ui.add(egui::DragValue::new(&mut s.offset).range(-720..=840));
        });
        ui.label(tr("Closed dates · YYYY-MM-DD, YYYY-MM-DD"));
        ui.text_edit_singleline(&mut s.holidays);
        let mut choices = vec![
            ("Play".to_owned(), tr("Play").to_owned()),
            ("Blackout".to_owned(), tr("Blackout").to_owned()),
        ];
        for slot in ["active.json", "previous.json"] {
            if let Some(source) = read::<String>(slot)? {
                valid_id(&source)?;
                if let Some((name, show, _)) =
                    read::<(String, venom::model::Show, bool)>(&format!("{source}/show.json"))?
                {
                    choices.push((source, format!("{name} · v{}", show.revision)));
                }
            }
        }
        let label = |key: &str| {
            choices
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, s)| s.clone())
                .unwrap_or_else(|| key.to_owned())
        };
        let mut remove = None;
        for (i, (minute, action)) in s.events.iter_mut().enumerate() {
            ui.horizontal_wrapped(|ui| {
                let (mut h, mut m) = (*minute / 60, *minute % 60);
                ui.add(egui::DragValue::new(&mut h).range(0..=23));
                ui.label(":");
                ui.add(egui::DragValue::new(&mut m).range(0..=59));
                *minute = h * 60 + m;
                egui::ComboBox::from_id_salt(("schedule", i))
                    .selected_text(label(action))
                    .show_ui(ui, |ui| {
                        for (key, name) in &choices {
                            ui.selectable_value(action, key.clone(), name);
                        }
                    });
                if ui.button(tr("Remove")).clicked() {
                    remove = Some(i)
                }
            });
        }
        if let Some(i) = remove {
            s.events.remove(i);
        }
        if ui.button(tr("Add event")).clicked() {
            s.events.push((720, "Play".into()));
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("Take over for one hour")).clicked() {
                s.until = now.timestamp() + 3600;
            }
            if s.until > now.timestamp() && ui.button(tr("Resume schedule")).clicked() {
                s.until = 0;
            }
        });
        let time = |ts| {
            s.now(DateTime::from_timestamp(ts, 0).unwrap_or(now))
                .format("%Y-%m-%d %H:%M")
                .to_string()
        };
        if s.until > now.timestamp() {
            ui.label(message("Manual until {time}", &[("time", &time(s.until))]));
        }
        if s != original {
            write("schedule.json", &s)?
        }
        ui.label(tr("Upcoming events"));
        for (ts, action) in s
            .next(now)?
            .iter()
            .filter(|(t, _)| *t > now.timestamp().max(s.until))
            .take(3)
        {
            ui.label(format!("{} · {}", time(*ts), label(action)));
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn late_tick_catches_up_once_and_respects_override() {
        let mut schedule = Schedule {
            offset: 0,
            ..Default::default()
        };
        let utc = "2026-12-13T19:15:00Z".parse::<DateTime<Utc>>().unwrap();
        let (at, action) = schedule.due(utc, 0).unwrap().unwrap();
        assert_eq!(action, "Blackout");
        assert!(schedule.due(utc, at).unwrap().is_none());
        assert!(
            schedule
                .due(utc - chrono::Duration::hours(4), at)
                .unwrap()
                .is_none()
        );
        schedule.until = utc.timestamp() + 300;
        assert!(schedule.due(utc, 0).unwrap().is_none());
    }
    #[test]
    fn skips_closed_dates_and_weekends_across_midnight() {
        let mut s = Schedule {
            offset: 480,
            days: [true, true, true, true, true, false, false],
            holidays: "2026-12-14".into(),
            ..Default::default()
        };
        let utc = "2026-12-13T15:58:00Z".parse::<DateTime<Utc>>().unwrap();
        let events = s.next(utc).unwrap();
        assert_eq!(
            events[0].0,
            "2026-12-15T01:00:00Z"
                .parse::<DateTime<Utc>>()
                .unwrap()
                .timestamp()
        );
        s.events.push((540, "Blackout".into()));
        assert!(s.next(utc).is_err());
    }
}
