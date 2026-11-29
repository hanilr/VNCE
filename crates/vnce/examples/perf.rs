//! Performance measurements of the engine's per-frame work: terminal output, buffer
//! diffing and CPU drawing. Nothing is shown on the screen; frames are written to a
//! backend that only counts bytes.
//!
//! Run with:
//!
//! ```sh
//! cargo run --release --example perf
//! cargo run --release --example perf -- --frames 1000   # more frames, steadier numbers
//! cargo run --release --example perf --features audio,gpu   # also sound and the GPU
//! ```
//!
//! The numbers are averages per frame (or per call). They are used to compare changes on
//! the same machine; see `docs/plans/2026-11-25-phase-12-optimization.md`.
//!
//! The game toolkit and the widgets are measured with the default features, sound with
//! `audio` and the GPU with `gpu` (see `docs/plans/2026-11-27-phase-21-optimization.md`).
//! The native window is measured by an ignored test of `vnce-window`:
//! `cargo test -p vnce-window --release -- --ignored --nocapture perf`.

// Measurement code converts freely between pixel coordinates and floats; every value stays
// far inside the target ranges.
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    reason = "pixel coordinates and colors are small and clamped"
)]

use std::hint::black_box;
use std::io;
use std::time::{Duration, Instant};

use vnce::vnce_core::{Color, ColorDepth, Rect, Size, Style};
use vnce::vnce_raster::{
    BlendMode, BlitOptions, Canvas, PixelMode, RenderOptions, Rgba, ScaleQuality,
};
use vnce::vnce_term::{
    Backend, Capabilities, GraphicsMode, GraphicsProtocol, Terminal, TerminalOptions,
};

/// Terminal size of the terminal scenarios, in cells.
const COLUMNS: u16 = 200;
/// Terminal size of the terminal scenarios, in cells.
const ROWS: u16 = 60;

/// A backend that throws the output away and counts its bytes.
struct Sink {
    size: Size,
    bytes: usize,
}

impl Backend for Sink {
    fn size(&self) -> io::Result<Size> {
        Ok(self.size)
    }

    fn write_all(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.bytes += bytes.len();
        black_box(bytes);
        Ok(())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }

    fn enter(&mut self, _options: &TerminalOptions) -> io::Result<()> {
        Ok(())
    }

    fn leave(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let frames = args
        .iter()
        .position(|a| a == "--frames")
        .and_then(|i| args.get(i + 1))
        .and_then(|n| n.parse().ok())
        .unwrap_or(300u32)
        .max(1);

    println!("Terminal ({COLUMNS}×{ROWS} cells, {frames} frames):");
    terminal_scenarios(frames)?;
    println!();
    println!("Images with graphics protocols ({COLUMNS}×{ROWS} cells, {frames} frames):");
    image_scenarios(frames)?;
    println!();
    println!("Canvas (400×240 pixels, {frames} frames):");
    canvas_scenarios(frames);
    println!();
    println!("Scaling:");
    scaling_scenarios(frames.div_ceil(10));
    #[cfg(feature = "game")]
    {
        println!();
        println!("Game toolkit ({frames} frames):");
        toolkit::scenarios(frames);
    }
    #[cfg(feature = "ui")]
    {
        println!();
        println!("Widgets ({COLUMNS}×{ROWS} cells, {frames} frames):");
        widgets::scenarios(frames);
    }
    #[cfg(feature = "audio")]
    {
        println!();
        println!("Audio (48 kHz stereo, per second of sound):");
        audio::scenarios();
    }
    #[cfg(feature = "gpu")]
    {
        println!();
        gpu::scenarios(frames.div_ceil(3));
    }
    Ok(())
}

/// A terminal that writes into a [`Sink`], with its first frame already drawn.
fn sink_terminal(depth: ColorDepth) -> io::Result<Terminal<Sink>> {
    let backend = Sink {
        size: Size::new(COLUMNS, ROWS),
        bytes: 0,
    };
    let capabilities = Capabilities {
        color_depth: depth,
        ..Capabilities::default()
    };
    let mut terminal = Terminal::new(backend, capabilities)?;
    terminal.draw(|_| {})?;
    terminal.backend_mut().bytes = 0;
    Ok(terminal)
}

/// Prints one result line: time per frame and, when given, bytes per frame.
fn report(name: &str, frames: u32, time: Duration, bytes: Option<usize>) {
    let ms = time.as_secs_f64() * 1000.0 / f64::from(frames);
    match bytes {
        Some(bytes) => {
            let kb = bytes as f64 / f64::from(frames) / 1000.0;
            println!("  {name:<46} {ms:>8.3} ms {kb:>9.1} KB");
        }
        None => println!("  {name:<46} {ms:>8.3} ms"),
    }
}

/// Fills `canvas` with a moving gradient: every pixel changes every frame.
fn gradient(canvas: &mut Canvas, frame: u32) {
    let width = canvas.width();
    for (i, pixel) in canvas.pixels_mut().iter_mut().enumerate() {
        let (x, y) = (i as u32 % width, i as u32 / width);
        let v = ((x + y + frame) % 256) as u8;
        *pixel = Rgba::rgb(v, v.wrapping_mul(3), 255 - v);
    }
}

fn terminal_scenarios(frames: u32) -> io::Result<()> {
    let area = Rect::new(0, 0, COLUMNS, ROWS);

    // A full-screen half-block animation: every cell changes every frame.
    for (name, depth) in [
        ("half blocks, full screen, truecolor", ColorDepth::TrueColor),
        (
            "half blocks, full screen, 256 colors",
            ColorDepth::Indexed256,
        ),
    ] {
        let mut terminal = sink_terminal(depth)?;
        let mut canvas = Canvas::for_area(area, PixelMode::HalfBlock);
        let (mut convert, mut total) = (Duration::ZERO, Duration::ZERO);
        for frame in 0..frames {
            gradient(&mut canvas, frame);
            let start = Instant::now();
            terminal.draw(|f| {
                let start = Instant::now();
                canvas.render(
                    f.buffer_mut(),
                    area,
                    PixelMode::HalfBlock,
                    &RenderOptions::default(),
                );
                convert += start.elapsed();
            })?;
            total += start.elapsed();
        }
        let bytes = terminal.backend().bytes;
        report(&format!("{name}: convert"), frames, convert, None);
        report(
            &format!("{name}: flush"),
            frames,
            total.saturating_sub(convert),
            Some(bytes),
        );
    }

    // Text on every row; only the first row changes.
    let mut terminal = sink_terminal(ColorDepth::TrueColor)?;
    let line = "The quick brown fox jumps over the lazy dog. ".repeat(5);
    let start = Instant::now();
    for frame in 0..frames {
        terminal.draw(|f| {
            let buffer = f.buffer_mut();
            for y in 0..ROWS {
                buffer.set_string(0, y, &line, Style::new().fg(Color::Green));
            }
            let counter = format!("frame {frame}");
            buffer.set_string(0, 0, &counter, Style::new().fg(Color::Yellow).bold());
        })?;
    }
    let bytes = terminal.backend().bytes;
    report(
        "text on every row, one row changes",
        frames,
        start.elapsed(),
        Some(bytes),
    );

    // Scattered cells: 600 "stars" move one column per frame over an empty screen.
    let mut terminal = sink_terminal(ColorDepth::TrueColor)?;
    let start = Instant::now();
    for frame in 0..frames {
        terminal.draw(|f| {
            let buffer = f.buffer_mut();
            for i in 0..600u32 {
                let x = (i * 7919 + frame) % u32::from(COLUMNS);
                let y = (i * 104_729) % u32::from(ROWS);
                let style = Style::new().fg(Color::Rgb(255, 255, (i % 256) as u8));
                buffer.set_string(x as u16, y as u16, "*", style);
            }
        })?;
    }
    let bytes = terminal.backend().bytes;
    report(
        "600 scattered cells move",
        frames,
        start.elapsed(),
        Some(bytes),
    );

    // Nothing drawn: the fixed cost of a frame (clearing and diffing).
    let mut terminal = sink_terminal(ColorDepth::TrueColor)?;
    let start = Instant::now();
    for _ in 0..frames {
        terminal.draw(|_| {})?;
    }
    let bytes = terminal.backend().bytes;
    report("empty frame", frames, start.elapsed(), Some(bytes));
    Ok(())
}

/// Full-screen images shown with Kitty and Sixel, at the size of
/// `Frame::image_pixel_size` (as Relay draws them, so nothing is scaled): a still picture,
/// the same picture with a moving sprite, and a picture that changes everywhere (as a GPU
/// scene does).
/// `render` is the time spent inside the draw closure (`Frame::draw_image`); `flush` is the
/// rest of the frame (planning and encoding).
fn image_scenarios(frames: u32) -> io::Result<()> {
    let area = Rect::new(0, 0, COLUMNS, ROWS);
    for protocol in [GraphicsProtocol::Kitty, GraphicsProtocol::Sixel] {
        for change in ["still", "moving sprite", "every pixel changes"] {
            let mut terminal = sink_terminal(ColorDepth::TrueColor)?;
            terminal.set_graphics_mode(GraphicsMode::Protocol(protocol));
            let mut size = (0, 0);
            terminal.draw(|f| size = f.image_pixel_size(area))?;
            let mut background = Canvas::new(size.0, size.1);
            gradient(&mut background, 0);
            let mut canvas = background.clone();
            // The first frame sends the whole image; it is not measured.
            terminal.draw(|f| f.draw_image(area, &canvas))?;
            terminal.backend_mut().bytes = 0;
            let (mut render, mut total) = (Duration::ZERO, Duration::ZERO);
            for frame in 0..frames {
                match change {
                    "moving sprite" => {
                        canvas.pixels_mut().copy_from_slice(background.pixels());
                        let x = (frame * 7 % (canvas.width() - 40)) as i32;
                        canvas.fill_rect(x, 300, 40, 40, Rgba::rgb(255, 255, 255));
                    }
                    "every pixel changes" => gradient(&mut canvas, frame + 1),
                    _ => {}
                }
                let start = Instant::now();
                terminal.draw(|f| {
                    let start = Instant::now();
                    f.draw_image(area, &canvas);
                    render += start.elapsed();
                })?;
                total += start.elapsed();
            }
            let bytes = terminal.backend().bytes;
            let name = format!("{protocol:?}, {change}");
            report(&format!("{name}: render"), frames, render, None);
            report(
                &format!("{name}: flush"),
                frames,
                total.saturating_sub(render),
                Some(bytes),
            );
        }
    }
    Ok(())
}

/// Sprites used by the canvas scenarios.
struct Sprites {
    /// Semi-transparent, with an opaque circle.
    blended: Canvas,
    /// Fully opaque.
    opaque: Canvas,
}

/// One canvas scenario: draws on the canvas for frame `f`.
type Scenario = fn(&mut Canvas, &Sprites, i32);

/// The canvas scenarios, each timed separately.
const CANVAS_SCENARIOS: [(&str, Scenario); 9] = [
    ("clear", |c, _, _| c.clear(Rgba::BLACK)),
    ("200 opaque rectangles 30×20", |c, _, f| {
        for i in 0..200 {
            c.fill_rect(
                (i * 11 + f) % 400,
                (i * 7) % 240,
                30,
                20,
                Rgba::rgb(0, 0, 255),
            );
        }
    }),
    ("200 semi-transparent rectangles 30×20", |c, _, f| {
        let color = Rgba::new(0, 0, 255, 90);
        for i in 0..200 {
            c.fill_rect((i * 11 + f) % 400, (i * 7) % 240, 30, 20, color);
        }
    }),
    ("500 opaque blits 16×16", |c, s, f| {
        for i in 0..500 {
            let (x, y) = ((i * 37 + f) % 400, (i * 53) % 240);
            c.blit(&s.opaque, x, y, BlitOptions::default());
        }
    }),
    ("500 semi-transparent blits 16×16", |c, s, f| {
        for i in 0..500 {
            let (x, y) = ((i * 37 + f) % 400, (i * 53) % 240);
            c.blit(&s.blended, x, y, BlitOptions::default());
        }
    }),
    ("50 semi-transparent circles, radius 20", |c, _, f| {
        for i in 0..50 {
            let (x, y) = ((i * 17 + f) % 400, (i * 29) % 240);
            c.fill_circle(x, y, 20, Rgba::new(0, 255, 0, 128));
        }
    }),
    ("200 anti-aliased lines", |c, _, _| {
        for i in 0..200 {
            let y = (i * 3 % 240) as f32;
            c.line_aa(0.0, i as f32, 399.0, y, Rgba::new(255, 255, 0, 200));
        }
    }),
    ("100 semi-transparent triangles", |c, _, f| {
        for i in 0..100 {
            let x = ((i * 7 + f) % 400) as f32;
            let color = Rgba::new(255, 0, 255, 100);
            c.fill_triangle((x, 0.0), (x + 40.0, 100.0), (x - 30.0, 200.0), color);
        }
    }),
    ("20 gradient triangles", |c, _, f| {
        for i in 0..20 {
            let x = ((i * 19 + f) % 400) as f32;
            c.fill_triangle_gradient(
                ((x, 0.0), Rgba::new(255, 0, 0, 200)),
                ((x + 60.0, 120.0), Rgba::new(0, 255, 0, 200)),
                ((x - 50.0, 230.0), Rgba::new(0, 0, 255, 200)),
            );
        }
    }),
];

fn canvas_scenarios(frames: u32) {
    let mut canvas = Canvas::new(400, 240);
    canvas.set_blend_mode(BlendMode::Alpha);
    let mut blended = Canvas::filled(16, 16, Rgba::new(200, 100, 50, 180));
    blended.fill_circle(8, 8, 5, Rgba::WHITE);
    let sprites = Sprites {
        blended,
        opaque: Canvas::filled(16, 16, Rgba::rgb(40, 160, 220)),
    };

    let mut times = [Duration::ZERO; CANVAS_SCENARIOS.len()];
    for frame in 0..frames {
        for ((_, draw), time) in CANVAS_SCENARIOS.iter().zip(&mut times) {
            let start = Instant::now();
            draw(&mut canvas, &sprites, frame as i32);
            *time += start.elapsed();
        }
    }
    black_box(&canvas);
    for ((name, _), time) in CANVAS_SCENARIOS.iter().zip(times) {
        report(name, frames, time, None);
    }
}

fn scaling_scenarios(frames: u32) {
    let mut source = Canvas::new(400, 240);
    gradient(&mut source, 0);
    for (name, width, height) in [
        ("400×240 → 1600×880 (enlarge)", 1600, 880),
        ("400×240 → 160×96 (shrink)", 160, 96),
    ] {
        for quality in ScaleQuality::ALL {
            let start = Instant::now();
            for _ in 0..frames {
                black_box(source.scaled_with(width, height, quality));
            }
            report(&format!("{quality}: {name}"), frames, start.elapsed(), None);
        }
    }
}

/// Particles, path finding, tweens and input bindings.
#[cfg(feature = "game")]
mod toolkit {
    use std::hint::black_box;
    use std::time::{Duration, Instant};

    use vnce::vnce_game::{ActionMap, Emitter, Neighbors, Pathfinder, Rng, Spread, Tween};
    use vnce::vnce_raster::{BlendMode, Canvas, Rgba};
    use vnce::vnce_runtime::InputState;
    use vnce::vnce_term::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

    use super::report;

    /// One frame at 60 frames per second.
    const DT: Duration = Duration::from_micros(16_667);

    pub fn scenarios(frames: u32) {
        particles(frames);
        paths(frames.div_ceil(10));
        tweens(frames);
        actions(frames);
    }

    /// 20 000 particles kept alive (dead ones are replaced every frame), moved and drawn
    /// on a 400×240 canvas.
    fn particles(frames: u32) {
        const COUNT: usize = 20_000;
        let mut rng = Rng::new(21);
        let mut emitter = Emitter::new()
            .spread(Spread::Circle)
            .speed(20.0, 80.0)
            .life(0.5, 2.0)
            .gravity([0.0, 30.0, 0.0])
            .drag(0.5)
            .colors([Rgba::rgb(255, 200, 80), Rgba::rgb(255, 120, 40)])
            .end_color(Rgba::rgb(80, 20, 10))
            .size(2.0, 1.0)
            .max(COUNT);
        let mut canvas = Canvas::new(400, 240);
        canvas.set_blend_mode(BlendMode::Alpha);
        emitter.burst(&mut rng, [200.0, 120.0, 0.0], COUNT);
        let (mut spawn, mut update, mut draw) = (Duration::ZERO, Duration::ZERO, Duration::ZERO);
        for _ in 0..frames {
            let start = Instant::now();
            emitter.burst(&mut rng, [200.0, 120.0, 0.0], COUNT - emitter.len());
            spawn += start.elapsed();
            let start = Instant::now();
            emitter.update(DT);
            update += start.elapsed();
            canvas.clear(Rgba::BLACK);
            let start = Instant::now();
            emitter.draw(&mut canvas, |[x, y, _]| Some((x, y, 1.0)));
            draw += start.elapsed();
        }
        black_box(&canvas);
        report("20 000 particles: spawn the dead ones", frames, spawn, None);
        report("20 000 particles: update", frames, update, None);
        report("20 000 particles: draw on 400×240", frames, draw, None);
    }

    /// A* corner to corner on a 256×256 map with random walls (a quarter of the cells).
    fn paths(calls: u32) {
        const SIZE: usize = 256;
        let mut rng = Rng::new(7);
        let mut walls = vec![false; SIZE * SIZE];
        for wall in &mut walls {
            *wall = rng.chance(0.25);
        }
        walls[0] = false;
        walls[SIZE * SIZE - 1] = false;
        let free = |(x, y): (usize, usize)| !walls[y * SIZE + x];
        for (name, neighbors) in [
            ("A* 256×256, 4 neighbors", Neighbors::Four),
            ("A* 256×256, 8 neighbors", Neighbors::Eight),
        ] {
            let finder = Pathfinder::new(SIZE, SIZE).neighbors(neighbors);
            let mut found = 0;
            let start = Instant::now();
            for _ in 0..calls {
                let path = finder.find((0, 0), (SIZE - 1, SIZE - 1), |_, to| free(to).then_some(1));
                found += usize::from(black_box(path).is_some());
            }
            report(name, calls, start.elapsed(), None);
            if found == 0 {
                println!("    (no path on this map)");
            }
        }
    }

    /// 10 000 tweens of a position, updated every frame.
    fn tweens(frames: u32) {
        let mut tweens: Vec<Tween<[f32; 2]>> = (0..10_000)
            .map(|i| {
                let i = i as f32;
                Tween::new([i, 0.0], [0.0, i], Duration::from_secs(3))
            })
            .collect();
        let start = Instant::now();
        for _ in 0..frames {
            let mut sum = 0.0;
            for tween in &mut tweens {
                sum += tween.update(DT)[0];
            }
            black_box(sum);
        }
        report("10 000 tweens", frames, start.elapsed(), None);
    }

    /// 16 actions with four key bindings each, all queried every frame (as a game with
    /// many controls does), while two keys are held.
    fn actions(frames: u32) {
        let mut map = ActionMap::new();
        for action in 0..16_u8 {
            for key in 0..3_u8 {
                map.add(action, char::from(b'a' + (action * 3 + key) % 26));
            }
            map.add(action, KeyCode::F(action + 1));
        }
        let mut input = InputState::new(true, Duration::from_millis(500));
        let now = Instant::now();
        for code in [KeyCode::Char('d'), KeyCode::F(5)] {
            let event = Event::Key(KeyEvent {
                code,
                modifiers: KeyModifiers::NONE,
                kind: KeyEventKind::Press,
            });
            input.handle_event(&event, now);
        }
        let start = Instant::now();
        for _ in 0..frames {
            let mut held = 0;
            for action in 0..16_u8 {
                held += usize::from(map.is_down(action, &input));
                held += usize::from(map.was_pressed(action, &input));
                held += map.value(action, &input) as usize;
            }
            black_box(held);
        }
        report(
            "16 actions × 4 bindings, 3 queries each",
            frames,
            start.elapsed(),
            None,
        );
    }
}

/// Widgets with many rows, built and drawn every frame (immediate mode).
#[cfg(feature = "ui")]
mod widgets {
    use std::fmt::Write as _;
    use std::hint::black_box;
    use std::time::Instant;

    use vnce::vnce_core::{Buffer, Rect, Size};
    use vnce::vnce_ui::{
        Block, Borders, Constraint, List, ListState, Paragraph, StatefulWidget, Table, TableState,
        Widget,
    };

    use super::{COLUMNS, ROWS, report};

    pub fn scenarios(frames: u32) {
        let area = Rect::new(0, 0, COLUMNS, ROWS);
        let mut buffer = Buffer::empty(Size::new(COLUMNS, ROWS));
        let rows: Vec<[String; 5]> = (0..1000_u32)
            .map(|i| {
                [
                    format!("{i}"),
                    format!("player-{i:04}"),
                    format!("{}", i * 37 % 1000),
                    "a longer cell that is cut to its column".to_owned(),
                    format!("{:.2}", f64::from(i) / 7.0),
                ]
            })
            .collect();

        let mut state = TableState::default();
        state.select(Some(500));
        let start = Instant::now();
        for _ in 0..frames {
            buffer.clear();
            let table = Table::new(
                rows.iter().map(|row| row.iter().map(String::as_str)),
                [
                    Constraint::Length(6),
                    Constraint::Length(14),
                    Constraint::Length(6),
                    Constraint::Fill(1),
                    Constraint::Length(8),
                ],
            )
            .header(["#", "Name", "Score", "Note", "Ratio"])
            .block(Block::new().borders(Borders::ALL).title("Scores"));
            table.render(area, &mut buffer, &mut state);
        }
        black_box(&buffer);
        report(
            "table, 1000 rows × 5 columns",
            frames,
            start.elapsed(),
            None,
        );

        let mut state = ListState::with_selected(Some(500));
        let start = Instant::now();
        for _ in 0..frames {
            buffer.clear();
            let list = List::new(rows.iter().map(|row| row[1].as_str()))
                .highlight_symbol("> ")
                .block(Block::new().borders(Borders::ALL).title("Players"));
            list.render(area, &mut buffer, &mut state);
        }
        black_box(&buffer);
        report("list, 1000 rows", frames, start.elapsed(), None);

        let text = "The quick brown fox jumps over the lazy dog, again and again. ".repeat(200);
        let start = Instant::now();
        for _ in 0..frames {
            buffer.clear();
            Paragraph::new(text.as_str())
                .wrap(true)
                .block(Block::new().borders(Borders::ALL))
                .render(area, &mut buffer);
        }
        black_box(&buffer);
        report(
            "paragraph, 12 KB of wrapped text",
            frames,
            start.elapsed(),
            None,
        );

        // A long log in lines, scrolled to its start: most of it is below the area.
        let mut log = String::new();
        for i in 0..2000 {
            // Writing to a String cannot fail.
            let _ = writeln!(
                log,
                "[{i:05}] the reactor reports a steady output, all systems nominal"
            );
        }
        let start = Instant::now();
        for _ in 0..frames {
            buffer.clear();
            Paragraph::new(log.as_str())
                .wrap(true)
                .block(Block::new().borders(Borders::ALL))
                .render(area, &mut buffer);
        }
        black_box(&buffer);
        report(
            "paragraph, 140 KB log of 2000 lines",
            frames,
            start.elapsed(),
            None,
        );
    }
}

/// Mixing and decoding sound.
#[cfg(feature = "audio")]
mod audio {
    use std::hint::black_box;
    use std::time::{Duration, Instant};

    use vnce::vnce_audio::{MAX_VOICES, Mixer, PlayOptions, Preset, Sound, Synth};

    use super::report;

    const RATE: u32 = 48_000;

    pub fn scenarios() {
        const SECONDS: u32 = 10;
        let effect = Synth::preset(Preset::Laser, 1).render(RATE);
        // A stereo loop of 2 s.
        let samples = (0..RATE * 4)
            .map(|i| (i as f32 * 0.01).sin() * 0.3)
            .collect();
        let music = Sound::from_samples(2, RATE, samples);
        for (name, speed) in [("same rate", 1.0), ("other speed (resampled)", 1.3)] {
            let mut mixer = Mixer::new(RATE);
            mixer.play(&music, PlayOptions::music());
            for i in 1..MAX_VOICES {
                let options = PlayOptions {
                    looping: true,
                    speed,
                    pan: (i as f32 / MAX_VOICES as f32) * 2.0 - 1.0,
                    volume: 0.1,
                    ..PlayOptions::default()
                };
                mixer.play(&effect, options);
            }
            assert_eq!(mixer.playing(), MAX_VOICES);
            // 10 ms blocks, as an audio device asks for them.
            let mut out = vec![0.0; 2 * RATE as usize / 100];
            let start = Instant::now();
            for _ in 0..SECONDS * 100 {
                mixer.render(&mut out, 2);
                black_box(&out);
            }
            report(
                &format!("mixer, {MAX_VOICES} voices, {name}"),
                SECONDS,
                start.elapsed(),
                None,
            );
        }

        let wav = music.to_wav();
        let start = Instant::now();
        let mut decoded = Duration::ZERO;
        for _ in 0..20 {
            let sound = Sound::decode(&wav).expect("a valid WAV");
            decoded += sound.duration();
            black_box(sound);
        }
        let seconds = decoded.as_secs_f64().round() as u32;
        report("decode WAV, 16-bit stereo", seconds, start.elapsed(), None);
    }
}

/// Rendering on the GPU and reading the pictures back.
#[cfg(feature = "gpu")]
mod gpu {
    use std::time::{Duration, Instant};

    use vnce::vnce_gpu::{
        Gpu, GpuOptions, Mat4, Mesh, MeshDraw, MeshRenderer, MeshRendererOptions, Readback,
        RenderTarget, ShaderQuad, Vertex,
    };
    use vnce::vnce_raster::{Canvas, Rgba};

    use super::report;

    const SHADE: &str = "
fn shade(uv: vec2<f32>, time: f32, resolution: vec2<f32>) -> vec4<f32> {
    let wave = 0.5 + 0.5 * sin(uv.x * 20.0 + time) * cos(uv.y * 14.0 - time);
    return vec4<f32>(uv.x, wave, uv.y, 1.0);
}
";

    /// Sizes measured: a cell picture, a small image, HD and full HD.
    const SIZES: [(u32, u32); 4] = [(200, 120), (400, 240), (1280, 720), (1920, 1080)];

    pub fn scenarios(frames: u32) {
        let gpu = match Gpu::new(GpuOptions::default()) {
            Ok(gpu) => gpu,
            Err(error) => {
                println!("GPU: skipped ({error})");
                return;
            }
        };
        println!("GPU ({}, {frames} frames):", gpu.info());
        let shader = ShaderQuad::new(&gpu, SHADE).expect("a valid shader");
        let mut canvas = Canvas::new(0, 0);
        for (width, height) in SIZES {
            for readback in [Readback::Immediate, Readback::Pipelined] {
                let mut target = RenderTarget::new(&gpu, width, height).with_readback(readback);
                for frame in 0..3 {
                    shader.render(&gpu, &target, frame as f32, frame);
                    target.read_into(&gpu, &mut canvas).expect("readback");
                }
                let start = Instant::now();
                for frame in 0..frames {
                    shader.render(&gpu, &target, frame as f32 / 60.0, frame);
                    target.read_into(&gpu, &mut canvas).expect("readback");
                }
                report(
                    &format!("shader + {readback:?} readback, {width}×{height}"),
                    frames,
                    start.elapsed(),
                    None,
                );
            }
        }

        // Many small meshes: the per-draw cost of `MeshRenderer`.
        let cube = cube(&gpu);
        for count in [10, 500, 2000] {
            let mut renderer = MeshRenderer::new(&gpu, MeshRendererOptions::default());
            let target = RenderTarget::new(&gpu, 400, 240);
            let projection = Mat4::perspective(1.0, target.aspect(), 0.1, 100.0)
                * Mat4::look_at([0.0, 8.0, 20.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
            let mut target = target;
            let (mut build, mut total) = (Duration::ZERO, Duration::ZERO);
            for frame in 0..frames + 3 {
                let start = Instant::now();
                let t = frame as f32 / 60.0;
                let draws: Vec<MeshDraw<'_>> = (0..count)
                    .map(|i| {
                        let i = i as f32;
                        let at = [
                            (i * 0.37) % 16.0 - 8.0,
                            (i * 0.11) % 4.0,
                            (i * 0.23) % 10.0 - 5.0,
                        ];
                        let model = Mat4::translation(at) * Mat4::rotation_y(t + i);
                        MeshDraw::new(&cube, projection, model)
                    })
                    .collect();
                let ready = start.elapsed();
                renderer.render(&gpu, &target, Rgba::BLACK, &draws);
                target.read_into(&gpu, &mut canvas).expect("readback");
                if frame >= 3 {
                    build += ready;
                    total += start.elapsed();
                }
            }
            report(
                &format!("{count} meshes 400×240: build the draws"),
                frames,
                build,
                None,
            );
            report(
                &format!("{count} meshes 400×240: render + readback"),
                frames,
                total.saturating_sub(build),
                None,
            );
        }
    }

    /// A unit cube, one color, lit.
    fn cube(gpu: &Gpu) -> Mesh {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        for axis in 0..3 {
            for sign in [-1.0_f32, 1.0] {
                let mut normal = [0.0; 3];
                normal[axis] = sign;
                let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                let base = vertices.len() as u32;
                for (su, sv) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    let mut p = [0.0; 3];
                    p[axis] = 0.5 * sign;
                    p[u] = 0.5 * su;
                    p[v] = 0.5 * sv;
                    vertices.push(Vertex::lit(p, normal, Rgba::rgb(200, 120, 60)));
                }
                indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
            }
        }
        Mesh::new(gpu, &vertices, &indices)
    }
}
