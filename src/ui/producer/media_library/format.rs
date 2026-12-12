use std::time::Duration;

use venom::model::FrameRate;

pub fn bytes(value: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = value as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} {}", value as u64, UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

pub fn duration(value: Duration) -> String {
    let seconds = value.as_secs();
    let minutes = seconds / 60;
    let seconds = seconds % 60;
    if minutes >= 60 {
        format!("{}:{:02}:{:02}", minutes / 60, minutes % 60, seconds)
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

pub fn frame_rate(value: FrameRate) -> String {
    if value.denominator().get() == 1 {
        format!("{} fps", value.numerator().get())
    } else {
        format!(
            "{}/{} fps",
            value.numerator().get(),
            value.denominator().get()
        )
    }
}
