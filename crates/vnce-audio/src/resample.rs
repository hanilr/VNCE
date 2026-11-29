//! Sample rate conversion with a windowed sinc: [`Sound::resampled`](crate::Sound::resampled).
//!
//! Each output sample is a weighted sum of the source samples around it. The weights are
//! a sinc (the ideal low-pass filter) cut off at 95 % of the lower of the two Nyquist
//! frequencies, narrowed by a Kaiser window to 16 zero crossings on each side. They are
//! computed once per conversion for 256 positions between two source samples, and
//! interpolated linearly between those. Measured on a 10 kHz tone converted from 44.1 to
//! 48 kHz, distortion and noise stay more than 100 dB below the tone (linear
//! interpolation: 20 dB), and sounds above the new Nyquist frequency are removed instead
//! of folding back into the audible range.

/// Zero crossings of the sinc on each side.
const ZEROS: f64 = 16.0;
/// Positions between two source samples with precomputed weights.
const PHASES: usize = 256;
/// The Kaiser window's shape: about 90 dB of stop-band attenuation.
const BETA: f64 = 9.0;
/// Where the pass band ends, as a part of the lower Nyquist frequency.
const PASS: f64 = 0.95;
/// The narrowest cutoff, as a part of the source's Nyquist frequency: it bounds the
/// number of weights when a rate is divided by more than this.
const MIN_CUTOFF: f64 = 1.0 / 16.0;

/// The weights of every phase.
struct Kernel {
    /// Weights on each side of the output position.
    half: usize,
    /// `PHASES + 1` rows of `2 * half` weights.
    weights: Vec<f32>,
}

impl Kernel {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        reason = "weights and their small counts"
    )]
    fn new(ratio: f64) -> Self {
        let cutoff = (ratio.min(1.0) * PASS).max(MIN_CUTOFF);
        // How far the weights reach, in source samples.
        let reach = ZEROS / cutoff;
        let half = reach.ceil() as usize;
        let len = 2 * half;
        let norm = bessel_i0(BETA);
        let mut weights = vec![0.0; (PHASES + 1) * len];
        for (phase, row) in weights.chunks_exact_mut(len).enumerate() {
            let fraction = phase as f64 / PHASES as f64;
            for (k, weight) in row.iter_mut().enumerate() {
                // Distance of this tap's source sample from the output position.
                let x = k as f64 - (half as f64 - 1.0) - fraction;
                let r = x / reach;
                if r.abs() >= 1.0 {
                    continue;
                }
                let arg = std::f64::consts::PI * x * cutoff;
                let sinc = if arg == 0.0 { 1.0 } else { arg.sin() / arg };
                let window = bessel_i0(BETA * (1.0 - r * r).sqrt()) / norm;
                *weight = (cutoff * sinc * window) as f32;
            }
        }
        Self { half, weights }
    }
}

/// The modified Bessel function of the first kind, order zero (for the Kaiser window).
fn bessel_i0(x: f64) -> f64 {
    let quarter = x * x / 4.0;
    let (mut sum, mut term) = (1.0, 1.0);
    for k in 1..64_u32 {
        term *= quarter / f64::from(k * k);
        sum += term;
        if term < sum * 1e-17 {
            break;
        }
    }
    sum
}

/// Converts interleaved `samples` with `channels` channels from `from` to `to` frames per
/// second. Looping sounds wrap around at their ends; others are silent outside.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    clippy::cast_possible_wrap,
    reason = "frame indices of a sound and weights"
)]
pub(crate) fn resample(
    samples: &[f32],
    channels: usize,
    from: u32,
    to: u32,
    looping: bool,
) -> Vec<f32> {
    let frames = samples.len() / channels;
    let ratio = f64::from(to) / f64::from(from);
    let out_frames = (frames as f64 * ratio).round() as usize;
    let kernel = Kernel::new(ratio);
    let len = 2 * kernel.half;
    let mut out = Vec::with_capacity(out_frames * channels);
    let mut weights = vec![0.0_f32; len];
    let mut sums = vec![0.0_f32; channels];
    for n in 0..out_frames {
        let position = n as f64 / ratio;
        let index = position.floor();
        let phase = (position - index) * PHASES as f64;
        let row = (phase as usize).min(PHASES - 1);
        let t = (phase - row as f64) as f32;
        let (a, b) = (
            &kernel.weights[row * len..(row + 1) * len],
            &kernel.weights[(row + 1) * len..(row + 2) * len],
        );
        for ((weight, &a), &b) in weights.iter_mut().zip(a).zip(b) {
            *weight = a + (b - a) * t;
        }
        let first = index as isize - (kernel.half as isize - 1);
        sums.fill(0.0);
        let inside = first >= 0 && first as usize + len <= frames;
        if inside {
            let start = first as usize * channels;
            let source = &samples[start..start + len * channels];
            // Mono and stereo (every sound the mixer keeps) with sums in registers.
            match channels {
                1 => {
                    sums[0] = source.iter().zip(&weights).map(|(s, w)| s * w).sum();
                }
                2 => {
                    let (mut left, mut right) = (0.0, 0.0);
                    for (frame, &weight) in source.chunks_exact(2).zip(&weights) {
                        left += frame[0] * weight;
                        right += frame[1] * weight;
                    }
                    sums[0] = left;
                    sums[1] = right;
                }
                _ => {
                    for (frame, &weight) in source.chunks_exact(channels).zip(&weights) {
                        for (sum, &sample) in sums.iter_mut().zip(frame) {
                            *sum += sample * weight;
                        }
                    }
                }
            }
        } else {
            for (k, &weight) in weights.iter().enumerate() {
                let at = first + k as isize;
                let frame = if looping {
                    at.rem_euclid(frames as isize) as usize
                } else if at >= 0 && (at as usize) < frames {
                    at as usize
                } else {
                    continue;
                };
                let source = &samples[frame * channels..(frame + 1) * channels];
                for (sum, &sample) in sums.iter_mut().zip(source) {
                    *sum += sample * weight;
                }
            }
        }
        out.extend_from_slice(&sums);
    }
    out
}
