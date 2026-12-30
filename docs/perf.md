# Performance

Profiling results and entity-cap decisions (Phase 3–4).

## Measuring

The `profile` feature drives `game::prof` marks; the in-game debug overlay
(SELECT) shows the top five per tick. A synthetic stress benchmark stands in
for a mid-game kingdom, since the converted assets stay local:

```
cargo test -p game --features profile --release --test perf -- --nocapture
```

It builds a `WorldData` from defaults, injects 40 sites under construction,
24 builders, 24 marked trees, 150 loose coins and a 400-coin purse (a ~300
coin pile), then ticks 600 times plus a burst phase that pays and picks up
10 coins every second. Numbers are host-relative; the ARM11 at 268 MHz runs
the same code far slower: an Old 3DS XL measured 3.4 ms per tick early in a
new game, where this host averages ~0.03 ms, so budget roughly 100× (the
old 6–10× estimate was far off). One tick must fit the
16.7 ms frame alongside rendering (up to 4 catch-up ticks per frame).

## Benchmark build (3DS)

A repeatable, input-free stress run for comparing frame times between two
builds on the same console. It is a build-time feature; a normal build
contains none of it.

```
cd crates/n3ds
cargo 3ds build --release --features benchmark
```

(with the usual devkitPro environment, see the README). Copy the `.3dsx` to
the card and start it. For comparable numbers use the same console, the 3D
slider off, and the same battery/charging state; run each build more than
once (the console's own background activity adds noise).

### What it does

Skips saves entirely (no slot or unlocks file is read or written) and starts
a fresh Land One with a fixed seed (`scene::bench::SEED`). Setup
(`scene::bench::Script`) puts god mode on (full purse, unhurt monarch), the
game clock at 8x, and 60 citizens around the campfire (10 beggars, 16
peasants, 12 workers, 14 archers, 4 farmers, 4 knights), and finishes the
construction sites. Then, for **18000 frames, one simulation tick each**:

- The monarch gallops (walks for every third 10 s) between 16 units either
  side of the campfire, holds pay a third of the time (sites, shops, beggars)
  and taps the bag every 1.5 s, so coins keep flying and the purse pile moves.
- Every 15 s all construction is finished, so the island keeps growing.
- At 8x the 300 s of ticks make ten game days, so ten nights. Each night
  brings a wave of 12 trolls, tough trolls and squids from both sides, every
  third night 24. The engine has no blood moon; the larger wave stands in. The
  normal director waves come on top.
- Water, ground-light columns and the point lights of every torch and fire
  burn as in play.

Why frames and not seconds: with exactly one tick per frame (no catch-up
ticks) the game does the same work in the same order on every run and every
build, so only the time a frame takes differs and two runs compare frame for
frame. The price is that wall time follows the frame rate: 5 minutes at 60
FPS, about 10 at 30. A run still going after 20 minutes is cut short (marked
in the summary file). Leaving through HOME also ends it early, with the data
so far.

Not covered: autosave stalls (saving is off), the pause menu, the map, and
the sound's real SD streaming beyond what the island triggers. There are no
particles in the engine to count; `arrows` and `coins` are the moving
objects.

`--features benchmark-authored` is the same build with the authored animation data
loaded on any model (a normal build loads it only on a New 3DS), to measure what it costs an Old 3DS.
Put `animation.bin` in the romfs first; the CSV header then says `authored=true`.

### Output

Set `KINGDOM_BUILD` to the commit when you build (for example
`KINGDOM_BUILD=$(git rev-parse --short HEAD) cargo 3ds build --release --features benchmark`),
so the CSV header records which build produced it (`# build=`); it says `unknown` otherwise.

Files go to `sdmc:/3ds/kingdom-3ds/bench/`, the same folder the saves use:
`run-NNN.csv` (frame rows) and `run-NNN-summary.csv` (header and one row), `NNN` counting up from the
first free number. The CSV starts with `#` metadata lines (version, frames,
seed, clock speed, whether the console is a New 3DS, and whether the authored
animation data was loaded), then the header, then
one row per frame. Rows are buffered in memory and appended to the card every
1800 frames and at the end, so a crash keeps everything up to the last
flush. A flush takes time; it is left out of the next frame's `frame_ms` and
shown in its `io_ms` (the stats ignore it).

| column | meaning |
| ------ | ------- |
| `frame` | frame index, from 0 |
| `elapsed_ms` | since the first frame |
| `frame_ms` | since the previous frame, minus `io_ms` |
| `sim_ms` | the simulation tick |
| `sound_ms` | sound mixing and cues |
| `wait_ms` | from the sound to the frame begin: the vblank / GPU wait |
| `scene_ms` | building the draw commands for both screens |
| `submit_ms` | ending the frame: flush and queueing the GPU work |
| `gpu_ms` | GPU time of the previous frame |
| `io_ms` | card write time of the previous flush |
| `day`, `hour` | game day (from 0) and hour of day |
| `units`, `archers`, `workers` | citizens |
| `enemies`, `arrows` | trolls (all kinds) and arrows in flight |
| `coins` | coins lying about or flying |
| `lights` | fire point lights this frame |
| `draw_items` | items in the frame's draw list |
| `draws`, `vertices` | draw calls and vertices this frame |
| `mem_free_kb`, `linear_free_kb` | free application memory (heap and linear together) and free linear heap; sampled every 30 frames and held between |

The phases are the same marks the debug overlay averages; `frame_ms` is the
whole frame, so `frame_ms` is roughly `sim + sound + wait + scene + submit`
plus whatever the loop itself costs. The summary file has the frame count,
total ms, avg / min / p50 / p95 / p99 / max `frame_ms` (nearest-rank
percentiles), the percent of frames over 16.7 ms and over 33.3 ms, and the
average FPS.

### Comparing runs

```
python3 -I tools/bench_compare.py run-001.csv                 # one run
python3 -I tools/bench_compare.py baseline.csv candidate.csv  # A -> B
```

It prints each run's summary and phase averages, then the change from A to B
in avg / p50 / p95 / p99 / max frame ms and FPS. Avg, p95 or p99 more than 5%
slower (`--threshold N` changes it) is flagged `REGRESSION` and the exit
status is 1.

### Tests

The script, the CSV and the statistics are in `scene::bench` and run on the
host: `cargo test -p scene bench`, and `cargo test -p regress --test bench`
(determinism, patrol, crowd and waves on a synthetic island). The timings
and the card need a console; the host tests can't say how fast it runs.

## 2026-11-06 results

| metric                  | before      | after       |
| ----------------------- | ----------- | ----------- |
| tick avg                | 0.539 ms    | 0.18 ms     |
| burst worst tick        | 2.589 ms    | 0.6–0.7 ms  |
| bag share of tick       | 97.6%       | ~70%        |
| o3ds estimate, worst    | ~26 ms      | ~4.7 ms     |

(Run-to-run spread on the bench host is a few tenths of the burst number;
the ratios are the stable part.)

Before, the purse pile dominated every tick and spiked 26 ms (o3ds) on any
payment or pickup — the reported stutter while builders build or coins fly.
Per system after (`ms/tick`, stress benchmark): bag_solve 0.11, bag_events
0.04, bag_sweep 0.02, coins 0.005, population 0.002, everything else under
0.002.

### What changed

- `bag.rs`: spending and spilling woke **every** coin in the purse; now only
  the neighbours of the hole fall asleep/wake, like a Box2D island. The warm
  start left a `BTreeMap` node per contact per step — a sorted flat `Vec`
  now, and the contact and sweep-order buffers are reused across ticks.
  (A 1/30 s solve every other tick was tried and reverted: see "Purse step
  size" below.)
- `coins.rs`: each free coin scanned every grabber twice (dropper check plus
  taker search); one fused pass now, coins too high to touch anyone skip it,
  and grabbed coins find their purse through a sorted `Who` index instead of
  a linear scan (coins × units is exactly the many-coins-at-once spike).
- `state.rs`: a builder's hammer stroke used to mark the payables dirty, so
  the whole payable list rebuilt at up to 60 Hz while any crew worked.
  Refreshes now happen when a site finishes or is paid for.
- `units/mod.rs`: `reassign_work` counted busy workers per site by scanning
  all units per site (sites × units, once a second); one pass tallies them
  now. The night-shelter check looks its target up by binary search instead
  of a linear scan of every object, per worker per tick.

### On-hardware retest checklist

- The purse pile still tumbles believably (drop into a fat purse, pay
  things, watch the brim overflow).
- No new jitter in a 300-coin pile; coins still spill when heaped past the
  brim.
- Paying several walls in a row no longer drops frames (watch the debug
  overlay's `sim` number during a building spree).
- The `bag_solve` / `bag_sweep` marks show in the debug overlay's top five
  only while the pile is awake.

### Ground light (render)

`draw_ground_light` drew 3 px additive columns per fire in three bands, up
to ~255 quads per fire, and the 3D right eye draws them again. The lights
are now summed into one row of columns and each column is a single
gradient quad, so the cost is capped near 134 quads. Frame bench
(`cargo run --release -p extract --example bench -- assets <island> 600`),
busiest frame: 1173 → 607 quads on island 0, 1127 → 607 on island 2.

### 3DS renderer and build

- `gpu.rs`: translucent quads go straight into the linear vertex buffer as
  they arrive (runs of equal state recorded as ranges); only the opaque
  pass, which regroups by page, is still collected and copied at flush.
- `prof`: marks are skipped unless the debug overlay is up.
- Vertices are 28 bytes of floats (x, y, draw order, stereo depth, texture
  coordinates, colour). A 16-byte fixed-point format was tried in #29 and
  reverted: on the Old 3DS XL the scripted benchmark fell from 55.9 fps to
  38.5 (scene CPU 8.1 → 10.6 ms, 2026-12-18), and with floats it ran at 56.5
  fps again (2026-12-21, one run, same route and seed). Quads wholly off
  screen are still skipped before they reach the vertex buffer.
- Old 3DS XL, build `b91365a` (float vertices, write-behind save and
  culling; `KINGDOM_BUILD=b91365a`), scripted benchmark with the same route
  and seed as the 59f024c baseline: two runs on 2026-12-29 gave 56.36 and
  56.56 fps, against 55.89 for the baseline. p95 frame time fell from 32.10
  ms to 19.61 and 17.22 ms; the 2026-12-21 float run also measured 17.19 ms,
  so the shift repeats across float-vertex runs, but its cause is not yet
  isolated (the baseline differs from this build in more than the vertex
  format). p99 (33.6 ms), the share of frames over 33.3 ms (about 3%) and
  the worst frame (670–706 ms in every run) did not change. Two runs of one
  build on one console: the fps difference (about 1%) is within noise.
- `codegen-units = 1` in the 3DS release profile. `opt-level` 2 or `"s"`
  against 3 is still worth measuring on hardware (16 KB I-cache).

On-hardware check: sprites, glows, fades and the water reflection draw as
before (X still toggles painter's order), in 2D and with the 3D slider up;
compare the overlay's `draw`/`end` numbers with the previous build.

### Purse step size

The pile once solved one 1/30 s step every other tick to halve its cost.
On an Old 3DS the coins visibly jittered: at that step a resting pile
never stops rocking, so it never sleeps. Measured with
`cargo run --release -p extract --example bagjitter` (real purse from
`assets/world.bin`; 20 s to settle, then 10 s watched):

| purse | 1/30 s every other tick | 2 × 1/120 s every tick |
| ----- | ----------------------- | ---------------------- |
| 20 coins | 13 awake, moves every solve, 13 µs/tick | all asleep, 0.1 µs/tick |
| 60 coins | 56 awake, 82 µs/tick | 7 awake, 34 µs/tick |
| 150 coins | 120 awake, 283 µs/tick | 73 awake, 335 µs/tick |

Only while coins pour in is the 1/120 s step dearer (about 2×). It is the
current setting; the `a_settled_pile_sleeps_and_holds_still` test fails
with either longer step.

(The 150-coin row was a bench artifact: the purse only holds 60–80 coins,
and the bench re-asked for every spilled coin, so it measured a pile that
never stopped overflowing. In the game a spill leaves the wallet; the bench
now does the same.)

### Purse sleeping

Even so, a full purse never quite slept: thousands of coins fell asleep and
woke again every 10 s. The wake test (an awake coin moving faster than
`WAKE_SPEED`, 0.05, wakes a sleeping one it touches) ran after gravity was
integrated, and one 1/120 s substep of gravity is 0.075. So any awake coin
merely resting on a sleeping one woke it, every substep. The test now
takes that substep's gravity back out. Same bench, settled pile, purse
filled until everything has dropped in and settled 20 s:

| asked → kept | before | after |
| ------------ | ------ | ----- |
| 60 → 58–59 | 67.6 µs/tick, 14.5 awake, moving in 304/600 frames | 0.3 µs/tick, 0 awake, still |
| 150 → 72–73 | 219.6 µs/tick, 45.0 awake, moving in 542/600 frames | 0.4 µs/tick, 0 awake, still |
| 300 → 77 | 90.0 µs/tick, 17.4 awake, moving in 351/600 frames | 0.5 µs/tick, 0 awake, still |

Filling (while coins drop in) got 17–40% cheaper too (60: 90 → 75 µs,
300: 286 → 169 µs). Waking a settled pile by hand and letting it resettle
moves its coins by at most 0.065 units (mean ≤ 0.011, a coin is 0.094
tall), so nothing was left hanging in the air by the stricter test; it
sleeps again completely. Test: `bag::tests::a_full_purse_sleeps` (fails
with the old wake test).

The stress test (`--test perf`) doesn't see this: its 400-coin purse is
still pouring in for all 600 ticks, so the pile is never settled there.

### Draw list sort

`scene::top::draw_list` was ~7 µs a frame on the bench host (~220 items),
4.1 µs of it a stable sort comparing `(layer, order, z)` tuples. Each key
now packs into one integer that orders the same way (`sort_key`; a test
checks it against the tuple compare, including ±0.0 and infinities), with
the push index as tie-break so equal keys keep their order, and plain
integers are sorted unstably: sort 2.2 µs, list 5.0 µs per frame.

### Known remaining costs

- `draw_list` still allocates its list (now pre-sized) and the sort keys
  every frame; reusing buffers would need scratch space on `Session`
  (it's drawn through `&Session`).
- Filling the purse: while 60–80 coins pour in (about 10 s at one per
  0.15 s), the pile costs ~75–170 µs/tick on the host, most of it
  `bag_solve`. Only the Old 3DS can say what that is there; watch the
  overlay's `sim` while a big bag of coins drops in.
- Autosave writes the SD card synchronously. On an Old 3DS XL with a 57 KB
  save (2026-11-13), the write takes 119 ms (tmp file, fsync, FAT renames)
  out of 125 ms per autosave, and that one frame pulls the 30-frame FPS
  average down to about 24 at dawn. The write now runs on a thread on the
  second CPU core (`scene::write_behind`, `crates/n3ds/src/syscore.rs`),
  with the same tmp file and renames, so a readable copy is kept at every
  step. "Game saved" shows once the card has the save. Not yet measured on
  hardware: check that the dawn frame no longer stalls. The scripted
  benchmark does not autosave, so its fps numbers say nothing about this
  writer's effect on the stall.
- Night runs slower than day. On the same console FPS was about 28 at
  night (high 44.6) and rose steadily toward morning. The night lighting
  (torch and campfire point lights, ground light columns) is the likely
  cost; profile the render with the overlay at night.
- Frame pacing on the Old 3DS XL (2026-11-15, extended play): FPS ranged
  from about 26 to 58. Thirty is playable, but the drops from the 50s feel
  worse than a steady 30, and the longer the session the more it stands out.
  The pause menu's 30 FPS button now caps it (every second vblank, the
  simulation tick unchanged); hardware-tested on the Old 3DS XL and a clear
  improvement in feel. Raising the uncapped frame rate is still open.
