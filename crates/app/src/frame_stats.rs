//! Frame times per window (development aid): with `PCB_DESIGNER_FRAME_STATS` set, each
//! window's frames are timed (the app's work on the CPU, not the GPU's) and a summary is
//! printed when a `--screenshot` run ends (or on quitting). Measures what a window costs
//! while another is worked in.

use std::collections::BTreeMap;
use std::sync::Mutex;

use web_time::{Duration, Instant};

struct Window {
    /// The app's work in each frame.
    work: Vec<Duration>,
    /// When its frames started.
    starts: Vec<Instant>,
}

static STATS: Mutex<Option<BTreeMap<String, Window>>> = Mutex::new(None);

/// Whether frames are timed (`PCB_DESIGNER_FRAME_STATS`).
pub fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("PCB_DESIGNER_FRAME_STATS").is_some())
}

/// Times `frame` as one frame of the window `name`.
pub fn time<R>(name: impl FnOnce() -> String, frame: impl FnOnce() -> R) -> R {
    if !on() {
        return frame();
    }
    let start = Instant::now();
    let r = frame();
    let work = start.elapsed();
    let mut stats = STATS.lock().unwrap_or_else(|e| e.into_inner());
    let w = stats.get_or_insert_default().entry(name()).or_insert(Window { work: Vec::new(), starts: Vec::new() });
    w.work.push(work);
    w.starts.push(start);
    r
}

/// Prints the summary (once) and forgets it.
pub fn report() {
    let Some(stats) = STATS.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
    eprintln!("frame stats (ms; work: the app's per frame, gap: between frame starts):");
    for (name, mut w) in stats {
        let mut gaps: Vec<Duration> = w.starts.windows(2).map(|s| s[1] - s[0]).collect();
        w.work.sort();
        gaps.sort();
        let ms = |d: Duration| d.as_secs_f64() * 1e3;
        let pct = |v: &[Duration], p: f64| v.get(((v.len() as f64 - 1.0) * p).round() as usize).map_or(0.0, |d| ms(*d));
        let total: Duration = w.work.iter().sum();
        eprintln!(
            "  {name}: {} frames, work p50 {:.2} p90 {:.2} max {:.2} total {:.0}; gap p50 {:.2} p90 {:.2}",
            w.work.len(),
            pct(&w.work, 0.5),
            pct(&w.work, 0.9),
            pct(&w.work, 1.0),
            ms(total),
            pct(&gaps, 0.5),
            pct(&gaps, 0.9),
        );
    }
}
