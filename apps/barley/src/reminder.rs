//! Reading reminders, handed to the system so they come with Barley closed
//! (framework only, D22).
//!
//! The spec handed over is a first line with the time (`07:30`) or `off`,
//! then a line per day: `YYYY-MM-DD`, tab, title, tab, body (its line breaks
//! as `\n`). A day without a line has no reminder (its readings are done).
//!
//! - **Android:** `MainActivity.setReminder` keeps the spec in
//!   `files/reminder.tsv` and sets an alarm (`AlarmManager`, inexact, no
//!   special permission); `ReminderReceiver` shows the day's notification,
//!   sets the next alarm, and sets it again after a restart.
//! - **Linux:** a systemd user timer (`~/.config/systemd/user/
//!   barley-reminder.timer`) runs `barley --remind FILE` at the time, which
//!   shows the day's line with `notify-send` (or `gdbus`). The file is
//!   `reminders.tsv` beside the library's other files.
//! - **Windows:** not yet.

use std::path::Path;
#[cfg(target_os = "linux")]
use std::path::PathBuf;

use barley_core::reminder::{Reminder, time_label};

/// How many days ahead are handed over (Barley rewrites them whenever it
/// runs, so this only matters for long gaps).
pub const DAYS: usize = 60;

/// Can this system show reminders with Barley closed?
pub fn supported() -> bool {
    cfg!(any(target_os = "android", target_os = "linux"))
}

/// The reminder was just turned on: Android 13+ asks the user to allow
/// Barley's notifications.
pub fn ask_permission() {
    #[cfg(target_os = "android")]
    if !crate::speech::headless() {
        let _ = crate::picker::call_activity("askNotifications", None);
    }
}

/// Does the system let Barley show notifications? (Android 13 asks.)
pub fn notifications_allowed() -> bool {
    #[cfg(target_os = "android")]
    if !crate::speech::headless() {
        return crate::picker::call_activity_string("notificationsAllowed").map_or(true, |s| s != "no");
    }
    true
}

/// The spec for these reminders at this time, or for none.
pub fn spec(at: Option<u16>, days: &[Reminder]) -> String {
    let Some(at) = at else { return "off".into() };
    let mut s = time_label(at);
    for r in days {
        let clean = |x: &str| x.replace('\t', " ").replace('\r', "");
        s.push_str(&format!("\n{}\t{}\t{}", r.date(), clean(&r.title), clean(&r.body).replace('\n', "\\n")));
    }
    s
}

thread_local! {
    static HEADLESS_SPEC: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

/// What a headless document last handed over.
pub fn headless_spec() -> String {
    HEADLESS_SPEC.with_borrow(|s| s.clone())
}

/// Hand the reminders over (`at` None: turn them off). `dir` is where
/// Barley keeps its files beside the library.
pub fn apply(at: Option<u16>, days: &[Reminder], dir: &Path) -> Result<(), String> {
    let spec = spec(at, days);
    if crate::speech::headless() {
        HEADLESS_SPEC.with_borrow_mut(|s| *s = spec);
        return Ok(());
    }
    system(&spec, at, dir)
}

#[cfg(target_os = "android")]
fn system(spec: &str, _at: Option<u16>, _dir: &Path) -> Result<(), String> {
    crate::picker::call_activity("setReminder", Some(spec)).map_err(|e| format!("The reminder could not be set: {e}"))
}

#[cfg(target_os = "linux")]
fn system(spec: &str, at: Option<u16>, dir: &Path) -> Result<(), String> {
    use std::process::Command;
    let units = units_dir().ok_or("There is no home folder to keep the reminder's timer in.")?;
    let file = dir.join("reminders.tsv");
    let systemctl = |args: &[&str]| Command::new("systemctl").arg("--user").args(args).output();
    let Some(at) = at else {
        let _ = systemctl(&["disable", "--now", "barley-reminder.timer"]);
        let _ = std::fs::remove_file(units.join("barley-reminder.timer"));
        let _ = std::fs::remove_file(units.join("barley-reminder.service"));
        let _ = std::fs::remove_file(&file);
        let _ = systemctl(&["daemon-reload"]);
        return Ok(());
    };
    let program = std::env::current_exe().map_err(|e| format!("Barley can't tell where its program is: {e}"))?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    write_new(&file, spec)?;
    std::fs::create_dir_all(&units).map_err(|e| format!("{}: {e}", units.display()))?;
    let (service, timer) = unit_files(&program, &file, at);
    let same = |name: &str, text: &str| std::fs::read_to_string(units.join(name)).is_ok_and(|t| t == text);
    // only the days changed (a reading ticked): the timer stays as it is
    if same("barley-reminder.service", &service) && same("barley-reminder.timer", &timer) && units.join("timers.target.wants/barley-reminder.timer").exists() {
        return Ok(());
    }
    write_new(&units.join("barley-reminder.service"), &service)?;
    write_new(&units.join("barley-reminder.timer"), &timer)?;
    let ok = systemctl(&["daemon-reload"]).is_ok_and(|o| o.status.success()) && systemctl(&["enable", "--now", "barley-reminder.timer"]).is_ok_and(|o| o.status.success());
    if !ok {
        return Err("The reminder needs a systemd user session (systemctl --user), which this system doesn't seem to have.".into());
    }
    Ok(())
}

#[cfg(not(any(target_os = "android", target_os = "linux")))]
fn system(_spec: &str, at: Option<u16>, _dir: &Path) -> Result<(), String> {
    match at {
        Some(_) => Err("Reminders aren't available on this system yet.".into()),
        None => Ok(()),
    }
}

#[cfg(target_os = "linux")]
fn units_dir() -> Option<PathBuf> {
    let config = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()).map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(config.join("systemd").join("user"))
}

/// Write by rename, so the timer never reads half a file.
#[cfg(target_os = "linux")]
fn write_new(path: &Path, text: &str) -> Result<(), String> {
    let tmp = path.with_extension("new");
    std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, path)).map_err(|e| format!("{}: {e}", path.display()))
}

/// The systemd user units (service, timer) that run `program --remind
/// file` each day at `at`.
pub fn unit_files(program: &Path, file: &Path, at: u16) -> (String, String) {
    (
        format!("[Unit]\nDescription=Barley reading reminder\n\n[Service]\nType=oneshot\nExecStart={} --remind {}\n", unit_quote(program), unit_quote(file)),
        format!("[Unit]\nDescription=Barley reading reminder\n\n[Timer]\nOnCalendar=*-*-* {}:00\n\n[Install]\nWantedBy=timers.target\n", time_label(at)),
    )
}

/// A path as one argument of a systemd `ExecStart=` line.
pub fn unit_quote(p: &Path) -> String {
    let s = p.to_string_lossy();
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('%', "%%").replace('$', "$$"))
}

/// The line of a spec for a day (`YYYY-MM-DD`): (title, body).
pub fn line_for(spec: &str, date: &str) -> Option<(String, String)> {
    spec.lines().skip(1).find_map(|l| {
        let mut f = l.splitn(3, '\t');
        (f.next()? == date).then(|| Some((f.next()?.to_string(), f.next()?.replace("\\n", "\n"))))?
    })
}

/// `barley --remind FILE`: show today's reminder, if it has one (Linux).
pub fn remind(file: &Path) -> Result<(), String> {
    let spec = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let today = crate::app::today();
    let date = Reminder { day: today, title: String::new(), body: String::new() }.date();
    let Some((title, body)) = line_for(&spec, &date) else { return Ok(()) };
    notify(&title, &body)
}

#[cfg(target_os = "linux")]
fn notify(title: &str, body: &str) -> Result<(), String> {
    use std::process::Command;
    let sent = Command::new("notify-send").args(["--app-name=Barley", "--icon=io.github.barley_bible.barley", "--", title, body]).status();
    if sent.is_ok_and(|s| s.success()) {
        return Ok(());
    }
    // GVariant text: a quoted string, with its escapes
    let q = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"));
    let sent = Command::new("gdbus")
        .args(["call", "--session", "--dest", "org.freedesktop.Notifications", "--object-path", "/org/freedesktop/Notifications", "--method", "org.freedesktop.Notifications.Notify"])
        .args(["Barley", "0", "io.github.barley_bible.barley", &q(title), &q(body), "[]", "{}", "int32 -1"])
        .stdout(std::process::Stdio::null())
        .status();
    match sent {
        Ok(s) if s.success() => Ok(()),
        _ => Err("neither notify-send nor gdbus could show the reminder".into()),
    }
}

#[cfg(not(target_os = "linux"))]
fn notify(_title: &str, _body: &str) -> Result<(), String> {
    Err("--remind is for Linux; Android shows reminders itself".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn specs_and_their_lines() {
        let r = |day, body: &str| Reminder { day, title: "Today's reading".into(), body: body.into() };
        let s = spec(Some(450), &[r(20_811, "The Bible in a year: Genesis 1–3\nDaily Light"), r(20_812, "a\ttab")]);
        assert_eq!(s, "07:30\n2026-12-24\tToday's reading\tThe Bible in a year: Genesis 1–3\\nDaily Light\n2026-12-25\tToday's reading\ta tab");
        assert_eq!(line_for(&s, "2026-12-24"), Some(("Today's reading".into(), "The Bible in a year: Genesis 1–3\nDaily Light".into())));
        assert_eq!(line_for(&s, "2026-12-26"), None);
        assert_eq!(spec(None, &[r(1, "x")]), "off");
        assert_eq!(unit_quote(Path::new("/home/a b/50%/$x")), "\"/home/a b/50%%/$$x\"");
        let (service, timer) = unit_files(Path::new("/usr/bin/barley"), Path::new("/home/me/x y/reminders.tsv"), 405);
        assert!(service.contains("ExecStart=\"/usr/bin/barley\" --remind \"/home/me/x y/reminders.tsv\"\n"));
        assert!(timer.contains("OnCalendar=*-*-* 06:45:00\n"));
        if let Ok(dir) = std::env::var("BARLEY_UNIT_DIR") {
            std::fs::write(Path::new(&dir).join("barley-reminder.service"), &service).unwrap();
            std::fs::write(Path::new(&dir).join("barley-reminder.timer"), &timer).unwrap();
        }
    }
}
