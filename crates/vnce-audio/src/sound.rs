//! Decoded audio: [`Sound`].

use std::fmt;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

/// Audio samples in memory, ready to play: mono or stereo, any sample rate (the mixer
/// converts it). Cloning is cheap: the samples are shared.
#[derive(Clone, PartialEq)]
pub struct Sound {
    samples: Arc<[f32]>,
    channels: u16,
    sample_rate: u32,
}

impl fmt::Debug for Sound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sound")
            .field("channels", &self.channels)
            .field("sample_rate", &self.sample_rate)
            .field("frames", &self.frames())
            .finish_non_exhaustive()
    }
}

impl Sound {
    /// A sound from interleaved samples in `-1.0..=1.0`. More than two channels are
    /// reduced to the first two; non-finite samples become silence.
    #[must_use]
    pub fn from_samples(channels: u16, sample_rate: u32, samples: Vec<f32>) -> Self {
        let channels = channels.max(1);
        let clean = |s: f32| {
            if s.is_finite() {
                s.clamp(-1.0, 1.0)
            } else {
                0.0
            }
        };
        let samples: Vec<f32> = if channels <= 2 {
            let mut samples = samples;
            samples.truncate(samples.len() - samples.len() % usize::from(channels));
            for sample in &mut samples {
                *sample = clean(*sample);
            }
            samples
        } else {
            samples
                .chunks_exact(usize::from(channels))
                .flat_map(|frame| [clean(frame[0]), clean(frame[1])])
                .collect()
        };
        Self {
            samples: samples.into(),
            channels: channels.min(2),
            sample_rate: sample_rate.max(1),
        }
    }

    /// A mono sound.
    #[must_use]
    pub fn mono(sample_rate: u32, samples: Vec<f32>) -> Self {
        Self::from_samples(1, sample_rate, samples)
    }

    /// Decodes a WAV file, or an OGG Vorbis file with the `ogg` feature, recognized by its
    /// content.
    ///
    /// # Errors
    ///
    /// Returns an error for other formats and for broken files.
    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        if bytes.starts_with(b"RIFF") {
            return crate::wav::decode(bytes);
        }
        if bytes.starts_with(b"OggS") {
            #[cfg(feature = "ogg")]
            return crate::ogg::decode(bytes);
            #[cfg(not(feature = "ogg"))]
            return Err(DecodeError::Unsupported(
                "OGG Vorbis needs the `ogg` feature".to_owned(),
            ));
        }
        Err(DecodeError::Unsupported(
            "not a WAV or OGG Vorbis file".to_owned(),
        ))
    }

    /// Reads and decodes a sound file (see [`Sound::decode`]).
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be read or decoded.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, DecodeError> {
        let bytes = std::fs::read(path).map_err(|e| DecodeError::Io(e.to_string()))?;
        Self::decode(&bytes)
    }

    /// Encodes the sound as a 16-bit PCM WAV file.
    #[must_use]
    pub fn to_wav(&self) -> Vec<u8> {
        crate::wav::encode(self)
    }

    /// Interleaved samples.
    #[must_use]
    pub fn samples(&self) -> &[f32] {
        &self.samples
    }

    /// 1 (mono) or 2 (stereo).
    #[must_use]
    pub fn channels(&self) -> u16 {
        self.channels
    }

    /// Samples per second of one channel.
    #[must_use]
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Number of frames (one sample per channel).
    #[must_use]
    pub fn frames(&self) -> usize {
        self.samples.len() / usize::from(self.channels)
    }

    /// The sound at another sample rate, converted with a windowed sinc (no audible
    /// distortion, and nothing above the new rate's Nyquist frequency folds back into the
    /// audible range). `looping` sounds wrap around at their ends, so their loop seam
    /// stays clean; set it as the sound will be played.
    ///
    /// [`Audio`](crate::Audio) converts every sound to the device's rate this way by
    /// itself. Converting takes about 0.1 s per minute of stereo sound; rates outside
    /// 1 kHz – 768 kHz are returned unchanged (the mixer still plays them).
    ///
    /// ```
    /// use vnce_audio::Sound;
    ///
    /// let sound = Sound::mono(44_100, vec![0.25; 44_100]);
    /// let converted = sound.resampled(48_000, false);
    /// assert_eq!((converted.sample_rate(), converted.frames()), (48_000, 48_000));
    /// ```
    #[must_use]
    pub fn resampled(&self, rate: u32, looping: bool) -> Self {
        const RATES: std::ops::RangeInclusive<u32> = 1_000..=768_000;
        if rate == self.sample_rate
            || self.samples.is_empty()
            || !RATES.contains(&rate)
            || !RATES.contains(&self.sample_rate)
        {
            return self.clone();
        }
        let samples = crate::resample::resample(
            &self.samples,
            usize::from(self.channels),
            self.sample_rate,
            rate,
            looping,
        );
        Self::from_samples(self.channels, rate, samples)
    }

    /// The shared samples, to recognize copies of the same sound.
    #[cfg(feature = "output")]
    pub(crate) fn shared(&self) -> &Arc<[f32]> {
        &self.samples
    }

    /// Playing time at normal speed.
    #[must_use]
    #[allow(
        clippy::cast_precision_loss,
        reason = "frame counts of sounds fit in f64"
    )]
    pub fn duration(&self) -> Duration {
        Duration::from_secs_f64(self.frames() as f64 / f64::from(self.sample_rate))
    }

    /// The frame at `index` as `(left, right)` (mono sounds give the same value twice);
    /// silence past the end.
    #[must_use]
    pub(crate) fn frame(&self, index: usize) -> (f32, f32) {
        if self.channels == 1 {
            let s = self.samples.get(index).copied().unwrap_or(0.0);
            (s, s)
        } else {
            let Some(at) = index.checked_mul(2) else {
                return (0.0, 0.0);
            };
            match (self.samples.get(at), self.samples.get(at + 1)) {
                (Some(&l), Some(&r)) => (l, r),
                _ => (0.0, 0.0),
            }
        }
    }
}

/// Why a sound could not be decoded.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum DecodeError {
    /// The file could not be read.
    Io(String),
    /// The format (or a variant of it) is not supported.
    Unsupported(String),
    /// The file is broken.
    Invalid(String),
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(message) => write!(f, "cannot read the sound file: {message}"),
            Self::Unsupported(message) => write!(f, "unsupported sound: {message}"),
            Self::Invalid(message) => write!(f, "broken sound file: {message}"),
        }
    }
}

impl std::error::Error for DecodeError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_are_cleaned() {
        let sound = Sound::from_samples(2, 100, vec![0.5, f32::NAN, 2.0, -3.0, 0.1]);
        assert_eq!(sound.samples(), [0.5, 0.0, 1.0, -1.0]);
        assert_eq!((sound.frames(), sound.channels()), (2, 2));
        assert_eq!(sound.frame(1), (1.0, -1.0));
        assert_eq!(sound.frame(9), (0.0, 0.0));
        let surround = Sound::from_samples(4, 100, vec![0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8]);
        assert_eq!(surround.samples(), [0.1, 0.2, 0.5, 0.6]);
        let mono = Sound::mono(4, vec![0.25; 6]);
        assert_eq!(mono.frame(2), (0.25, 0.25));
        assert_eq!(mono.duration(), Duration::from_millis(1500));
        assert_eq!(Sound::from_samples(0, 0, vec![]).sample_rate(), 1);
    }

    /// The level (RMS) of a sine of `freq` in `samples`, and of everything else.
    #[allow(clippy::cast_precision_loss, reason = "test signal lengths")]
    fn tone_and_rest(samples: &[f32], rate: u32, freq: f64) -> (f64, f64) {
        let step = 2.0 * std::f64::consts::PI * freq / f64::from(rate);
        let edge = 200;
        let body = &samples[edge..samples.len() - edge];
        let count = body.len() as f64;
        let (mut sines, mut cosines) = (0.0, 0.0);
        for (n, &sample) in body.iter().enumerate() {
            let (sin, cos) = (((n + edge) as f64) * step).sin_cos();
            sines += f64::from(sample) * sin;
            cosines += f64::from(sample) * cos;
        }
        let (sine_part, cosine_part) = (2.0 * sines / count, 2.0 * cosines / count);
        let rest: f64 = body
            .iter()
            .enumerate()
            .map(|(n, &sample)| {
                let (sin, cos) = (((n + edge) as f64) * step).sin_cos();
                let error = f64::from(sample) - (sine_part * sin + cosine_part * cos);
                error * error
            })
            .sum::<f64>()
            / count;
        (
            sine_part.hypot(cosine_part) / std::f64::consts::SQRT_2,
            rest.sqrt(),
        )
    }

    #[allow(clippy::cast_precision_loss, reason = "test signal lengths")]
    fn sine(rate: u32, freq: f64, frames: usize) -> Sound {
        let w = 2.0 * std::f64::consts::PI * freq / f64::from(rate);
        #[allow(clippy::cast_possible_truncation, reason = "samples")]
        let samples = (0..frames)
            .map(|n| (0.5 * (n as f64 * w).sin()) as f32)
            .collect();
        Sound::mono(rate, samples)
    }

    #[test]
    fn resampling_keeps_tones_clean() {
        // A 10 kHz tone from 44.1 to 48 kHz: linear interpolation leaves false tones only
        // 20 dB below it.
        let converted = sine(44_100, 10_000.0, 22_050).resampled(48_000, false);
        assert_eq!(converted.frames(), 24_000);
        let (tone, rest) = tone_and_rest(converted.samples(), 48_000, 10_000.0);
        assert!((tone - 0.5 / 2f64.sqrt()).abs() < 0.005, "{tone}");
        assert!(
            rest < tone * 1e-4,
            "only {} dB",
            20.0 * (rest / tone).log10()
        );

        // 30 kHz cannot be played at 48 kHz: it is removed, not folded back to 18 kHz.
        let ultrasonic = sine(96_000, 30_000.0, 48_000).resampled(48_000, false);
        let (alias, _) = tone_and_rest(ultrasonic.samples(), 48_000, 18_000.0);
        assert!(alias < 1e-4, "{alias}");

        // Stereo stays stereo and in step; the same rate is a cheap copy.
        let stereo = Sound::from_samples(2, 22_050, [0.5, -0.5].repeat(2_205));
        let up = stereo.resampled(48_000, true);
        assert_eq!((up.channels(), up.frames()), (2, 4_800));
        // A looping constant stays constant everywhere, also at the seam.
        assert!(
            up.samples()
                .chunks(2)
                .all(|f| (f[0] - 0.5).abs() < 1e-3 && (f[1] + 0.5).abs() < 1e-3)
        );
        assert!(std::sync::Arc::ptr_eq(
            &stereo.resampled(22_050, false).samples,
            &stereo.samples
        ));
        assert_eq!(
            Sound::mono(10, vec![0.1; 10])
                .resampled(48_000, false)
                .sample_rate(),
            10
        );
        assert_eq!(
            Sound::mono(48_000, vec![])
                .resampled(44_100, false)
                .frames(),
            0
        );
    }

    #[test]
    fn unknown_formats_are_rejected() {
        assert!(matches!(
            Sound::decode(b"ID3 mp3 data"),
            Err(DecodeError::Unsupported(_))
        ));
        assert!(matches!(
            Sound::load("does/not/exist.wav"),
            Err(DecodeError::Io(_))
        ));
    }
}
