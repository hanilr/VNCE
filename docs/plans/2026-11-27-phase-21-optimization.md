# Plan: Phase 21 — Optimization

**Date:** 2026-11-27
**Status:** Done on 2026-11-29 (approved the same day; the user asked on 2026-11-27 to make
Phase 21 an optimization phase; the earlier Phase 21 plan, documentation and publishing,
moved to [Phase 28](2026-11-27-phase-28-docs-and-tutorial.md)). The user approved the
whole phase at once, including the choice of targets from the measurements below.

## Goal

Phase 12 made the terminal output and the CPU drawing faster and Phase 15 made images with
graphics protocols cheap. Everything added since then has never been measured the same
way: the GPU renderer and its readback, lit meshes, the native window, the audio mixer and
the game toolkit of Phase 19 (particles, tweens, path finding, the new widgets). This phase
measures the whole engine again and makes the slow parts faster without changing what is
drawn or heard. Every step is measured before and after, and the numbers are recorded
here, as in Phase 12.

## What it covers

1. **Measurement first:** the `perf` example (`crates/vnce/examples/perf.rs`) gains
   scenarios for the parts that have none yet:
   - GPU: render target readback, `ShaderQuad`, `MeshRenderer` with many meshes, showing a
     GPU picture in the window without a readback;
   - window: cells and images drawn per frame, partial uploads (Phase 20);
   - game toolkit: particles with many particles, A* on large maps, tweens, `ActionMap`
     and `InputState` per update;
   - widgets: `Table`, `List` and `Paragraph` with many rows;
   - audio: mixing many voices, decoding OGG / WAV.
   The showcase benches (`relay -- --bench`, and the same for Isle and Glide where they
   exist) are run too, on the CPU and the GPU. A baseline table goes into this plan.
2. **Optimizations chosen from the measurements:** only the parts that turn out slow are
   changed, the largest costs first. Candidates, to be confirmed by the numbers:
   allocations per frame (reused buffers), copies of whole canvases or vertex data,
   readback waits on the GPU, per-voice work in the mixer, the open list and the maps of
   A*, per-particle work.
3. **The earlier fast paths checked again:** the Phase 12 and Phase 15 scenarios are run
   to see that nothing became slower since then (no regressions).

## Steps (one commit each)

1. Plan details after the first measurements: the baseline table, the chosen targets and
   their order (presented to the user before any optimization starts).
2. New `perf` scenarios (GPU, window, toolkit, widgets, audio) and the baseline.
3. One commit per optimization, each with its numbers before and after; the output (cells,
   pixels, samples) stays the same, checked by the existing tests and, where needed, by a
   comparison with the old implementation.
4. Regression check of the Phase 12 and Phase 15 scenarios and the showcase benches.
5. Docs and closing: numbers in this plan, ARCHITECTURE, CHANGELOG; full checks
   (`cargo build`, `cargo test`, `cargo clippy`, `cargo fmt --check`, also with
   `--no-default-features`).

## Dependencies

None planned. If a measurement shows that a crate would help (for example a faster hash
map), it is proposed to the user first, with the numbers.

## Risks / open questions

- The list of optimizations is only known after step 1; the user approves it then.
- GPU timings vary from run to run (and between the RTX GPU, integrated GPUs and the
  software adapter in CI); they are compared as the best of several interleaved runs.
- Window scenarios need a real window and GPU, so they run locally, not in CI.
- Optimizations may not change the public API; if one would, it is asked first.
- MSRV stays 1.87.

## Baseline (step 1)

Measured on 2026-11-29 on the user's laptop (Windows 11, RTX 5070 laptop GPU, Vulkan),
release builds. Commands:

- `cargo run --release --example perf --features audio,gpu` (terminal, images, canvas,
  scaling, game toolkit, widgets, audio, GPU);
- `cargo test -p vnce-window --release -- --ignored --nocapture perf` (the window
  renderer, a new ignored test);
- `relay`, `isle` and `glide` with `-- --bench` and `-- --bench --cpu`.

New `perf` scenarios, ms per frame (audio: ms per second of sound):

| Scenario | Time |
| --- | ---: |
| 20 000 particles: spawn the dead ones | 0.007 |
| 20 000 particles: update | 0.054 |
| 20 000 particles: draw on 400 × 240 | 0.83 |
| A* 256 × 256 with 25 % walls, corner to corner, 4 neighbors | 2.47 |
| A* 256 × 256, 8 neighbors | 2.81 |
| 10 000 tweens | 0.061 |
| 16 actions × 4 bindings, 3 queries each | 0.004 |
| Table, 1000 rows × 5 columns (built and drawn) | 0.85 |
| List, 1000 rows | 0.22 |
| Paragraph, 12 KB of wrapped text in 200 × 60 | 1.30 |
| Mixer, 32 voices (per second of sound) | 11.0 |
| Mixer, 32 voices at another speed (resampled) | 9.9 |
| Decode WAV, 16-bit stereo (per second of sound) | 0.10 |
| Kitty, every pixel of a 2000 × 1180 picture changes: flush | 19.6 (4.4 MB) |
| Sixel, every pixel changes: flush | 40.9 (4.6 MB) |
| GPU shader + immediate readback, 400 × 240 / 1920 × 1080 | 0.13 / 1.01 |
| GPU shader + pipelined readback, 400 × 240 / 1920 × 1080 | 0.09 / 0.61 |
| 2000 meshes 400 × 240: build the draws / render + readback | 0.10 / 0.71 |

OGG decoding (planned in "What it covers") is not measured: the repository has no OGG file
and nothing in it encodes one; WAV decoding is measured instead.

Window renderer (200 × 60 cells, 16 px font), `build` = time in
`Renderer::render`, `frame` = with the wait for the GPU:

| Scenario | build | frame |
| --- | ---: | ---: |
| Text on all 12 000 cells | 0.58 | 0.70 |
| Picture 400 × 240, every pixel changes | 0.19 | 0.32 |
| Picture 1600 × 960, every pixel changes | 1.11 | 1.36 |
| Picture 1600 × 960, a moving sprite | 1.00 | 1.16 |

Showcase benches, ms per frame (GPU pictures / CPU pictures):

| Display method | Relay | Isle | Glide (world) |
| --- | ---: | ---: | ---: |
| Half blocks | 1.16 / 0.96 | 0.95 / 0.98 | 2.87 (1.86) / 3.45 (2.73) |
| Sextants | 2.57 / 2.46 | 2.28 / 2.31 | 5.66 (2.03) / 6.32 (3.38) |
| Braille | 2.66 / 2.78 | 2.27 / 2.34 | 6.32 (2.98) / 8.24 (5.25) |
| Kitty | 7.02 / 10.02 | 9.32 / 9.90 | 36.06 (14.42) / 48.65 (30.55) |
| Sixel | 14.48 / 21.40 | 15.88 / 27.11 | 36.69 (14.30) / 62.40 (35.85) |

**The earlier fast paths (step 4 done early):** the terminal, image and canvas scenarios
of Phases 12 and 15 were run again. The terminal and image numbers match the Phase 12
and 15 results. The canvas numbers were about 1.6 × slower than the Phase 12 results, so
the Phase 12 commit (`ff6eff1`) was built in a separate worktree and measured on the same
machine the same day: it gives the same numbers as today (for example 200 anti-aliased
lines 2.49 ms then, 2.45 ms now), so nothing became slower; the laptop is slower than on
the day of Phase 12 (power and heat), not the code.

## Chosen targets (step 1)

The largest costs per frame first, then clear waste found while measuring. Each keeps the
output identical (checked by hashes of the output or by the existing tests):

1. **Kitty and iTerm2 encoding** (the largest cost in the benches: a full-screen picture
   that changes every frame costs 9 to 20 ms). Pixels were turned into bytes by pushing
   one pixel at a time, the base64 encoder pushed one byte at a time, and Kitty copied the
   whole base64 payload once more into its chunks. PNG stays the format: on 41 frames of
   the showcases scaled to 2000 × 1180 it was both faster and smaller than zlib (626 ms
   and 36 MB against 967 ms and 56 MB).
2. **The window renderer:** every cell looked up its glyph with a new `String` (12 000
   allocations per frame); picture rows were turned into bytes one pixel at a time.
3. **GPU readback:** the read rows are turned into pixels one pixel at a time; the mesh
   transforms are written into a new buffer every frame.
4. **The mixer:** every output frame asks every voice for one sample; mixing voice by
   voice into the block keeps the work of one voice together (same sums in the same
   order).
5. **Paragraph:** the whole text is wrapped every frame even when only the visible rows
   are drawn.
6. **A\*:** the open list holds wide entries and the cost and parent maps use `usize`.
7. **Particles:** drawing goes through the general rectangle fill for every particle.

Not chosen: `Table` (the time is building 5 000 `Line`s, which the immediate-mode API
asks for; drawing touches only the visible rows), tweens and actions (microseconds),
Sixel (looked at last, see below; it was made fast in Phases 10 and 15), the CPU picture of Glide (example code, not the engine).

## Results

Every optimization was measured with the old build (the commit before it) and the new
one run interleaved, at least twice; the tables give the averages of those runs (the
laptop's speed changed by up to 2 × over the day, so only interleaved numbers are
compared).

### 1. Kitty and iTerm2 encoding

Pixels are turned into bytes in room made up front (`Canvas::to_bytes`), base64 writes
whole groups of three bytes into room made up front, and Kitty encodes each chunk of
the payload straight into the output instead of encoding the whole payload and copying it
into chunks. The output is byte for byte the same: a hash of the Kitty (PNG, zlib and
raw, placed and virtual, opaque and not) and iTerm2 output of 12 showcase frames scaled to
2000 × 1180, and of base64 for lengths 0 to 49, did not change.

| Scenario | Before | After | Speed-up |
| --- | ---: | ---: | ---: |
| Kitty PNG, showcase frame 2000 × 1180 (average of 12) | 11.8 ms | 9.0 ms | 1.31 × |
| Kitty raw RGB, same frames | 15.8 ms | 6.3 ms | 2.5 × |
| Kitty zlib, same frames | 18.1 ms | 15.1 ms | 1.20 × |
| iTerm2, same frames | 11.2 ms | 9.0 ms | 1.24 × |
| `perf` Kitty, every pixel changes: flush | 15.9 ms | 13.4 ms | 1.19 × |
| `perf` Kitty, moving sprite: flush | 2.29 ms | 1.97 ms | 1.16 × |
| Relay `--bench`, Kitty, per frame | 7.30 ms | 6.21 ms | 1.18 × |

The rest of a full Kitty frame is the PNG compression itself (fdeflate, about 5 ms for a
showcase frame); Sixel, measured alongside, did not change.

### 2. The window renderer

The glyph atlas keeps its slots by style and width, then by symbol, so a cell looks its
glyph up with the `&str` it has instead of building a `String` key (12 000 allocations
per frame for a full screen of text). The atlas tests and the renderer's pixel tests
pass unchanged.

| Scenario (`vnce-window` perf test) | Before | After | Speed-up |
| --- | ---: | ---: | ---: |
| Text on all 12 000 cells: build | 0.583 ms | 0.449 ms | 1.30 × |
| Text on all 12 000 cells: frame | 0.815 ms | 0.662 ms | 1.23 × |

Tried and dropped: turning picture rows into bytes in room made up front (as for Kitty)
made the full-change picture slower here (1.38 → 1.52 ms): `extend` with four bytes per
pixel already writes in one pass, and the room has to be zeroed first. The picture
scenarios stay bound by memory: comparing the rows with the last upload and copying them.

### 3. Mesh rendering on the GPU

`MeshRenderer::render` binds the vertex and index buffers only when a draw uses another
mesh than the draw before it, so many draws of the same mesh (instances of a model,
scenery) record far fewer commands. The draws and their order are unchanged; the GPU
tests of `vnce-gpu` and the GPU tests of the showcases pass.

| Scenario (`perf --features gpu`, 400 × 240, same cube) | Before | After | Speed-up |
| --- | ---: | ---: | ---: |
| 500 meshes: render + readback | 0.367 ms | 0.287 ms | 1.28 × |
| 2000 meshes: render + readback | 0.835 ms | 0.551 ms | 1.52 × |

Tried and dropped: keeping the bytes of the transforms between renders instead of a new
buffer every frame (no difference outside the noise, 0.860 → 0.856 ms for 2000 meshes).
The readback's conversion of rows into pixels was left as it is: the readback of a full
HD picture (about 1 ms, 0.6 ms pipelined) is mostly the copy and the wait for the GPU.

### 4. The mixer

`Mixer::render` mixes blocks of 256 frames: each voice adds a whole block to the sums
(`Voice::mix`, with the sound and the pan looked up once) before the next voice. The
sums are made in the same order as before, so the output is bit for bit the same; a new
test compares it with the old frame-by-frame mixer (kept for the test) for mono, stereo
and three channels with looping, resampling, fades and a stop. It still never
allocates (the block's sums are on the stack).

| Scenario (`perf --features audio`, per second of sound) | Before | After | Speed-up |
| --- | ---: | ---: | ---: |
| Mixer, 32 voices | 5.07 ms | 3.75 ms | 1.35 × |
| Mixer, 32 voices at another speed | 5.07 ms | 3.73 ms | 1.36 × |

Blocks alone, with each voice still giving one frame at a time through `Voice::next`,
were 5 % slower; the gain comes from the loop over a voice's frames. (The baseline above
was 11 ms on the slower morning run; the before / after numbers here are interleaved.)

### 5. Paragraph

`Paragraph::render` wraps only the rows it draws (the scroll offset plus the height of the
area); `wrap` stops once that many rows are complete. Rows that are complete never change
later, so they are the same as before; a new test checks every row limit against
wrapping the whole text, with and without wrapping, for widths 1 to 23 and wide
characters. `Paragraph::line_count` still counts every row. The `perf` example gained a
scenario for the case this is for: a 2000-line log drawn from its start (committed
before the change, so both builds measure it).

| Scenario (`perf`) | Before | After | Speed-up |
| --- | ---: | ---: | ---: |
| Paragraph, 140 KB log of 2000 lines | 6.92 ms | 0.383 ms | 18 × |
| Paragraph, 12 KB of wrapped text (63 rows, 58 shown) | 0.847 ms | 0.765 ms | 1.1 × |

### 6. Not changed after a try: A*, particles, Sixel

- **A\*:** an open list of `(estimate, cost, x * height + y)` instead of a pair of
  coordinates (the same order, so the same paths) gave 1.694 → 1.690 ms over five
  interleaved runs: no gain, dropped. A search expands a cell in about 35 ns; a larger
  gain would need another way to break ties between equally good cells, which changes
  which of several shortest paths is found, so it was not done.
- **Particles:** about 41 ns per particle to draw, most of it blending the small squares;
  nothing found that keeps the pixels the same and is clearly faster.
- **Sixel:** the band encoding already runs on several threads; the parts on one thread
  are the histogram and the Floyd–Steinberg dithering, whose result depends on the order
  of the pixels, so splitting them would change the picture.

## Regression check (step 4)

The commit before the phase (`49bc0fa`) and the end of the phase, run interleaved:

- **Phase 12 and 15 scenarios:** the old `perf` example built against the new engine,
  against the old build: terminal and image numbers the same, Kitty with a moving sprite
  2.16 → 2.04 ms. The canvas scenarios were 2 to 3 % slower in the new build in two
  orders of running; the new build with the old `vnce-raster` sources gave the same
  numbers as the new one (within 1 %), so the difference is not in the changed code
  (the drawing code did not change) but in how the two builds are laid out and run.
- **Showcase benches**, ms per frame, old → new (two interleaved runs each):

| Display method | Relay | Isle | Glide GPU | Glide CPU |
| --- | ---: | ---: | ---: | ---: |
| Half blocks | 1.00 → 1.00 | 0.95 → 0.95 | 2.90 → 2.90 | 3.33 → 3.23 |
| Sextants | 2.50 → 2.50 | 2.20 → 2.20 | 4.65 → 4.75 | 4.92 → 4.97 |
| Braille | 2.70 → 2.65 | 2.40 → 2.40 | 4.85 → 4.95 | 5.50 → 5.43 |
| Kitty | 7.75 → 6.40 | 9.90 → 8.50 | 28.70 → 28.25 | 32.15 → 31.38 |
| Sixel | 15.10 → 14.95 | 16.90 → 17.00 | 29.20 → 30.25 | 35.78 → 36.35 |

(Glide CPU: two runs with the new build first.) Nothing became slower beyond the
run-to-run variation; Kitty is 1.16 to 1.21 × faster in Relay and Isle. Glide's Kitty
frames gain little: most of a frame there is its own world picture and the PNG
compression of a picture that changes everywhere.

## Summary

| Part | Scenario | Before | After |
| --- | --- | ---: | ---: |
| Kitty / iTerm2 | Full-screen showcase frame, Kitty PNG | 11.8 ms | 9.0 ms |
| Kitty | Relay `--bench` per frame | 7.30 ms | 6.21 ms |
| Window | A full screen of text, build | 0.583 ms | 0.449 ms |
| GPU | 2000 draws of one mesh | 0.835 ms | 0.551 ms |
| Audio | 32 voices, per second of sound | 5.07 ms | 3.75 ms |
| Widgets | Paragraph, 2000-line log | 6.92 ms | 0.383 ms |

No dependency was added and the public API did not change. Checks: `cargo build`,
`cargo test`, `cargo clippy` (also with `--no-default-features`, and `vnce-window`
without `gamepad`) and `cargo fmt --check`.
