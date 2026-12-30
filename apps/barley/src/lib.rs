//! Barley: Bible study, offline and open.
//!
//! This crate is only the user interface. Everything it shows comes from
//! `barley-core`, which has no UI dependency and is tested on its own.

pub mod app;
pub mod assistant;
pub mod crashlog;
mod net;
pub mod picker;
pub mod reminder;
pub mod scrolltest;
pub mod share;
pub mod speech;
pub mod syncdata;
pub mod syncfolder;
#[cfg_attr(target_os = "android", allow(dead_code))] // Android installs updates itself
pub mod update;
#[cfg(all(unix, not(target_os = "android")))]
pub mod background;
pub mod style;

use std::path::PathBuf;
use std::sync::Arc;

pub use app::{App, AppProps, Start};
use dioxus_native::FontContext;

/// Fonts bundled so Hebrew and Greek look the same on every device (both
/// SIL Open Font License; texts in `assets/fonts/`).
pub const FONTS: &[(&str, &[u8])] = &[
    ("Ezra SIL", include_bytes!("../assets/fonts/SILEOT.ttf")),
    ("Gentium", include_bytes!("../assets/fonts/Gentium-Regular.woff2")),
    // real bold and italic faces (Blitz draws no synthetic bold)
    ("Gentium Bold", include_bytes!("../assets/fonts/Gentium-Bold.woff2")),
    ("Gentium Italic", include_bytes!("../assets/fonts/Gentium-Italic.woff2")),
    ("Gentium Bold Italic", include_bytes!("../assets/fonts/Gentium-BoldItalic.woff2")),
];

/// System fonts plus the bundled ones.
pub fn font_context() -> FontContext {
    let mut ctx = FontContext::default();
    for (_, data) in FONTS {
        let decoded = blitz_dom::decode_font_bytes(data).into_owned();
        ctx.collection.register_fonts(parley::fontique::Blob::new(Arc::new(decoded) as _), None);
    }
    ctx
}

/// Where the library lives when none is given: `$BARLEY_LIBRARY`, else
/// `$XDG_DATA_HOME/barley/library`, else `~/.local/share/barley/library`;
/// on Windows `%LOCALAPPDATA%\Barley\library` (not the roaming profile:
/// libraries are large).
pub fn default_library_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("BARLEY_LIBRARY") {
        return d.into();
    }
    #[cfg(target_os = "windows")]
    if let Some(d) = std::env::var_os("LOCALAPPDATA") {
        return PathBuf::from(d).join("Barley").join("library");
    }
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("barley").join("library")
}

/// Marks a document with no window (tests, screenshots): window-only hooks
/// such as the Back button are skipped.
#[derive(Clone, Copy)]
pub struct Headless;

/// The app as a document with no window, for tests and screenshots.
/// Drive it with `blitz_test_harness::Harness::wrap`.
pub fn headless_document(props: AppProps, width: u32, height: u32, scale: f32) -> dioxus_native::DioxusDocument {
    use dioxus_native::prelude::VirtualDom;
    // a clipboard that remembers, for tests (`share::headless_copied`)
    speech::set_headless();
    HEADLESS.with(|h| h.set(true));
    let vdom = VirtualDom::new_with_props(App, props);
    headless_doc(vdom, width, height, scale)
}

thread_local! {
    static HEADLESS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static HEADLESS_WINDOWS: std::cell::RefCell<Vec<dioxus_native::prelude::VirtualDom>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Open a window of its own (a popped-out pane). With no windows (tests),
/// it waits for [`headless_windows`].
pub(crate) fn open_window(vdom: dioxus_native::prelude::VirtualDom, attributes: dioxus_native::WindowAttributes) -> bool {
    if HEADLESS.with(|h| h.get()) {
        HEADLESS_WINDOWS.with(|w| w.borrow_mut().push(vdom));
        return true;
    }
    dioxus_native::open_window(vdom, attributes)
}

/// The windows a headless app has opened since last asked, as documents
/// with no window, for tests.
pub fn headless_windows(width: u32, height: u32, scale: f32) -> Vec<dioxus_native::DioxusDocument> {
    HEADLESS_WINDOWS.with(|w| std::mem::take(&mut *w.borrow_mut())).into_iter().map(|v| headless_doc(v, width, height, scale)).collect()
}

fn headless_doc(vdom: dioxus_native::prelude::VirtualDom, width: u32, height: u32, scale: f32) -> dioxus_native::DioxusDocument {
    use blitz_traits::shell::{ColorScheme, Viewport};
    let vdom = vdom.with_root_context(Arc::new(share::HeadlessShell) as Arc<dyn blitz_traits::shell::ShellProvider>).with_root_context(Headless);
    let mut doc = dioxus_native::DioxusDocument::new(
        vdom,
        dioxus_native::DocumentConfig {
            viewport: Some(Viewport::new(width, height, scale, ColorScheme::Light)),
            font_ctx: Some(font_context()),
            net_provider: Some(Arc::new(DataUrls)),
            ..Default::default()
        },
    );
    doc.initial_build();
    doc
}

/// The pictures of a document with no window (tests, screenshots): as in a
/// window (dioxus-native's `data-uri`), only `data:` URLs, the way Barley
/// shows a resource's pictures; nothing else is fetched.
struct DataUrls;

impl blitz_traits::net::NetProvider for DataUrls {
    fn fetch(&self, _doc_id: usize, request: blitz_traits::net::Request, handler: Box<dyn blitz_traits::net::NetHandler>) {
        use base64::Engine as _;
        let url = request.url.as_str();
        let data = url.strip_prefix("data:").and_then(|r| r.split_once(";base64,")).and_then(|(_, b)| base64::engine::general_purpose::STANDARD.decode(b).ok());
        match data {
            Some(d) => handler.bytes(url.to_string(), d.into()),
            None => handler.error(url.chars().take(40).collect(), "only data: URLs are shown".into()),
        }
    }
}

/// What each of Barley's windows needs on this platform: on Wayland its app
/// id, so the desktop matches it to `barley.desktop` and its icon; on Windows
/// its icon, from the `.exe`'s icon resource (`build.rs`), in the title bar
/// and the taskbar.
pub fn platform_window(attrs: dioxus_native::WindowAttributes) -> dioxus_native::WindowAttributes {
    #[cfg(target_os = "linux")]
    let attrs = attrs.with_platform_attributes(Box::new(winit_wayland::WindowAttributesWayland::default().with_name("barley", "barley")));
    #[cfg(target_os = "windows")]
    let attrs = {
        use winit_win32::{WinIcon, WindowAttributesWindows};
        let icon = |px: u32| WinIcon::from_resource(1, Some(dioxus_native::PhysicalSize::new(px, px))).ok().map(Into::into);
        attrs.with_window_icon(icon(32)).with_platform_attributes(Box::new(WindowAttributesWindows::default().with_taskbar_icon(icon(256))))
    };
    attrs
}

/// Open the app window.
pub fn launch(props: AppProps) {
    use dioxus_native::{Config, LogicalSize, WindowAttributes};
    let window = platform_window(WindowAttributes::default().with_title("Barley").with_surface_size(LogicalSize::new(1200.0, 820.0)));
    // a background sync left running when the window last closed stops
    // first: one process syncs and writes the files at a time
    // crashes are recorded for Settings › Crash log
    crashlog::install(&props.library_dir);
    #[cfg(all(unix, not(target_os = "android")))]
    background::stop_running(&props.library_dir);
    #[cfg(all(unix, not(target_os = "android")))]
    let library_dir = props.library_dir.clone();
    // an update just put in place has started well once the window has been
    // open for a while
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(10));
        update::started();
    });
    dioxus_native::launch_cfg_with_props(
        App,
        props,
        vec![],
        vec![Box::new(Config::new().with_font_ctx(font_context())) as Box<dyn std::any::Any>, Box::new(window)],
    );
    // the window has closed
    update::started();
    #[cfg(all(unix, not(target_os = "android")))]
    if !update::restart(&library_dir) {
        background::start_if_wanted(&library_dir);
    }
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub fn android_main(android_app: dioxus_native::AndroidApp) {
    let dir = android_app.internal_data_path().map(|p| p.join("library")).unwrap_or_else(default_library_dir);
    let _ = std::fs::create_dir_all(&dir);
    // the scale Blitz draws at (winit's: dpi / 160), for border widths
    if let Some(dpi) = android_app.config().density() {
        style::set_scale(dpi as f64 / 160.0);
    }
    #[cfg(feature = "frame-times")]
    stdout_to_logcat();
    #[cfg(feature = "gpu")]
    if let Some(data) = android_app.internal_data_path() {
        gpu_backend::choose(&data);
    }
    dioxus_native::set_android_app(android_app);
    launch(AppProps { library_dir: dir, start: Start::default() });
}

/// Diagnostics (feature `frame-times`): Android drops a native app's stdout,
/// where the renderer prints its frame times, so send it to logcat
/// (`adb logcat -s barley`).
#[cfg(all(target_os = "android", feature = "frame-times"))]
fn stdout_to_logcat() {
    use std::io::BufRead;
    use std::os::fd::FromRawFd;
    #[link(name = "log")]
    unsafe extern "C" {
        fn __android_log_write(prio: i32, tag: *const std::ffi::c_char, text: *const std::ffi::c_char) -> i32;
    }
    let mut fds = [0i32; 2];
    // SAFETY: pipe fills the two descriptors; dup2 points stdout at the
    // pipe's write end, and the read end is owned by the File below.
    unsafe {
        if libc::pipe(fds.as_mut_ptr()) != 0 || libc::dup2(fds[1], 1) < 0 {
            return;
        }
        libc::close(fds[1]);
    }
    let read = unsafe { std::fs::File::from_raw_fd(fds[0]) };
    std::thread::spawn(move || {
        for line in std::io::BufReader::new(read).lines().map_while(Result::ok) {
            let Ok(text) = std::ffi::CString::new(line) else { continue };
            // SAFETY: both strings are NUL-terminated and outlive the call.
            unsafe { __android_log_write(4, c"barley".as_ptr(), text.as_ptr()) };
        }
    });
}

/// Which way the GPU renderer reaches the GPU on Android (wgpu reads it
/// from `WGPU_BACKEND`).
///
/// A Pixel 8a's Mali Vulkan driver crashed compiling the renderer's shaders
/// (a null pointer in its SPIR-V compiler, 2026-12-05) while OpenGL ES works
/// there. So Mali GPUs start with OpenGL ES, others with Vulkan. If a start
/// doesn't get through (a crash, or a panic while the GPU is set up), the
/// next start tries the other way and keeps it.
#[cfg(all(target_os = "android", feature = "gpu"))]
mod gpu_backend {
    use std::path::Path;

    const CHOSEN: &str = "gpu-backend";
    const STARTING: &str = ".gpu-starting";

    pub fn choose(data: &Path) {
        if std::env::var_os("WGPU_BACKEND").is_some() {
            return;
        }
        let (chosen, starting) = (data.join(CHOSEN), data.join(STARTING));
        let mut backend = std::fs::read_to_string(&chosen)
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| s == "gl" || s == "vulkan")
            .unwrap_or_else(|| if cfg!(feature = "gl") || is_mali() { "gl" } else { "vulkan" }.to_string());
        if starting.exists() {
            // the last start didn't get through with it
            backend = if backend == "gl" { "vulkan" } else { "gl" }.to_string();
        }
        let _ = std::fs::write(&chosen, &backend);
        let _ = std::fs::write(&starting, &backend);
        // SAFETY: set before the renderer or any thread of ours reads the
        // environment.
        unsafe { std::env::set_var("WGPU_BACKEND", &backend) };
        // a panic while starting (e.g. no GPU device of this kind) ends the
        // process, so the next start tries the other way instead of showing
        // nothing
        let marker = starting.clone();
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            previous(info);
            if marker.exists() {
                std::process::abort();
            }
        }));
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(6));
            let _ = std::fs::remove_file(&starting);
        });
    }

    fn is_mali() -> bool {
        ["ro.hardware.egl", "ro.hardware.vulkan", "ro.board.platform"].iter().any(|p| property(p).to_lowercase().contains("mali"))
    }

    fn property(name: &str) -> String {
        let Ok(key) = std::ffi::CString::new(name) else { return String::new() };
        // PROP_VALUE_MAX is 92
        let mut buf = [0 as libc::c_char; 92];
        // SAFETY: the buffer holds PROP_VALUE_MAX bytes, as the call requires.
        let n = unsafe { libc::__system_property_get(key.as_ptr(), buf.as_mut_ptr()) };
        if n <= 0 {
            return String::new();
        }
        // SAFETY: the call wrote a NUL-terminated string into buf.
        unsafe { std::ffi::CStr::from_ptr(buf.as_ptr()) }.to_string_lossy().into_owned()
    }
}
