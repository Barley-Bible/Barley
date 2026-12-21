//! A [`vello_gpu`] backend for the [`anyrender`] 2D drawing abstraction
#![cfg_attr(docsrs, feature(doc_cfg))]

mod common;
#[cfg(all(target_arch = "wasm32", feature = "webgl"))]
mod webgl;
// Not named `wgpu`, which would clash with the `wgpu` crate re-export below.
#[path = "wgpu/mod.rs"]
mod wgpu_backend;

pub use common::{ImageCache, VelloGpuRendererOptions};
#[cfg(all(target_arch = "wasm32", feature = "webgl"))]
pub use webgl::*;
pub use wgpu_backend::*;

pub use wgpu;

/// Barley: the time each frame took, for the app's scrolling test (see
/// apps/barley/patches/README.md).
pub mod frame_stats {
    use std::collections::VecDeque;
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    /// One drawn frame: when it started and how long each stage took.
    #[derive(Debug, Clone, Copy)]
    pub struct Frame {
        pub start: Instant,
        /// Building the scene on the CPU.
        pub cmd: Duration,
        /// Encoding and submitting the GPU work.
        pub render: Duration,
        /// Handing the frame to the display.
        pub present: Duration,
        /// Waiting for the GPU to finish (and for the display, if it blocks here).
        pub wait: Duration,
    }

    const KEEP: usize = 2400;
    static FRAMES: Mutex<VecDeque<Frame>> = Mutex::new(VecDeque::new());

    pub(crate) fn push(frame: Frame) {
        if let Ok(mut q) = FRAMES.lock() {
            if q.len() >= KEEP {
                q.pop_front();
            }
            q.push_back(frame);
        }
    }

    /// The frames recorded since the last call (at most the last 2400).
    pub fn take() -> Vec<Frame> {
        FRAMES.lock().map(|mut q| q.drain(..).collect()).unwrap_or_default()
    }
}
