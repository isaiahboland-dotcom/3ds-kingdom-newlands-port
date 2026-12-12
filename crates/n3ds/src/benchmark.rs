//! Benchmark mode (cargo feature `benchmark`): the scripted run of
//! `scene::bench`, timed per frame and written to
//! `sdmc:/3ds/kingdom-3ds/bench/run-NNN.csv` (+ `run-NNN-summary.csv`).
//! The main loop calls [`Bench::input`] before each tick and
//! [`Bench::end_frame`] after each frame; see docs/perf.md.

use std::fs::OpenOptions;
use std::io::Write;
use std::time::{Duration, Instant};

use game::controls::RawInput;
use scene::bench::{self, Recorder, Row, Script, Summary};
use scene::session::Session;

use crate::{gpu, SD_DIR};

/// Frames between samples of the memory numbers (a system call each).
const MEM_EVERY: u32 = 30;
/// A run that has taken this long is cut short (a console stuck at a few
/// FPS would otherwise run for an hour).
const MAX_WALL: Duration = Duration::from_secs(20 * 60);

/// Where the phases of one frame ended, as the main loop timed them.
pub struct Phases {
    pub sim_ms: f32,
    pub sound_ms: f32,
    pub wait_ms: f32,
    pub scene_ms: f32,
    pub submit_ms: f32,
    /// When the frame was queued (after `gpu.end()`).
    pub end: Instant,
}

pub struct Bench {
    script: Script,
    rec: Recorder,
    csv: String,
    summary: String,
    started: Instant,
    prev_end: Instant,
    frame: u32,
    /// Card write time not yet shown in a row.
    io_pending: Duration,
    mem: (u32, u32),
    /// Writing failed (no card?): the run goes on without a file.
    write_failed: bool,
    /// Stopped by the wall-clock cap or the user, not by the frame count.
    cut_short: bool,
}

fn next_run() -> (String, String) {
    let dir = format!("{SD_DIR}/bench");
    let _ = std::fs::create_dir_all(&dir);
    let mut n = 1u32;
    while std::path::Path::new(&format!("{dir}/run-{n:03}.csv")).exists() {
        n += 1;
    }
    (
        format!("{dir}/run-{n:03}.csv"),
        format!("{dir}/run-{n:03}-summary.csv"),
    )
}

fn append(path: &str, text: &str) -> bool {
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .and_then(|mut f| f.write_all(text.as_bytes()))
        .is_ok()
}

impl Bench {
    /// Sets the (fresh) session up for the run and opens the CSV.
    pub fn new(s: &mut Session, authored: bool) -> Bench {
        let (csv, summary) = next_run();
        let mut new3ds = false;
        let _ = unsafe { ctru_sys::APT_CheckNew3DS(&mut new3ds) };
        let head = format!(
            "# kingdom-3ds benchmark\n# version={}\n# build={}\n# frames={} seed={} clock_speed={}\n# new3ds={} authored={}\n{}\n",
            env!("CARGO_PKG_VERSION"),
            option_env!("KINGDOM_BUILD").unwrap_or("unknown"),
            bench::FRAMES,
            bench::SEED,
            bench::CLOCK_SPEED,
            new3ds,
            authored,
            bench::HEADER,
        );
        let write_failed = !append(&csv, &head);
        let mut script = Script::new();
        script.setup(s);
        let now = Instant::now();
        Bench {
            script,
            rec: Recorder::new(),
            csv,
            summary,
            started: now,
            prev_end: now,
            frame: 0,
            io_pending: Duration::ZERO,
            mem: (0, 0),
            write_failed,
            cut_short: false,
        }
    }

    /// The scripted input for this frame (the player's is ignored).
    pub fn input(&mut self, s: &mut Session) -> RawInput {
        s.debug = false;
        s.paused = false;
        self.script.frame(s, self.frame)
    }

    /// Records the frame; true once the run is over.
    pub fn end_frame(&mut self, s: &Session, gpu: &gpu::Gpu, p: &Phases) -> bool {
        if self.frame.is_multiple_of(MEM_EVERY) {
            self.mem = unsafe {
                (
                    ctru_sys::osGetMemRegionFree(ctru_sys::MEMREGION_APPLICATION) / 1024,
                    ctru_sys::linearSpaceFree() / 1024,
                )
            };
        }
        let io = std::mem::take(&mut self.io_pending);
        let ms = |d: Duration| d.as_secs_f32() * 1000.0;
        let mut row = Row {
            frame: self.frame,
            elapsed_ms: (p.end - self.started).as_secs_f64() * 1000.0,
            // The card writes of the previous flush don't count.
            frame_ms: ms((p.end - self.prev_end).saturating_sub(io)),
            sim_ms: p.sim_ms,
            sound_ms: p.sound_ms,
            wait_ms: p.wait_ms,
            scene_ms: p.scene_ms,
            submit_ms: p.submit_ms,
            gpu_ms: gpu.gpu_ms(),
            io_ms: ms(io),
            draws: gpu.draws,
            vertices: gpu.vertices() as u32,
            mem_free_kb: self.mem.0,
            linear_free_kb: self.mem.1,
            ..Default::default()
        };
        row.observe(s);
        self.rec.push(row);
        self.prev_end = p.end;
        self.frame += 1;
        let over = self.frame >= bench::FRAMES;
        self.cut_short = !over && p.end - self.started > MAX_WALL;
        if self.frame.is_multiple_of(bench::FLUSH_EVERY) && !over {
            self.flush();
        }
        over || self.cut_short
    }

    /// Writes the buffered rows; the time it takes is kept out of the
    /// next frame's time and shown in its `io_ms`.
    fn flush(&mut self) {
        let t = Instant::now();
        let text = self.rec.drain_csv();
        if !self.write_failed {
            self.write_failed = !append(&self.csv, &text);
        }
        self.io_pending = t.elapsed();
    }

    /// Writes what's left and the summary file. Also runs when the loop is
    /// left early (HOME): the run is then marked as cut short.
    pub fn finish(&mut self) {
        self.flush();
        let done = self.frame >= bench::FRAMES;
        let mut text = self.rec_summary().to_csv();
        if !done {
            text = format!("# cut short after {} frames\n{text}", self.frame);
        }
        if !self.write_failed {
            append(&self.summary, &text);
        }
    }

    fn rec_summary(&self) -> Summary {
        self.rec.summary()
    }
}
