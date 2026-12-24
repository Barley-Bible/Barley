//! Reading reminders: what a reminder says on each coming day.
//!
//! The app hands the next days' reminders to the system (Android's alarm
//! and notification, a systemd timer on Linux), which shows them at the
//! chosen time even with Barley closed. So the text is decided ahead: each
//! followed plan's reading for that day, unless it is already done, and the
//! devotionals installed. Rewritten whenever progress changes.

use crate::plans::{Progress, date};

/// One day's reminder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reminder {
    /// The local day number.
    pub day: i64,
    pub title: String,
    pub body: String,
}

impl Reminder {
    /// The day as `YYYY-MM-DD`, as the system's side compares it.
    pub fn date(&self) -> String {
        let (y, m, d) = date(self.day);
        format!("{y:04}-{m:02}-{d:02}")
    }
}

/// The reminders for `days` days from `today`. A day whose plans' readings
/// are all done already has none; with no plan followed, every day has one
/// (the reader asked to be reminded), naming the devotionals if any.
pub fn reminders(progress: &Progress, devotionals: &[String], today: i64, days: usize) -> Vec<Reminder> {
    let started = progress.started();
    let mut out = Vec::new();
    for day in today..today + days as i64 {
        let mut parts: Vec<String> = Vec::new();
        let mut any_plan_today = false;
        for (plan, s) in &started {
            let i = day - s.start_day;
            let Some(reading) = usize::try_from(i).ok().and_then(|i| plan.days.get(i)) else { continue };
            any_plan_today = true;
            if progress.day_done(s, reading) {
                continue;
            }
            let mut line = format!("{}: {}", plan.name, reading.iter().map(|p| p.label()).collect::<Vec<_>>().join(", "));
            if day == today {
                let behind = progress.status(plan, s, today).behind;
                if behind > 0 {
                    line.push_str(&format!(" (and {behind} {} to catch up)", if behind == 1 { "day" } else { "days" }));
                }
            }
            parts.push(line);
        }
        if any_plan_today && parts.is_empty() {
            continue;
        }
        if !devotionals.is_empty() {
            parts.push(devotionals.join(", "));
        }
        let body = if parts.is_empty() { "Time for today's reading.".to_string() } else { parts.join("\n") };
        out.push(Reminder { day, title: "Today's reading".into(), body });
    }
    out
}

/// A time of day as `HH:MM` from minutes after midnight.
pub fn time_label(minutes: u16) -> String {
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// `7:30`, `07:30` or `19:05` as minutes after midnight.
pub fn parse_time(s: &str) -> Option<u16> {
    let (h, m) = s.trim().split_once(':')?;
    let (h, m): (u16, u16) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60 && m.to_string().len() <= 2).then_some(h * 60 + m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times() {
        assert_eq!(parse_time("7:30"), Some(450));
        assert_eq!(parse_time(" 19:05 "), Some(1145));
        assert_eq!(parse_time("24:00"), None);
        assert_eq!(parse_time("7.30"), None);
        assert_eq!(time_label(450), "07:30");
    }
}
