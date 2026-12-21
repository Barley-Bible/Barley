//! Copying and sharing text.
//!
//! - Desktop: the clipboard through Blitz's shell (winit's X11 and Wayland
//!   clipboards).
//! - Android: winit has no clipboard there, so `MainActivity` uses the
//!   system ClipboardManager, and offers the system share sheet. Both are
//!   plain Android framework APIs (no Google services, PLAN.md D22).
//! - Headless (tests, screenshots): a clipboard that only remembers, so
//!   tests can check what was copied ([`headless_copied`]).

use std::cell::RefCell;

use blitz_traits::shell::{ClipboardError, ShellProvider};

/// Put text on the clipboard. Call from an event handler.
pub fn copy(text: String) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        crate::picker::call_activity("copyText", Some(&text))
    }
    #[cfg(not(target_os = "android"))]
    {
        let shell = dioxus_native::prelude::try_consume_context::<std::sync::Arc<dyn ShellProvider>>().ok_or("there is no clipboard here")?;
        shell.set_clipboard_text(text).map_err(|_| "the clipboard refused the text".to_string())
    }
}

/// Whether this platform has a share sheet.
pub const CAN_SHARE: bool = cfg!(target_os = "android");

/// Open the system share sheet with this text (Android).
pub fn share(text: String) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        crate::picker::call_activity("shareText", Some(&text))
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = text;
        Err("sharing is not available here; use Copy".into())
    }
}

thread_local! {
    static COPIED: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// The clipboard of headless documents on this thread.
pub(crate) struct HeadlessShell;

impl ShellProvider for HeadlessShell {
    fn set_clipboard_text(&self, text: String) -> Result<(), ClipboardError> {
        COPIED.with(|c| *c.borrow_mut() = Some(text));
        Ok(())
    }
}

/// What a headless document on this thread last copied.
pub fn headless_copied() -> Option<String> {
    COPIED.with(|c| c.borrow().clone())
}
