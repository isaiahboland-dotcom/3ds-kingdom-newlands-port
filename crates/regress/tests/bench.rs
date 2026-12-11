//! The benchmark script (`scene::bench`) on a synthetic island: it must be
//! deterministic, cross the island, populate it and bring nights with waves.
//! (The CSV and statistics have unit tests in `scene`.)

use game::progress::Progress;
use regress::sim::state_hash;
use regress::worlds;
use scene::bench::{Script, CLOCK_SPEED, FRAMES, SEED};
use scene::session::Session;

/// Runs the script for `frames` frames, one tick each; returns the final
/// state hash, the monarch's x range, the script and the session.
fn run(frames: u32) -> (u64, (f32, f32), Script, Session) {
    let mut s = Session::new(worlds::world(0), 0, SEED, Progress::default());
    s.game.level.left = worlds::LEFT;
    s.game.level.width = worlds::WIDTH;
    let mut script = Script::new();
    script.setup(&mut s);
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for f in 0..frames {
        let raw = script.frame(&mut s, f);
        s.step_ticks(raw, 1);
        lo = lo.min(s.game.monarch.x);
        hi = hi.max(s.game.monarch.x);
    }
    (state_hash(&s.game), (lo, hi), script, s)
}

#[test]
fn the_script_is_deterministic() {
    let a = run(2500);
    let b = run(2500);
    assert_eq!(a.0, b.0);
}

#[test]
fn the_script_patrols_populates_and_sends_waves() {
    // Two game days at the benchmark's clock speed, with a night in them.
    let frames = (2.0 * 240.0 / CLOCK_SPEED * 60.0) as u32;
    assert!(frames < FRAMES);
    let (_, (lo, hi), script, s) = run(frames);
    let camp = s.game.campfire;
    assert!(lo < camp - 10.0 && hi > camp + 10.0, "patrol {lo}..{hi}");
    assert!(s.game.population.units.len() >= 60);
    assert!(s.game.clock.day >= 1, "day {}", s.game.clock.day);
    assert!(script.nights >= 1 && script.sent >= 12);
    assert!(!s.game.game_over);
}
