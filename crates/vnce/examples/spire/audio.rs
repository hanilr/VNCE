//! Sound with the `audio` feature: effects from the synth's presets and short tunes, and a
//! looping tower theme in a minor key, all made in code. Without the feature, or without
//! a sound device, the game is silent.

/// Sound effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sfx {
    Jump,
    Spark,
    Stomp,
    Bump,
    Crumble,
    Potion,
    Ward,
    Cast,
    Zap,
    Hurt,
    Fall,
    Escape,
    Blip,
}

#[cfg(feature = "audio")]
pub use real::Sounds;

#[cfg(not(feature = "audio"))]
pub use silent::Sounds;

#[cfg(feature = "audio")]
mod real {
    use std::cell::{Cell, RefCell};
    use std::time::Duration;

    use vnce::audio::{Audio, Melody, PlayOptions, Preset, Sound, Synth, Voice, Wave};

    use super::Sfx;

    /// The tower theme: a melody over a walking bass, both in A minor, sixteen bars that
    /// loop. Written for this game.
    const THEME: &str = "A4 C5 E5 C5 B4:2 G4:2 \
                         A4 C5 E5 A5 G5:3 - \
                         F5 E5 D5 C5 B4:2 E5:2 \
                         C5 B4 A4 G#4 A4:3 - \
                         D5 F5 A5 F5 E5:2 C5:2 \
                         D5 C5 B4 C5 A4:2 E4:2 \
                         F4 A4 C5 E5 D5:2 B4:2 \
                         C5 B4 G#4 B4 A4:4";
    const BASS: &str = "A2:2 E3:2 G2:2 D3:2 \
                        A2:2 E3:2 C3:2 G3:2 \
                        F2:2 C3:2 G2:2 E3:2 \
                        A2:2 E3:2 E2:2 A2:2 \
                        D3:2 A2:2 A2:2 E3:2 \
                        D3:2 G2:2 A2:2 E2:2 \
                        F2:2 C3:2 G2:2 E2:2 \
                        A2:2 E2:2 A2:4";

    pub struct Sounds {
        audio: Option<Audio>,
        effects: Vec<(Sfx, Sound)>,
        sparks: Vec<Sound>,
        next_spark: Cell<usize>,
        music: Sound,
        music_voice: RefCell<Option<Voice>>,
    }

    impl Sounds {
        const MUSIC_VOLUME: f32 = 0.28;

        /// Opens the default sound device, or stays silent with `device == false`.
        pub fn new(device: bool) -> Self {
            let audio = if device { Audio::new().ok() } else { None };
            let rate = audio.as_ref().map_or(44_100, Audio::sample_rate);
            let effect = |preset, seed| Synth::preset(preset, seed).render(rate);

            let pulse = Synth::default()
                .with_wave(Wave::Square)
                .with_duty(0.3)
                .with_attack(0.006)
                .with_decay(0.08)
                .with_sustain(0.55)
                .with_release(0.08)
                .with_volume(0.4);
            let soft = Synth::default()
                .with_wave(Wave::Triangle)
                .with_attack(0.01)
                .with_decay(0.1)
                .with_sustain(0.7)
                .with_release(0.1)
                .with_volume(0.45);
            let tune = |voice: Synth, bpm, notes| {
                Melody::new(bpm, voice)
                    .render(notes, rate)
                    .unwrap_or_else(|_| Sound::mono(rate, Vec::new()))
            };

            let melody = tune(pulse, 150.0, THEME);
            let bass = tune(soft, 150.0, BASS);
            let length = melody.samples().len().max(bass.samples().len());
            let mixed = (0..length)
                .map(|i| {
                    let m = melody.samples().get(i).copied().unwrap_or(0.0);
                    let b = bass.samples().get(i).copied().unwrap_or(0.0);
                    m * 0.6 + b * 0.6
                })
                .collect();

            let effects = vec![
                (Sfx::Jump, effect(Preset::Jump, 3)),
                (Sfx::Stomp, tune(pulse, 360.0, "E3 B2")),
                (Sfx::Bump, tune(soft, 360.0, "C3 A2")),
                (Sfx::Crumble, effect(Preset::Explosion, 1)),
                (Sfx::Potion, tune(soft, 300.0, "E5 G5 B5 E6")),
                (Sfx::Ward, tune(pulse, 280.0, "A4 C5 E5 A5:2")),
                (Sfx::Cast, effect(Preset::Laser, 2)),
                (Sfx::Zap, effect(Preset::Hit, 4)),
                (Sfx::Hurt, tune(pulse, 300.0, "E5 C5 A4:2")),
                (Sfx::Fall, tune(pulse, 200.0, "E5 D5 C5 B4 A4 G#4 A4:2")),
                (
                    Sfx::Escape,
                    tune(pulse, 220.0, "A4 C5 E5 A5 - E5 A5 C6:2 E6:3"),
                ),
                (Sfx::Blip, effect(Preset::Blip, 0)),
            ];

            Self {
                audio,
                effects,
                sparks: (0..4).map(|seed| effect(Preset::Coin, seed + 4)).collect(),
                next_spark: Cell::new(0),
                music: Sound::mono(rate, mixed),
                music_voice: RefCell::new(None),
            }
        }

        /// Plays one effect; sparks take turns between a few versions.
        pub fn play(&self, sfx: Sfx) {
            let Some(audio) = &self.audio else {
                return;
            };
            if sfx == Sfx::Spark {
                let index = self.next_spark.get();
                self.next_spark.set((index + 1) % self.sparks.len());
                audio.play(&self.sparks[index]);
            } else if let Some((_, sound)) = self.effects.iter().find(|(key, _)| *key == sfx) {
                audio.play(sound);
            }
        }

        /// Starts or stops the tower theme.
        pub fn music(&self, on: bool) {
            let Some(audio) = &self.audio else {
                return;
            };
            let mut voice = self.music_voice.borrow_mut();
            if on && voice.is_none() {
                *voice = Some(
                    audio.play_with(
                        &self.music,
                        PlayOptions::music()
                            .with_volume(Self::MUSIC_VOLUME)
                            .with_fade_in(Duration::from_millis(400)),
                    ),
                );
            } else if !on {
                if let Some(voice) = voice.take() {
                    voice.stop(Duration::from_millis(250));
                }
            }
        }

        /// Turns the theme down while a menu is open.
        pub fn duck(&self, ducked: bool) {
            if let Some(voice) = self.music_voice.borrow().as_ref() {
                let volume = if ducked { 0.08 } else { Self::MUSIC_VOLUME };
                voice.set_volume(volume, Duration::from_millis(180));
            }
        }

        /// The rendered theme, for tests.
        #[cfg(test)]
        pub fn music_seconds(&self) -> f32 {
            self.music.duration().as_secs_f32()
        }
    }
}

#[cfg(all(test, feature = "audio"))]
mod tests {
    use super::Sounds;

    /// A wrong note name would leave the theme silent, so it must render in full.
    #[test]
    fn the_theme_renders_in_full() {
        let sounds = Sounds::new(false);
        // Sixteen bars of four beats at 150 BPM last 25.6 seconds.
        assert!(sounds.music_seconds() > 25.0, "{}", sounds.music_seconds());
    }
}

#[cfg(not(feature = "audio"))]
mod silent {
    use super::Sfx;

    /// The sound board without the `audio` feature: it accepts every call and plays
    /// nothing.
    pub struct Sounds;

    #[allow(
        clippy::unused_self,
        reason = "the same methods as the real sound board"
    )]
    impl Sounds {
        pub fn new(_device: bool) -> Self {
            Self
        }

        pub fn play(&self, _sfx: Sfx) {}

        pub fn music(&self, _on: bool) {}

        pub fn duck(&self, _ducked: bool) {}
    }
}
