//! The benchmark mode's shared half: the scripted, input-free run that
//! stresses the game, the per-frame metric rows, their CSV text and the
//! summary statistics. It reads no clock and touches no files, so it builds
//! and is tested on the host; the 3DS front end (`crates/n3ds`, feature
//! `benchmark`) supplies the timings, memory numbers and the SD card.
//!
//! The run is defined by (seed, frame count, [`Script`]) alone. Every frame
//! runs exactly one simulation tick (no catch-up ticks), so the game does
//! the same work in the same order on every run and every build; only the
//! wall-clock time a frame takes differs. That is what makes two runs
//! comparable. A slow console just takes longer (about 5 minutes at 60 FPS,
//! 10 minutes at 30 FPS).

use std::fmt::Write;

use game::controls::RawInput;
use game::data::Role;
use game::greed::EnemyKind;
use game::time;

use crate::session::Session;

/// Frames (and simulation ticks) in a run: 5 minutes of game time at 60 Hz.
pub const FRAMES: u32 = 18_000;
/// The island seed.
pub const SEED: u32 = 0x4b49_4e47;
/// Game clock speed: 300 s of ticks at 8x is 2400 s, ten 240 s days.
pub const CLOCK_SPEED: f32 = 8.0;
/// Frames between flushes of the buffered rows to the card.
pub const FLUSH_EVERY: u32 = 1800;
/// Frame budgets for the "over" percentages, in milliseconds.
pub const BUDGET_60: f32 = 1000.0 / 60.0;
pub const BUDGET_30: f32 = 1000.0 / 30.0;

/// Half-width of the monarch's patrol around the campfire, in world units.
const PATROL: f32 = 16.0;
/// Frames between the finishing of every construction site.
const BUILD_EVERY: u32 = 900;

/// The column names of a frame row, in [`Row::write_csv`] order.
pub const HEADER: &str = "frame,elapsed_ms,frame_ms,sim_ms,sound_ms,wait_ms,scene_ms,submit_ms,\
gpu_ms,io_ms,day,hour,units,archers,workers,enemies,coins,arrows,lights,draw_items,draws,\
vertices,mem_free_kb,linear_free_kb";

/// What one frame cost and what was on the island during it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Row {
    pub frame: u32,
    /// Since the first frame began.
    pub elapsed_ms: f64,
    /// Since the previous frame began, minus card writes (`io_ms`).
    pub frame_ms: f32,
    /// The simulation tick.
    pub sim_ms: f32,
    /// Sound mixing and cues.
    pub sound_ms: f32,
    /// Between the sound and the frame begin: the vblank / GPU wait.
    pub wait_ms: f32,
    /// Building the frame's draw commands (both screens).
    pub scene_ms: f32,
    /// Ending the frame: flushing and queueing the GPU work.
    pub submit_ms: f32,
    /// What the GPU spent on the previous frame.
    pub gpu_ms: f32,
    /// Card write time since the previous row; excluded from `frame_ms`.
    pub io_ms: f32,
    pub day: u32,
    pub hour: f32,
    pub units: u32,
    pub archers: u32,
    pub workers: u32,
    pub enemies: u32,
    /// Coins lying about or flying.
    pub coins: u32,
    pub arrows: u32,
    /// Fire point lights drawn this frame.
    pub lights: u32,
    /// Items in the frame's draw list.
    pub draw_items: u32,
    pub draws: u32,
    pub vertices: u32,
    /// Free memory in the application region (heap and linear), in KiB (0 where unknown).
    pub mem_free_kb: u32,
    /// Free linear memory, in KiB (0 where unknown).
    pub linear_free_kb: u32,
}

impl Row {
    /// Appends the row's CSV line (with the newline) to `out`.
    pub fn write_csv(&self, out: &mut String) {
        let _ = writeln!(
            out,
            "{},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{},{:.2},{},{},{},{},{},{},{},{},{},{},{},{}",
            self.frame,
            self.elapsed_ms,
            self.frame_ms,
            self.sim_ms,
            self.sound_ms,
            self.wait_ms,
            self.scene_ms,
            self.submit_ms,
            self.gpu_ms,
            self.io_ms,
            self.day,
            self.hour,
            self.units,
            self.archers,
            self.workers,
            self.enemies,
            self.coins,
            self.arrows,
            self.lights,
            self.draw_items,
            self.draws,
            self.vertices,
            self.mem_free_kb,
            self.linear_free_kb,
        );
    }

    /// Fills the entity and clock columns from the session.
    pub fn observe(&mut self, s: &Session) {
        let g = &s.game;
        self.day = g.clock.day;
        self.hour = g.clock.time;
        self.units = g.population.units.len() as u32;
        self.archers = g.population.count(Role::Archer) as u32;
        self.workers = g.population.count(Role::Worker) as u32;
        self.enemies = g.greed.trolls.len() as u32;
        self.coins = g.coins.list.len() as u32;
        self.arrows = g.greed.arrows.len() as u32;
        let (items, lights) = last_draw();
        self.draw_items = items;
        self.lights = lights;
    }
}

#[cfg(feature = "bench")]
mod counters {
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
    static ITEMS: AtomicU32 = AtomicU32::new(0);
    static LIGHTS: AtomicU32 = AtomicU32::new(0);
    pub fn note(items: usize, lights: usize) {
        ITEMS.store(items as u32, Relaxed);
        LIGHTS.store(lights as u32, Relaxed);
    }
    pub fn get() -> (u32, u32) {
        (ITEMS.load(Relaxed), LIGHTS.load(Relaxed))
    }
}
#[cfg(not(feature = "bench"))]
mod counters {
    #[inline(always)]
    pub fn note(_: usize, _: usize) {}
    #[inline(always)]
    pub fn get() -> (u32, u32) {
        (0, 0)
    }
}

/// The renderer reports the frame's draw-list and light counts here (a
/// no-op unless the `bench` feature is on).
#[inline(always)]
pub fn note_draw(items: usize, lights: usize) {
    counters::note(items, lights);
}

/// `(draw-list items, fire lights)` of the last frame drawn (zeros unless
/// the `bench` feature is on).
pub fn last_draw() -> (u32, u32) {
    counters::get()
}

/// Frame-time statistics of a run, over `frame_ms`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Summary {
    pub frames: u32,
    pub total_ms: f64,
    pub avg_ms: f32,
    pub min_ms: f32,
    pub p50_ms: f32,
    pub p95_ms: f32,
    pub p99_ms: f32,
    pub max_ms: f32,
    /// Percent of frames longer than 1/60 s.
    pub over_16_7_pct: f32,
    /// Percent of frames longer than 1/30 s.
    pub over_33_3_pct: f32,
    pub avg_fps: f32,
}

/// The nearest-rank percentile of an ascending slice (`p` in 0..=1).
pub fn percentile(sorted: &[f32], p: f32) -> f32 {
    if sorted.is_empty() {
        return 0.0;
    }
    let rank = (p * sorted.len() as f32).ceil() as usize;
    sorted[rank.clamp(1, sorted.len()) - 1]
}

impl Summary {
    pub fn from_frame_ms(ms: &[f32]) -> Summary {
        if ms.is_empty() {
            return Summary::default();
        }
        let mut sorted = ms.to_vec();
        sorted.sort_by(f32::total_cmp);
        let total: f64 = ms.iter().map(|&m| m as f64).sum();
        let n = ms.len() as f32;
        let over = |limit: f32| ms.iter().filter(|&&m| m > limit).count() as f32 * 100.0 / n;
        Summary {
            frames: ms.len() as u32,
            total_ms: total,
            avg_ms: (total / ms.len() as f64) as f32,
            min_ms: sorted[0],
            p50_ms: percentile(&sorted, 0.50),
            p95_ms: percentile(&sorted, 0.95),
            p99_ms: percentile(&sorted, 0.99),
            max_ms: sorted[sorted.len() - 1],
            over_16_7_pct: over(BUDGET_60),
            over_33_3_pct: over(BUDGET_30),
            avg_fps: (ms.len() as f64 * 1000.0 / total.max(1e-9)) as f32,
        }
    }

    /// The summary file's two lines: header and values.
    pub const CSV_HEADER: &'static str =
        "frames,total_ms,avg_ms,min_ms,p50_ms,p95_ms,p99_ms,max_ms,over_16_7_pct,over_33_3_pct,avg_fps";

    pub fn to_csv(&self) -> String {
        format!(
            "{}\n{},{:.1},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.2},{:.2},{:.2}\n",
            Self::CSV_HEADER,
            self.frames,
            self.total_ms,
            self.avg_ms,
            self.min_ms,
            self.p50_ms,
            self.p95_ms,
            self.p99_ms,
            self.max_ms,
            self.over_16_7_pct,
            self.over_33_3_pct,
            self.avg_fps,
        )
    }
}

/// Buffers rows and their frame times; the front end writes out what
/// [`Recorder::drain_csv`] returns every [`FLUSH_EVERY`] frames and at the
/// end. Every frame gets a row (18000 rows, about 1.5 MB of text).
#[derive(Default)]
pub struct Recorder {
    rows: Vec<Row>,
    frame_ms: Vec<f32>,
}

impl Recorder {
    pub fn new() -> Recorder {
        Recorder {
            rows: Vec::with_capacity(FLUSH_EVERY as usize),
            frame_ms: Vec::with_capacity(FRAMES as usize),
        }
    }

    pub fn push(&mut self, row: Row) {
        self.frame_ms.push(row.frame_ms);
        self.rows.push(row);
    }

    pub fn pending(&self) -> usize {
        self.rows.len()
    }

    /// The buffered rows as CSV lines (no header); empties the buffer.
    pub fn drain_csv(&mut self) -> String {
        let mut out = String::with_capacity(self.rows.len() * 160);
        for r in self.rows.drain(..) {
            r.write_csv(&mut out);
        }
        out
    }

    pub fn summary(&self) -> Summary {
        Summary::from_frame_ms(&self.frame_ms)
    }
}

/// The scripted player and the world stress. Call [`Script::setup`] once,
/// then [`Script::frame`] before every tick.
pub struct Script {
    dir: i8,
    was_day: bool,
    /// Nights begun so far.
    pub nights: u32,
    /// Trolls and squids sent so far.
    pub sent: u32,
}

impl Default for Script {
    fn default() -> Self {
        Self::new()
    }
}

impl Script {
    pub fn new() -> Script {
        Script {
            dir: 1,
            was_day: true,
            nights: 0,
            sent: 0,
        }
    }

    /// Prepares a fresh session: god mode (full purse, hurt-proof monarch,
    /// so the run is not cut short), a fast clock and a crowd around the
    /// campfire: beggars, peasants, workers, archers, farmers and knights.
    pub fn setup(&mut self, s: &mut Session) {
        s.god = true;
        s.paused = false;
        s.debug = false;
        s.game.clock.speed = CLOCK_SPEED;
        let camp = s.game.campfire;
        let crowd = [
            (Role::Beggar, 10),
            (Role::Peasant, 16),
            (Role::Worker, 12),
            (Role::Archer, 14),
            (Role::Farmer, 4),
            (Role::Knight, 4),
        ];
        let mut i = 0;
        for (role, n) in crowd {
            for _ in 0..n {
                // Spread over both sides of the campfire, out to the patrol edge.
                let x = camp + ((i * 7) % 33) as f32 - 16.0;
                s.game.population.spawn(role, x, &mut s.game.rng);
                i += 1;
            }
        }
        s.game.complete_construction(&s.world);
    }

    /// The input for frame `frame` (and the stress applied before it).
    ///
    /// The monarch gallops between `PATROL` units either side of the
    /// campfire, slowing to a walk every third 10 s, holds pay for a third
    /// of the time (paying what he passes: sites, shops, beggars) and taps
    /// the bag every 1.5 s so coins keep flying. Every [`BUILD_EVERY`]
    /// frames all construction finishes (the island keeps growing). Each
    /// night a wave of trolls, tough trolls and squids arrives from both
    /// sides; every third night's wave is twice the size (the engine has no
    /// blood moon, so this stands in for one).
    pub fn frame(&mut self, s: &mut Session, frame: u32) -> RawInput {
        let camp = s.game.campfire;
        let x = s.game.monarch.x;
        if x > camp + PATROL {
            self.dir = -1;
        } else if x < camp - PATROL {
            self.dir = 1;
        }
        if frame > 0 && frame.is_multiple_of(BUILD_EVERY) {
            s.game.complete_construction(&s.world);
        }
        let day = time::is_daytime(s.game.clock.time);
        if self.was_day && !day {
            self.nights += 1;
            self.wave(
                s,
                if self.nights.is_multiple_of(3) {
                    24
                } else {
                    12
                },
            );
        }
        self.was_day = day;
        RawInput {
            direction: self.dir,
            sprint: (frame / 600) % 3 != 2,
            pay: frame % 180 < 60,
            bag_tap: frame.is_multiple_of(90),
        }
    }

    fn wave(&mut self, s: &mut Session, n: u32) {
        let camp = s.game.campfire;
        for i in 0..n {
            let kind = match i % 6 {
                0 | 3 => EnemyKind::ToughTroll,
                5 => EnemyKind::Squid,
                _ => EnemyKind::Troll,
            };
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            let x = camp + side * (20.0 + (i / 2) as f32 * 1.5);
            let g = &mut s.game;
            g.greed.spawn_troll(kind, x, self.nights, false, &mut g.rng);
            self.sent += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(frame: u32, ms: f32) -> Row {
        Row {
            frame,
            elapsed_ms: frame as f64 * 16.0,
            frame_ms: ms,
            hour: 4.5,
            ..Default::default()
        }
    }

    #[test]
    fn a_row_has_one_value_per_column() {
        let mut out = String::new();
        row(3, 16.7).write_csv(&mut out);
        assert!(out.ends_with('\n'));
        assert_eq!(
            out.trim_end().split(',').count(),
            HEADER.split(',').count(),
            "{out}"
        );
        assert!(out.starts_with("3,48.000,16.700,"), "{out}");
        assert!(!HEADER.contains(' ') && !HEADER.contains('\n'));
    }

    #[test]
    fn percentiles_are_nearest_rank() {
        let v: Vec<f32> = (1..=100).map(|n| n as f32).collect();
        assert_eq!(percentile(&v, 0.50), 50.0);
        assert_eq!(percentile(&v, 0.95), 95.0);
        assert_eq!(percentile(&v, 0.99), 99.0);
        assert_eq!(percentile(&v, 1.0), 100.0);
        assert_eq!(percentile(&v, 0.0), 1.0);
        assert_eq!(percentile(&[], 0.5), 0.0);
        assert_eq!(percentile(&[7.0], 0.99), 7.0);
    }

    #[test]
    fn summary_counts_the_budgets_and_the_fps() {
        // 90 frames at 10 ms, 8 at 20 ms, 2 at 40 ms.
        let mut ms = vec![10.0; 90];
        ms.extend([20.0; 8]);
        ms.extend([40.0; 2]);
        let s = Summary::from_frame_ms(&ms);
        assert_eq!(s.frames, 100);
        assert_eq!(s.total_ms, 1140.0);
        assert!((s.avg_ms - 11.4).abs() < 1e-4);
        assert_eq!((s.min_ms, s.p50_ms, s.max_ms), (10.0, 10.0, 40.0));
        assert_eq!(s.p95_ms, 20.0);
        assert_eq!(s.p99_ms, 40.0);
        assert!((s.over_16_7_pct - 10.0).abs() < 1e-4);
        assert!((s.over_33_3_pct - 2.0).abs() < 1e-4);
        assert!((s.avg_fps - 100.0 * 1000.0 / 1140.0).abs() < 1e-3);
        assert_eq!(Summary::from_frame_ms(&[]), Summary::default());
    }

    #[test]
    fn the_summary_csv_matches_its_header() {
        let s = Summary::from_frame_ms(&[16.0, 17.0, 50.0]).to_csv();
        let mut lines = s.lines();
        assert_eq!(lines.next(), Some(Summary::CSV_HEADER));
        assert_eq!(
            lines.next().unwrap().split(',').count(),
            Summary::CSV_HEADER.split(',').count()
        );
        assert_eq!(lines.next(), None);
    }

    #[test]
    fn the_recorder_drains_in_order_and_keeps_the_summary() {
        let mut r = Recorder::new();
        for f in 0..5 {
            r.push(row(f, 10.0 + f as f32));
        }
        assert_eq!(r.pending(), 5);
        let csv = r.drain_csv();
        assert_eq!(csv.lines().count(), 5);
        assert!(csv.lines().nth(4).unwrap().starts_with("4,"));
        assert_eq!(r.pending(), 0);
        assert_eq!(r.drain_csv(), "");
        // Draining doesn't lose the frame times behind the summary.
        assert_eq!(r.summary().frames, 5);
        assert_eq!(r.summary().max_ms, 14.0);
    }
}
