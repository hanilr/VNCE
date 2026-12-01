//! Sound effects, generated in code with VNCE's synth so the game needs no audio files.
//!
//! The rules in [`crate::game`] only queue [`Sfx`] values; this module renders them once at
//! startup and plays them on the default audio device. When no device exists (a server, a
//! container, or `cargo test`) the game simply stays silent. Without the `audio` feature
//! the sound board is a silent stand-in with the same methods.

#[cfg(feature = "audio")]
pub use real::SoundBoard;

#[cfg(not(feature = "audio"))]
pub use silent::SoundBoard;

#[cfg(feature = "audio")]
mod real {
    use vnce::audio::{Audio, Melody, PlayOptions, Preset, Sound, Synth, Wave};

    use crate::game::Sfx;

    /// How many samples per second the effects are rendered at.
    const FALLBACK_RATE: u32 = 44_100;

    /// Every effect, in the order they are rendered.
    const EFFECTS: [Sfx; 15] = [
        Sfx::Start,
        Sfx::Rotate,
        Sfx::Hold,
        Sfx::Drop,
        Sfx::Lock,
        Sfx::Clear(1),
        Sfx::Clear(2),
        Sfx::Clear(3),
        Sfx::Clear(4),
        Sfx::Clear(5),
        Sfx::LevelUp,
        Sfx::GameOver,
        Sfx::Blip,
        Sfx::Select,
        Sfx::Pause,
    ];

    /// Owns the audio device and the pre-rendered effects.
    pub struct SoundBoard {
        audio: Option<Audio>,
        sounds: Vec<(Sfx, Sound)>,
        volume: f32,
        muted: bool,
    }

    impl SoundBoard {
        /// Renders every effect and opens the default audio device, if there is one.
        pub fn new() -> Self {
            let audio = open_audio();
            let rate = audio.as_ref().map_or(FALLBACK_RATE, Audio::sample_rate);
            let sounds = EFFECTS
                .iter()
                .map(|&sfx| (sfx, sound_for(sfx, rate)))
                .collect();
            let mut board = Self {
                audio,
                sounds,
                volume: 0.0,
                muted: false,
            };
            board.apply(0.6, false);
            board
        }

        /// Applies the player's volume and mute choice; the audio thread is only told about
        /// actual changes.
        pub fn apply(&mut self, volume: f32, muted: bool) {
            let volume = volume.clamp(0.0, 1.0);
            if (volume - self.volume).abs() <= f32::EPSILON && muted == self.muted {
                return;
            }
            self.volume = volume;
            self.muted = muted;
            if let Some(audio) = &self.audio {
                audio.set_master_volume(volume);
                audio.set_muted(muted);
            }
        }

        /// Plays one effect. Does nothing without a device or while muted.
        pub fn play(&self, sfx: Sfx) {
            if self.muted {
                return;
            }
            let Some(audio) = &self.audio else {
                return;
            };
            if let Some((_, sound)) = self.sounds.iter().find(|(key, _)| *key == sfx) {
                let mut options = PlayOptions::default();
                options.volume = 1.0;
                audio.play_with(sound, options);
            }
        }
    }

    impl Default for SoundBoard {
        fn default() -> Self {
            Self::new()
        }
    }

    #[cfg(not(test))]
    fn open_audio() -> Option<Audio> {
        Audio::new().ok()
    }

    /// Tests never touch the sound card, so they run the same everywhere.
    #[cfg(test)]
    fn open_audio() -> Option<Audio> {
        None
    }

    /// The sound for one effect at `rate` samples per second.
    fn sound_for(sfx: Sfx, rate: u32) -> Sound {
        match sfx {
            Sfx::Start => melody(rate, 300.0, "D5 A4 D5 F#5"),
            Sfx::Rotate => synth(
                Synth::default()
                    .with_frequency(620.0)
                    .with_slide(2.2)
                    .with_decay(0.03)
                    .with_sustain(0.15)
                    .with_release(0.04)
                    .with_volume(0.4),
                rate,
            ),
            Sfx::Hold => synth(
                Synth::default()
                    .with_frequency(420.0)
                    .with_slide(0.8)
                    .with_decay(0.04)
                    .with_release(0.06)
                    .with_volume(0.45),
                rate,
            ),
            Sfx::Drop => Synth::preset(Preset::Hit, 2).render(rate),
            Sfx::Lock => Synth::preset(Preset::Hit, 5).with_volume(0.28).render(rate),
            Sfx::Clear(1) => melody(rate, 320.0, "D5 A5"),
            Sfx::Clear(2) => melody(rate, 320.0, "D5 F#5 A5"),
            Sfx::Clear(3) => melody(rate, 320.0, "D5 F#5 A5 D6"),
            Sfx::Clear(4) => melody(rate, 340.0, "A4 D5 F#5 A5 D6"),
            Sfx::Clear(_) => melody(rate, 360.0, "D6 A5 F#5 A5 D6 F#6"),
            Sfx::LevelUp => melody(rate, 280.0, "A4 D5 E5 F#5 A5"),
            Sfx::GameOver => melody(rate, 240.0, "A4 F4 D4 - A3:2"),
            Sfx::Blip => Synth::preset(Preset::Blip, 0).with_volume(0.5).render(rate),
            Sfx::Select => melody(rate, 420.0, "B5 E6"),
            Sfx::Pause => melody(rate, 300.0, "E5 C5"),
        }
    }

    /// Renders a short square-wave jingle; a plain tone is the fallback if a note is wrong.
    fn melody(rate: u32, tempo: f32, notes: &str) -> Sound {
        let voice = Synth::default()
            .with_wave(Wave::Square)
            .with_duty(0.35)
            .with_volume(0.3);
        Melody::new(tempo, voice)
            .render(notes, rate)
            .unwrap_or_else(|_| Synth::default().render(rate))
    }

    fn synth(synth: Synth, rate: u32) -> Sound {
        synth.render(rate)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn every_effect_renders_a_short_sound() {
            for sfx in EFFECTS {
                let sound = sound_for(sfx, FALLBACK_RATE);
                assert!(sound.frames() > 0, "{sfx:?} is silent");
                assert!(sound.duration().as_secs_f32() <= 1.5, "{sfx:?} is too long");
            }
        }
    }
}

/// The sound board without the `audio` feature: it accepts every call and plays nothing.
#[cfg(not(feature = "audio"))]
mod silent {
    use crate::game::Sfx;

    /// A silent sound board.
    pub struct SoundBoard;

    #[allow(
        clippy::unused_self,
        reason = "the same methods as the real sound board"
    )]
    impl SoundBoard {
        /// A silent board.
        pub fn new() -> Self {
            Self
        }

        /// Nothing to apply without sound.
        pub fn apply(&mut self, _volume: f32, _muted: bool) {}

        /// Plays nothing.
        pub fn play(&self, _sfx: Sfx) {}
    }
}
