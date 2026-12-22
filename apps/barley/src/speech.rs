//! Reading aloud.
//!
//! - Android: the system's text-to-speech service (`android.speech.tts`, part
//!   of AOSP; it speaks with whatever engine is installed, such as eSpeak NG
//!   or RHVoice, no Google services needed). `MainActivity` queues one
//!   utterance per verse and reports which one is being spoken.
//! - Linux: speech-dispatcher's `spd-say`, one verse at a time.
//! - Headless (tests): nothing is spoken; what would be is recorded
//!   ([`headless_spoken`]).
//!
//! Each item has an id (the verse's OSIS ref); [`state`] says which one is
//! being spoken, so the reader can mark it and go on to the next chapter.

use std::sync::Mutex;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Idle,
    /// Speaking the item with this id.
    At(String),
    /// Finished the item with this id (the last one, once all are done).
    Done(String),
    Error(String),
}

static HEADLESS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static SPOKEN: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
#[cfg(not(target_os = "android"))]
static DESKTOP: Mutex<Option<desktop::Speaker>> = Mutex::new(None);

/// Documents with no window speak nothing and record instead.
pub fn set_headless() {
    HEADLESS.store(true, std::sync::atomic::Ordering::Relaxed);
}

fn headless() -> bool {
    HEADLESS.load(std::sync::atomic::Ordering::Relaxed)
}

/// What a headless document was last asked to speak: (id, text).
pub fn headless_spoken() -> Vec<(String, String)> {
    SPOKEN.lock().unwrap().clone()
}

/// Speak these items in order, at `rate` (1.0 is normal), replacing
/// anything being spoken.
pub fn start(rate: f32, items: &[(String, String)]) -> Result<(), String> {
    if items.is_empty() {
        return Err("there is no text to read here".into());
    }
    if headless() {
        *SPOKEN.lock().unwrap() = items.to_vec();
        return Ok(());
    }
    #[cfg(target_os = "android")]
    {
        // "rate\nid\ttext\nid\ttext…"; ids and texts have no tabs or newlines
        let clean = |s: &str| s.replace(['\t', '\n', '\r'], " ");
        let spec = std::iter::once(format!("{rate}")).chain(items.iter().map(|(id, t)| format!("{}\t{}", clean(id), clean(t)))).collect::<Vec<_>>().join("\n");
        crate::picker::call_activity("speak", Some(&spec))
    }
    #[cfg(not(target_os = "android"))]
    {
        let mut d = DESKTOP.lock().unwrap();
        if let Some(old) = d.take() {
            old.stop();
        }
        *d = Some(desktop::Speaker::start(rate, items.to_vec()));
        Ok(())
    }
}

/// Stop speaking.
pub fn stop() {
    if headless() {
        SPOKEN.lock().unwrap().clear();
        return;
    }
    #[cfg(target_os = "android")]
    let _ = crate::picker::call_activity("stopSpeaking", None);
    #[cfg(not(target_os = "android"))]
    if let Some(s) = DESKTOP.lock().unwrap().take() {
        s.stop();
    }
}

/// What is being spoken.
pub fn state() -> State {
    if headless() {
        return match SPOKEN.lock().unwrap().first() {
            Some((id, _)) => State::At(id.clone()),
            None => State::Idle,
        };
    }
    #[cfg(target_os = "android")]
    {
        match crate::picker::call_activity_string("speechState") {
            Ok(s) => parse_state(&s),
            Err(e) => State::Error(e),
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        DESKTOP.lock().unwrap().as_ref().map(|s| s.state()).unwrap_or(State::Idle)
    }
}

/// `idle`, `at:<id>`, `done:<id>`, `error:<message>`.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn parse_state(s: &str) -> State {
    match s.split_once(':') {
        Some(("at", id)) => State::At(id.into()),
        Some(("done", id)) => State::Done(id.into()),
        Some(("error", m)) => State::Error(m.into()),
        _ => State::Idle,
    }
}

#[cfg(not(target_os = "android"))]
mod desktop {
    use super::State;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};

    /// Speak one item and return when it has been said.
    #[cfg(not(target_os = "windows"))]
    fn say(rate: f32, text: &str, _stopped: &AtomicBool) -> Result<(), String> {
        // spd-say's rate is -100..100, 0 normal
        let r = (((rate - 1.0) * 100.0).round() as i32).clamp(-100, 100).to_string();
        match std::process::Command::new("spd-say").args(["--wait", "-r", &r, "--", text]).status() {
            Ok(s) if s.success() => Ok(()),
            Ok(s) => Err(format!("spd-say stopped ({s})")),
            Err(e) => Err(format!("speech-dispatcher (spd-say) is not available: {e}")),
        }
    }

    /// Windows: its own speech (System.Speech, through PowerShell, with no
    /// console window). The text goes in base64, so nothing in it is read as
    /// a command.
    #[cfg(target_os = "windows")]
    fn say(rate: f32, text: &str, stopped: &AtomicBool) -> Result<(), String> {
        use base64::Engine;
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        // SAPI's rate is -10..10, 0 normal
        let r = (((rate - 1.0) * 10.0).round() as i32).clamp(-10, 10);
        let b64 = base64::engine::general_purpose::STANDARD.encode(text.as_bytes());
        let script = format!(
            "Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; $s.Rate = {r}; \
             $s.Speak([Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{b64}')))"
        );
        let mut child = std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Windows speech is not available: {e}"))?;
        loop {
            if stopped.load(Ordering::Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                return Ok(());
            }
            match child.try_wait() {
                Ok(Some(s)) if s.success() => return Ok(()),
                Ok(Some(s)) => return Err(format!("Windows speech stopped ({s})")),
                Ok(None) => std::thread::sleep(std::time::Duration::from_millis(50)),
                Err(e) => return Err(format!("Windows speech: {e}")),
            }
        }
    }

    /// Speaks items one by one on its own thread.
    pub struct Speaker {
        stopped: Arc<AtomicBool>,
        state: Arc<Mutex<State>>,
    }

    impl Speaker {
        pub fn start(rate: f32, items: Vec<(String, String)>) -> Speaker {
            let stopped = Arc::new(AtomicBool::new(false));
            let state = Arc::new(Mutex::new(State::Idle));
            let (s2, st2) = (stopped.clone(), state.clone());
            std::thread::spawn(move || {
                for (id, text) in items {
                    if s2.load(Ordering::Relaxed) {
                        return;
                    }
                    *st2.lock().unwrap() = State::At(id.clone());
                    if let Err(e) = say(rate, &text, &s2) {
                        *st2.lock().unwrap() = State::Error(e);
                        return;
                    }
                    if !s2.load(Ordering::Relaxed) {
                        *st2.lock().unwrap() = State::Done(id);
                    }
                }
            });
            Speaker { stopped, state }
        }

        pub fn stop(&self) {
            self.stopped.store(true, Ordering::Relaxed);
            // cancel what speech-dispatcher is saying now (on Windows the
            // speaking program is ended by `say`)
            #[cfg(not(target_os = "windows"))]
            let _ = std::process::Command::new("spd-say").arg("--cancel").status();
            *self.state.lock().unwrap() = State::Idle;
        }

        pub fn state(&self) -> State {
            self.state.lock().unwrap().clone()
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn states() {
        use super::{State, parse_state};
        assert_eq!(parse_state("at:Gen.1.3"), State::At("Gen.1.3".into()));
        assert_eq!(parse_state("done:Gen.1.31"), State::Done("Gen.1.31".into()));
        assert_eq!(parse_state("error:no engine"), State::Error("no engine".into()));
        assert_eq!(parse_state("idle"), State::Idle);
    }
}
