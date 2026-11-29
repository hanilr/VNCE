# Plan: Phase 25 — Research: higher bit depths and sample rates for sound

**Date:** 2026-11-25
**Status:** Research done on 2026-11-29 (the user asked on 2026-11-25 to research whether
higher bit depths can be supported, and started the research on 2026-11-29); the report
is at the end. On 2026-11-29 the user approved recommendations 1, 2 and 3; they were
done the same day (see "Implementation" and "Results" below).

## Goal

Find out whether `vnce_audio` should support sound beyond what it has now, and what it
would cost. This phase is research: it ends with a report and a recommendation, and
code is written only if the user approves it afterwards.

## What vnce has today

- WAV decoding: 8, 16, 24 and 32-bit integer PCM and 32-bit float.
- OGG Vorbis decoding (feature `ogg`).
- The mixer works in 32-bit float (`f32`): about 24 bits of precision, roughly 144 dB
  of dynamic range, more than any output device delivers.
- Output: whatever the device offers through `cpal` (8 to 64-bit integer, 32 and 64-bit
  float, including 24-bit).

## Questions to answer

1. **64-bit float WAV:** decoding it is small work; is it worth it for games?
2. **A 64-bit float mixer:** does mixing many sounds, with effects, ever lose audible
   quality in `f32`? Measure noise and error against an `f64` reference.
3. **Sample rates:** 48 kHz is the usual device rate; what happens with 88.2 / 96 /
   192 kHz files and devices, and how good is the resampling (quality, cost)?
4. **Lossless formats:** FLAC (up to 24-bit and high sample rates) for music without
   OGG's loss; size and decoding cost against OGG.
5. **Dither** when the device takes fewer bits (16-bit) than the mixer has.
6. **What other engines do** (for example Godot, Unity, FMOD, Bevy) and what players can
   hear.

## Steps

1. Measurements and a short report in `docs/` (tables of error, noise, size and CPU
   cost), with a recommendation.
2. The user decides; the approved parts get their own plan steps.

## Dependencies

None for the research; possibly a FLAC decoder (for example `claxon`, Apache-2.0) if
FLAC is approved later.

## Risks / open questions

- "Higher bits" may not be audible in games; the report says so plainly if that is the
  result.

## Report (2026-11-29)

### Short answer

More bits and higher sample rates would not make vnce games sound better: the `f32`
mixer is already exact far below what any output can reproduce. What can be heard in
principle is elsewhere: the **resampling** (linear interpolation) and, in long fades, the
**volume ramps** kept in `f32`. Those two are worth fixing; the rest is not.

### How it was measured

A separate program (not in the repository) used `vnce-audio` 0.4.0 without its output
feature, an `f64` copy of the mixer's algorithm as the reference, and real recordings:
the 20 ring and alarm sounds of Windows (`C:\Windows\Media`, 132 s, 16-bit stereo,
22.05 kHz). Sizes and decoding times used `flacenc` + `claxon` (FLAC) and `vorbis_rs` +
`lewton` (OGG). Release build, the author's laptop (Windows 11), one core. dBFS: decibels
below full scale (0 dBFS is the loudest sample).

### 1. The mixer in `f32` against `f64`

| Case | Signal | Error | Signal / error |
|---|---|---|---|
| One recording, 22.05 → 48 kHz | -30.0 dBFS | -181.5 dBFS | 151.5 dB |
| 32 voices, random volumes, pans, speeds, no fades | -20.7 dBFS | -160.8 dBFS | 140.1 dB |
| 32 voices with fade-ins (up to 2 s) and fade-outs (3 s) | -24.1 dBFS | -98.9 dBFS | 74.8 dB |
| One loop with a 60 s fade-in, 90 s | -31.9 dBFS | -70.9 dBFS | 39.0 dB |
| One recording at -60 dB | -88.9 dBFS | -237.7 dBFS | 148.8 dB |

For scale, 16-bit output has quantization noise at -101.1 dBFS, 24-bit at -149.3 dBFS. The
mixing itself (sums, pans, volumes, the limiter) loses nothing: its error stays 140 dB
or more below the signal. All of the larger errors come from the fades: a voice's level
moves by a tiny step each frame (`level += ramp` in `f32`), and over many frames the
rounding adds up. A 60 s fade-in is at 0.5062 instead of 0.5 halfway and reaches full
volume after about 59 s instead of 60. That is a 0.1 dB difference, not audible on its
own, but it is a real inaccuracy, and the fix is cheap: keep the level in `f64`, or
compute it from the frames since the fade started.

**A 64-bit mixer is not needed.**

### 2. Sample rates and resampling

The mixer converts every sound to the device rate with linear interpolation (the same
step that changes the speed and pitch). Distortion and noise of a sine at -6 dBFS,
converted to 48 kHz (lower is better):

| Source | Tone | Linear (vnce today) | Cubic | Windowed sinc (32 taps) |
|---|---|---|---|---|
| 44.1 kHz | 1 kHz | -62.4 dB | -89.5 dB | -109.3 dB |
| 44.1 kHz | 5 kHz | -33.9 dB | -46.5 dB | -113.1 dB |
| 44.1 kHz | 10 kHz | -20.4 dB | -26.4 dB | -112.1 dB |
| 44.1 kHz | 15 kHz | -11.1 dB | -13.8 dB | -112.1 dB |
| 22.05 kHz | 1 kHz | -50.3 dB | -71.3 dB | -106.4 dB |
| 22.05 kHz | 5 kHz | -20.4 dB | -26.4 dB | -112.1 dB |
| 96 kHz | 1 kHz | -154.9 dB | -154.9 dB | -157.4 dB |

Sounds above 24 kHz in 96 or 192 kHz files cannot be played at 48 kHz and should vanish.
With linear (or cubic) interpolation they fold back into the audible range at almost
their full level:

| Source | Tone | Heard at | Linear | Cubic | Sinc |
|---|---|---|---|---|---|
| 96 kHz | 30 kHz at -9 dBFS | 18 kHz | -9.0 dBFS | -9.0 dBFS | -101.0 dBFS |
| 96 kHz | 40 kHz | 8 kHz | -9.0 dBFS | -9.0 dBFS | -118.9 dBFS |
| 192 kHz | 60 kHz | 12 kHz | -9.0 dBFS | -9.0 dBFS | -117.0 dBFS |

So:

- 44.1 kHz files (the most common rate of game sounds) played on a 48 kHz device get
  false tones from linear interpolation, 20 dB below a 10 kHz tone. Bright sounds
  (cymbals, glass, high synth notes) are where this could be heard.
- 96 / 192 kHz files gain nothing (people hear up to about 20 kHz) and can only lose:
  any ultrasonic content comes back as audible noise. They also take two or four times
  the memory.
- A 48 kHz file on a 48 kHz device at speed 1 is copied exactly.

Cost per voice and output frame: the whole mixer (stereo, linear) 5.9 ns; cubic 4.1 ns
(mono, without the rest of the mixer); a polyphase sinc table with 32 taps 20 ns per
channel (about 6 % of one core for 32 stereo voices at 48 kHz). Converting a sound once
with the sinc takes 58 ms per minute of mono audio.

Other engines: Godot resamples every stream to its mix rate with cubic interpolation;
FMOD's default resampler is linear (cubic and 5-point spline can be chosen); rodio (used
by Bevy's audio) converts with linear interpolation. vnce is in good company, but better
is possible at a small cost.

### 3. Output bits and dither

This machine's default device takes `f32` at 48 kHz (Windows mixes in floating point and
converts itself; the device also offers 8 kHz to 384 kHz and 8 to 64 bits). Devices that
take 16-bit integers (some ALSA devices on Linux) get cpal's conversion, which truncates
toward zero instead of rounding (0.6 of a step becomes 0):

| 1 kHz tone | cpal (truncating): worst harmonic | Rounding: worst harmonic | TPDF dither: worst harmonic | Dither: noise |
|---|---|---|---|---|
| -40 dBFS | -104.9 dBFS | -108.1 dBFS | -140.1 dBFS | -96.3 dBFS |
| -70 dBFS | -102.8 dBFS | -108.9 dBFS | -137.7 dBFS | -96.3 dBFS |
| -85 dBFS | -104.2 dBFS | -106.9 dBFS | -138.0 dBFS | -96.3 dBFS |

Without dither the distortion of quiet sounds stays below -100 dBFS: it would need a
volume of 100 dB SPL or more to be heard over silence. Dither turns it into steady noise
that is louder in total (-96 dBFS). For games neither matters. **No dither is needed.**
Rounding instead of truncating would be a one-line improvement for 16-bit devices, but
it is too small to be worth a change on its own.

### 4. Formats

| Format (the 20 recordings) | Size | Of WAV | Decoding speed |
|---|---|---|---|
| WAV, 16-bit | 11,364 KiB | 100 % | 12,030× real time |
| FLAC (`flacenc` default, decoded by `claxon`) | 3,402 KiB | 30 % | 1,716× real time |
| OGG Vorbis q5 (decoded by `lewton`) | 1,062 KiB | 9 % | 791× real time |
| OGG Vorbis q3 | 774 KiB | 7 % | |

These recordings are 22.05 kHz and compress better than typical music; at 44.1 kHz FLAC
is usually about 50–60 % of WAV. FLAC decodes quickly enough, but it is three or more
times the size of OGG for a difference no one hears in a game. Decoded audio takes 22 MiB
per minute of stereo at 48 kHz in `f32` (44 MiB at 96 kHz).

- **64-bit float WAV:** rare (some editors can export it), about ten lines to decode into
  `f32` like the other WAV kinds. Cheap completeness, no audible gain.
- **FLAC:** would be a `flac` feature with `claxon` (pure Rust, Apache-2.0, not updated
  for years). Only useful for games that want to ship lossless music.

### Recommendations

| # | Change | Gain | Cost | Recommended |
|---|---|---|---|---|
| 1 | Volume ramps (fades) without `f32` drift | Fades end exactly when asked | Small | Yes |
| 2 | Better resampling: sounds whose rate differs from the device's are converted once, on the game thread, with a windowed sinc; speed changes use cubic instead of linear | No false tones from 44.1 kHz files; ultrasonic content removed | Medium (one step) | Yes |
| 3 | 64-bit float WAV decoding | Completeness | Very small | Yes, with 1 or 2 |
| 4 | FLAC (feature `flac`, `claxon`) | Lossless music | Small, one dependency | Only if wanted |
| 5 | `f64` mixer, 96 / 192 kHz output, dither | None audible | Medium | No |

Sources for the other engines: the Godot class reference of
`AudioStreamPlaybackResampled` (docs.godotengine.org), FMOD's `FMOD_DSP_RESAMPLER`
reference, and rodio's `conversions/sample_rate.rs` (docs.rs).

## Implementation (approved 2026-11-29: recommendations 1, 2 and 3)

No new dependencies. Steps, one commit each:

1. **Exact fades and 64-bit float WAV:** a voice's level, target and ramp are kept in
   `f64` (the sample math stays `f32`); `Sound::decode` reads 64-bit float WAV files into
   `f32` samples.
2. **Better resampling:**
   - `Sound::resampled(rate, looping)`: a windowed-sinc converter (Kaiser window, 16 zero
     crossings each side, 256 table phases with linear interpolation between them,
     cutoff at 95 % of the lower Nyquist frequency). Looping sounds wrap around at their
     ends, so the loop seam stays clean. Rates outside 1 kHz – 768 kHz are left to the
     mixer.
   - `Audio::prepare(&sound, looping)` converts a sound to the device rate on the game
     thread and keeps the result while the sound exists; `Audio::play` / `play_with` use
     it, so a 44.1 kHz sound is converted once, at its first play (or earlier with
     `prepare`, for long music during loading).
   - The mixer interpolates with a cubic (Catmull-Rom) curve instead of a line for
     speeds other than 1 and for sounds the mixer still has to convert (`Mixer` used
     without `Audio`); at speed 1 with the right rate, samples are copied exactly.
3. **Docs, measurements again with the new code, changelog, closing.**

## Results (2026-11-29)

- **Step 1** (3d08821): voice levels, targets and ramps in `f64`; a 60 s fade is at 0.5
  after 30 s and ends after 60 s (a test checks it). 64-bit float WAV decodes.
- **Step 2** (e2b4ba5): `Sound::resampled`, `Audio::prepare` (used by `play` /
  `play_with`, a cache of up to 64 converted sounds keyed by the original's samples,
  dropped with the original), the mixer on a Catmull-Rom curve. Measured with the same
  program as the report, against a sine at -6 dBFS:

  | Source | Tone | Mixer before (linear) | Mixer now (cubic) | `Sound::resampled` |
  |---|---|---|---|---|
  | 44.1 kHz | 1 kHz | -62.4 dB | -89.5 dB | -109.3 dB |
  | 44.1 kHz | 10 kHz | -20.4 dB | -26.4 dB | -110.9 dB |
  | 44.1 kHz | 15 kHz | -11.1 dB | -13.8 dB | -108.1 dB |
  | 22.05 kHz | 5 kHz | -20.4 dB | -26.4 dB | -110.9 dB |

  Ultrasonic content after `resampled`: a 30 kHz tone of a 96 kHz file leaves -101 dBFS
  at 18 kHz (before: -9 dBFS), 60 kHz of a 192 kHz file -118 dBFS. Converting a minute
  of stereo 44.1 kHz sound: 82 ms. Mixer cost per voice and frame, old and new builds
  run in turns: 2.6 ns before (linear); now 2.3 ns at the device rate and speed 1 (the
  usual case with `Audio`) and 4.6 ns when it interpolates (about 0.7 % of a core for 32
  voices at 48 kHz).
- **Step 3**: ARCHITECTURE, the sound chapter of the tutorial, the changelog, this
  plan.

Not done, as recommended: FLAC (only if wanted later), an `f64` mixer, higher output
rates, dither.
