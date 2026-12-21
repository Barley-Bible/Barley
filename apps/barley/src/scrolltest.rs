//! The scrolling test (Settings): while the user drags the text for a few
//! seconds, record how long each frame took and what refresh rate the display
//! ran at, then summarise it in a few lines they can screenshot. It measures
//! scrolling on the user's own phone without a computer attached.

/// One drawn frame, in milliseconds: when it started (from any fixed point)
/// and how long each stage took.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub start: f64,
    pub cmd: f64,
    pub render: f64,
    pub present: f64,
    pub wait: f64,
}

/// How long the test records.
pub const SECONDS: u64 = 8;

/// Frames drawn since the last call (the GPU renderer records them).
#[cfg(feature = "gpu")]
pub fn take_frames() -> Vec<Frame> {
    let frames = anyrender_vello_gpu::frame_stats::take();
    let Some(origin) = frames.first().map(|f| f.start) else { return vec![] };
    let ms = |d: std::time::Duration| d.as_secs_f64() * 1000.0;
    frames
        .iter()
        .map(|f| Frame { start: ms(f.start.saturating_duration_since(origin)), cmd: ms(f.cmd), render: ms(f.render), present: ms(f.present), wait: ms(f.wait) })
        .collect()
}

#[cfg(not(feature = "gpu"))]
pub fn take_frames() -> Vec<Frame> {
    vec![]
}

/// What the display reported during the test (Android).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Display {
    /// Refresh rates seen while the test ran (Hz).
    pub seen: Vec<f32>,
    /// The highest rate the display offers.
    pub max: Option<f32>,
    /// The rate Barley asked Android for, if it could ask.
    pub asked: Option<f32>,
}

impl Display {
    /// Parse MainActivity.displayInfo(): `current=120.0;max=120.0;asked=120.0`.
    pub fn add(&mut self, info: &str) {
        for part in info.split(';') {
            let Some((k, v)) = part.split_once('=') else { continue };
            let Ok(v) = v.trim().parse::<f32>() else { continue };
            match k.trim() {
                "current" if v > 0.0 && !self.seen.contains(&v) => self.seen.push(v),
                "max" if v > 0.0 => self.max = Some(v),
                "asked" if v > 0.0 => self.asked = Some(v),
                _ => {}
            }
        }
    }
}

fn percentile(values: &mut [f64], p: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(f64::total_cmp);
    values[((values.len() - 1) as f64 * p).round() as usize]
}

/// A summary of the test, one finding per line.
pub fn summarize(frames: &[Frame], display: &Display, renderer: &str) -> Vec<String> {
    let mut lines = vec![];
    // frames drawn while something moved: gaps of more than 100 ms are pauses
    let gaps: Vec<f64> = frames.windows(2).map(|w| w[1].start - w[0].start).filter(|&g| g > 0.0 && g < 100.0).collect();
    if gaps.len() < 20 {
        lines.push("Too few frames were drawn to measure: start the test again and keep dragging the text up and down until the results appear.".into());
        return lines;
    }
    let mut sorted = gaps.clone();
    let median_gap = percentile(&mut sorted, 0.5);
    // the display's frame period: from what Android reported, else from the frames
    let rate = display.seen.iter().copied().fold(None, |m: Option<f32>, r| Some(m.map_or(r, |m| m.max(r)))).map(f64::from).unwrap_or(1000.0 / median_gap);
    let period = 1000.0 / rate;
    let moving: f64 = gaps.iter().sum();
    let fps = gaps.len() as f64 / moving * 1000.0;
    let late = gaps.iter().filter(|&&g| g > period * 1.5).count();

    let mut seen = display.seen.clone();
    seen.sort_by(f32::total_cmp);
    let hz = |r: f32| format!("{} Hz", r.round());
    let shown = match seen.as_slice() {
        [] => format!("about {} Hz (from the frames)", rate.round()),
        [one] => hz(*one),
        [lo, .., hi] => format!("{} to {} during the test", hz(*lo), hz(*hi)),
    };
    let mut display_line = format!("Display: {shown}");
    if let Some(max) = display.max {
        display_line += &format!("; the screen can do {}", hz(max));
    }
    if let Some(asked) = display.asked {
        display_line += &format!("; Barley asked for {}", hz(asked));
    }
    lines.push(display_line + ".");
    lines.push(format!("Frames while moving: {:.0} a second ({} frames in {:.1} s); the display shows {:.0}.", fps, gaps.len(), moving / 1000.0, rate));
    lines.push(format!(
        "Late frames (over {:.1} ms): {} of {} ({:.1}%).",
        period * 1.5,
        late,
        gaps.len(),
        late as f64 * 100.0 / gaps.len() as f64
    ));
    let stage = |f: fn(&Frame) -> f64| {
        let mut v: Vec<f64> = frames.iter().map(f).collect();
        (percentile(&mut v, 0.5), percentile(&mut v, 0.9))
    };
    let (c, r, p, w) = (stage(|f| f.cmd), stage(|f| f.render), stage(|f| f.present), stage(|f| f.wait));
    let (t50, t90) = stage(|f| f.cmd + f.render + f.present);
    lines.push(format!("Drawing work per frame, typical / slowest 10%: {t50:.1} / {t90:.1} ms (budget {period:.1} ms)."));
    lines.push(format!(
        "  scene {:.1} / {:.1}, GPU submit {:.1} / {:.1}, present {:.1} / {:.1} ms; then waiting for the GPU and the display {:.1} / {:.1} ms.",
        c.0, c.1, r.0, r.1, p.0, p.1, w.0, w.1
    ));
    // time between one frame's end and the next one's start: handling input,
    // style and layout (Blitz), Barley's own work
    let mut between: Vec<f64> = frames
        .windows(2)
        .filter(|w| w[1].start - w[0].start < 100.0)
        .map(|w| (w[1].start - (w[0].start + w[0].cmd + w[0].render + w[0].present + w[0].wait)).max(0.0))
        .collect();
    let (b50, b90) = (percentile(&mut between, 0.5), percentile(&mut between, 0.9));
    lines.push(format!("Before drawing (input, style and layout): {b50:.1} / {b90:.1} ms."));
    lines.push(format!("Renderer: {renderer}."));
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frames(gap: f64, n: usize, cmd: f64) -> Vec<Frame> {
        (0..n).map(|i| Frame { start: i as f64 * gap, cmd, render: 1.0, present: 0.5, wait: 2.0 }).collect()
    }

    #[test]
    fn a_smooth_120_hz_test() {
        let mut d = Display::default();
        d.add("current=120.0;max=120.0;asked=120.0");
        let lines = summarize(&frames(8.33, 600, 2.0), &d, "GPU, OpenGL ES");
        assert_eq!(lines[0], "Display: 120 Hz; the screen can do 120 Hz; Barley asked for 120 Hz.");
        assert!(lines[1].starts_with("Frames while moving: 120 a second"), "{}", lines[1]);
        assert!(lines[2].starts_with("Late frames (over 12.5 ms): 0 of 599"), "{}", lines[2]);
        assert!(lines[3].contains("3.5 / 3.5 ms (budget 8.3 ms)"), "{}", lines[3]);
    }

    #[test]
    fn a_display_that_stayed_at_60_hz_and_slow_frames() {
        let mut d = Display::default();
        d.add("current=60.0;max=120.0");
        d.add("current=60.0;max=120.0");
        let mut f = frames(16.7, 300, 9.0);
        // ten frames took twice as long, and a pause between two drags
        for (i, x) in f.iter_mut().enumerate().skip(100) {
            x.start += 16.7 * (i - 99).min(10) as f64;
        }
        for x in f.iter_mut().skip(200) {
            x.start += 2000.0;
        }
        let lines = summarize(&f, &d, "GPU, Vulkan");
        assert_eq!(lines[0], "Display: 60 Hz; the screen can do 120 Hz.");
        assert!(lines[2].contains(": 10 of 298"), "{}", lines[2]);
    }

    #[test]
    fn too_few_frames() {
        let lines = summarize(&frames(8.0, 10, 1.0), &Display::default(), "x");
        assert!(lines[0].starts_with("Too few frames"));
    }
}
