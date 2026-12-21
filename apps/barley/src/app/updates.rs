//! Settings › Updates (PLAN.md D37), and the word that one is ready.

use super::*;
use crate::update::{self, Found, Prefs, State};

fn redraw(ui: Ui) {
    let mut t = ui.update_tick;
    t += 1;
}

/// Redraw while a check, a download or an installation runs.
fn follow(ui: Ui, then: impl Fn() + 'static) {
    redraw(ui);
    spawn(async move {
        while update::busy() {
            sleep_ms(300).await;
            redraw(ui);
        }
        then();
    });
}

fn install(ui: Ui, f: &Found) {
    let mut sm = ui.update_msg;
    match update::allowed_to_install() {
        Ok(true) => {
            sm.set(None);
            update::install(ui.store(), f.clone());
            follow(ui, || ());
        }
        // before the download: Android may close Barley when this is changed
        Ok(false) => sm.set(Some("Android asks first whether Barley may install apps. Allow it on the page that opened, come back here, and press Download and install again.".into())),
        Err(e) => sm.set(Some(format!("Android's page for allowing this couldn't be opened: {e}"))),
    }
}

fn later_then(ui: Ui, f: &Found) {
    let mut sm = ui.update_msg;
    sm.set(update::not_now(&ui.store(), f).err());
    redraw(ui);
}

/// Once, when Barley opens: say if an update was undone, and look for one if
/// the user asked for that.
pub(super) fn on_open(ui: Ui) {
    let mut notice = ui.notice;
    if let Some(v) = update::went_back() {
        notice.set(Some(format!("Barley {v} didn't start on this computer, so the version before it is back.")));
        return;
    }
    let store = ui.store();
    #[cfg(target_os = "android")]
    update::clear_downloads(&store);
    if update::config().is_none() || !Prefs::load(&store).due() {
        return;
    }
    update::check(store);
    follow(ui, move || {
        if let Some(f) = offered(ui) {
            let mut n = ui.notice;
            n.set(Some(format!("Barley {} is available: see Settings › Updates.", f.release.release.version)));
        }
    });
}

/// An update found and not put off.
pub(super) fn offered(ui: Ui) -> Option<Found> {
    let _ = (ui.update_tick)();
    match update::state() {
        State::Available(f) if f.release.release.build != Prefs::load(&ui.store()).later => Some(f),
        _ => None,
    }
}

pub(super) fn updates_settings(ui: Ui) -> Element {
    let _ = (ui.update_tick)();
    let config = update::config();
    let state = update::state();
    let store = ui.store();
    let prefs = Prefs::load(&store);
    let auto = prefs.auto;
    // (no window in tests)
    let window = try_consume_context::<std::sync::Arc<dyn dioxus_native::winit::window::Window>>().map(|w| w.id());
    let mb = |b: u64| format!("{:.0} MB", (b as f64 / 1e6).max(1.0));
    let build = config.as_ref().map_or_else(update::build, |c| c.build);
    rsx! {
        h3 { id: "updates", "Updates" }
        p { class: "plan-meta", id: "update-version", "This is Barley {update::VERSION} (build {build})." }
        if config.is_none() {
            p { class: "plan-meta", id: "update-none", "This copy doesn't look for updates by itself: get new versions where you got this one." }
        } else {
            match state {
                State::Idle | State::Newest | State::Failed(_) => rsx! {
                    if let State::Failed(e) = &state {
                        div { class: "note bad", id: "update-error", "{e}" }
                    }
                    if let State::Newest = &state {
                        div { class: "note", id: "update-newest", "You have the newest version." }
                    }
                    div { class: "group wrap",
                        button { id: "update-check", onclick: move |_| { let mut m = ui.update_msg; m.set(None); update::check(ui.store()); follow(ui, || ()); }, "Check for updates" }
                    }
                },
                State::Checking => rsx! { p { class: "muted small", id: "update-progress", "Looking for updates…" } },
                State::Available(f) => {
                    let r = f.release.release.clone();
                    let size = f.release.download(&update::platform()).map(|d| format!(", {}", mb(d.size))).unwrap_or_default();
                    let later = f.clone();
                    rsx! {
                        div { class: "note", id: "update-available",
                            div { b { "Barley {r.version} is available" } span { class: "muted small", " · build {r.build}, {r.published}{size}" } }
                            for line in r.notes.lines().filter(|l| !l.trim().is_empty()) {
                                div { class: "small", "{line}" }
                            }
                        }
                        div { class: "group wrap",
                            button { id: "update-install", onclick: move |_| install(ui, &f), "Download and install" }
                            button { id: "update-later", onclick: move |_| later_then(ui, &later), "Not now" }
                        }
                    }
                }
                State::Downloading(file, size) => rsx! {
                    p { class: "muted small", id: "update-progress", if size == 0 { "Downloading…" } else { "Downloading… {mb(update::downloaded(&file))} of {mb(size)}" } }
                },
                State::Confirm(f) => {
                    let later = f.clone();
                    rsx! {
                        div { class: "note", id: "update-confirm", "Barley {f.release.release.version} is downloaded and checked. Android asks you to confirm: press Update there, and Barley closes while it is replaced. Your notes and library stay." }
                        div { class: "group wrap",
                            button { id: "update-again", onclick: move |_| install(ui, &f), "Open the installer again" }
                            button { id: "update-later", onclick: move |_| later_then(ui, &later), "Not now" }
                        }
                    }
                }
                State::Installing => rsx! { p { class: "muted small", id: "update-progress", "Checking and installing…" } },
                State::Installed(v) => rsx! {
                    div { class: "note", id: "update-installed", "Barley {v} is installed. It runs when Barley next starts. If it can't start, the version you have now comes back by itself." }
                    div { class: "group wrap",
                        button {
                            id: "update-restart",
                            onclick: move |_| {
                                ui.save_note_draft();
                                update::restart_after_closing();
                                if let Some(id) = window {
                                    dioxus_native::close_window(id);
                                }
                            },
                            "Restart Barley now"
                        }
                    }
                },
            }
            if let Some(m) = ui.update_msg.read().clone() {
                div { class: "note", id: "update-msg", "{m}" }
            }
            div { class: "group wrap update-auto",
                button {
                    id: "update-auto",
                    class: if auto { "toggle on" } else { "toggle" },
                    onclick: move |_| {
                        let store = ui.store();
                        let mut sm = ui.update_msg;
                        sm.set(Prefs { auto: !auto, ..Prefs::load(&store) }.save(&store).err());
                        redraw(ui);
                    },
                    "Look once a day when Barley starts"
                }
            }
            p { class: "plan-meta", "Looking for updates shows GitHub this device's internet address, unless Tor is on in the Library. Nothing is installed until you say so, and only if the Barley project signed it." }
        }
    }
}
