//! Cascade rules: the well, the nine pieces, the randomizer, scoring and timing.
//!
//! The rendering lives in [`crate::ui`]; this module has no drawing code, so the rules can
//! be tested without a terminal.

use std::collections::VecDeque;

use vnce::game::{Rng, SaveFile};
use vnce::runtime::InputState;
use vnce::term::KeyCode;

/// Playfield width in cells.
pub const COLS: usize = 12;
/// Playfield height in cells.
pub const ROWS: usize = 22;

/// How long a piece may rest on the stack before it locks.
pub const LOCK_DELAY: f32 = 0.5;
/// How many times moving or rotating a resting piece may reset the lock delay.
pub const MAX_LOCK_RESETS: u8 = 12;
/// How long a completed line flashes before it disappears.
pub const CLEAR_TIME: f32 = 0.32;
/// Delay before a held left/right key starts repeating.
pub const DAS_DELAY: f32 = 0.17;
/// Time between repeats while left/right is held.
pub const DAS_REPEAT: f32 = 0.045;

const SAVE_APP: &str = "vnce-cascade";

/// One of the nine pieces: two of three cells, one of four and six of five.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Three cells in a row.
    Bar,
    /// Three cells in a corner.
    Elbow,
    /// Four cells in a square.
    Square,
    /// Five cells in a row.
    Long,
    /// Five cells in a cross.
    Plus,
    /// Five cells in a cup.
    Arch,
    /// A square with a tail.
    Hook,
    /// Five cells in steps.
    Zig,
    /// A long-stemmed tee.
    Tee,
}

impl Kind {
    /// All nine pieces, in the order of a fresh bag.
    pub const ALL: [Self; 9] = [
        Self::Bar,
        Self::Elbow,
        Self::Square,
        Self::Long,
        Self::Plus,
        Self::Arch,
        Self::Hook,
        Self::Zig,
        Self::Tee,
    ];

    /// The size of the square box the piece turns in.
    pub const fn box_size(self) -> i32 {
        match self {
            Self::Elbow | Self::Square => 2,
            Self::Long => 5,
            _ => 3,
        }
    }

    /// The cells of the piece in its spawn rotation, inside its box.
    pub const fn base_cells(self) -> &'static [(i32, i32)] {
        match self {
            Self::Bar => &[(0, 1), (1, 1), (2, 1)],
            Self::Elbow => &[(0, 0), (0, 1), (1, 1)],
            Self::Square => &[(0, 0), (1, 0), (0, 1), (1, 1)],
            Self::Long => &[(0, 2), (1, 2), (2, 2), (3, 2), (4, 2)],
            Self::Plus => &[(1, 0), (0, 1), (1, 1), (2, 1), (1, 2)],
            Self::Arch => &[(0, 0), (2, 0), (0, 1), (1, 1), (2, 1)],
            Self::Hook => &[(0, 0), (1, 0), (0, 1), (1, 1), (0, 2)],
            Self::Zig => &[(0, 0), (0, 1), (1, 1), (1, 2), (2, 2)],
            Self::Tee => &[(0, 0), (1, 0), (2, 0), (1, 1), (1, 2)],
        }
    }

    /// The cells of the piece after `rotation` quarter turns clockwise.
    pub fn cells(self, rotation: u8) -> Vec<(i32, i32)> {
        let size = self.box_size();
        let mut cells = self.base_cells().to_vec();
        for _ in 0..rotation % 4 {
            for cell in &mut cells {
                let (x, y) = *cell;
                // Rotate around the middle of the piece's box.
                *cell = (size - 1 - y, x);
            }
        }
        cells
    }

    /// The piece's gem color.
    pub const fn rgb(self) -> (u8, u8, u8) {
        match self {
            Self::Bar => (236, 120, 160),
            Self::Elbow => (96, 212, 196),
            Self::Square => (240, 196, 110),
            Self::Long => (152, 124, 244),
            Self::Plus => (104, 204, 120),
            Self::Arch => (234, 112, 90),
            Self::Hook => (96, 156, 240),
            Self::Zig => (204, 224, 116),
            Self::Tee => (222, 150, 232),
        }
    }
}

/// A piece on the board: its kind, rotation and the position of its box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Piece {
    pub kind: Kind,
    pub rotation: u8,
    pub x: i32,
    pub y: i32,
}

impl Piece {
    /// A piece of `kind` at the spawn position (top middle of the board).
    pub fn spawn(kind: Kind) -> Self {
        let top = kind
            .base_cells()
            .iter()
            .map(|cell| cell.1)
            .min()
            .unwrap_or(0);
        Self {
            kind,
            rotation: 0,
            x: (COLS as i32 - kind.box_size()) / 2,
            y: -top,
        }
    }

    /// The absolute board cells of the piece.
    pub fn cells(self) -> Vec<(i32, i32)> {
        self.kind
            .cells(self.rotation)
            .into_iter()
            .map(|(x, y)| (x + self.x, y + self.y))
            .collect()
    }
}

/// The stack of locked cells.
#[derive(Clone, Debug)]
pub struct Board {
    cells: [[Option<Kind>; COLS]; ROWS],
}

impl Default for Board {
    fn default() -> Self {
        Self {
            cells: [[None; COLS]; ROWS],
        }
    }
}

impl Board {
    /// Empties the board.
    pub fn reset(&mut self) {
        self.cells = [[None; COLS]; ROWS];
    }

    /// The locked piece at `(x, y)`, if any.
    pub fn get(&self, x: usize, y: usize) -> Option<Kind> {
        self.cells
            .get(y)
            .and_then(|row| row.get(x))
            .copied()
            .flatten()
    }

    /// Whether `piece` overlaps a wall, the floor or a locked cell.
    pub fn collides(&self, piece: &Piece) -> bool {
        self.collides_at(piece, 0, 0)
    }

    /// Whether `piece` shifted by `(dx, dy)` would collide.
    pub fn collides_at(&self, piece: &Piece, dx: i32, dy: i32) -> bool {
        piece.cells().iter().any(|&(x, y)| {
            let (x, y) = (x + dx, y + dy);
            let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y)) else {
                return true;
            };
            if x >= COLS || y >= ROWS {
                return true;
            }
            self.cells[y][x].is_some()
        })
    }

    /// How many rows the piece can fall before it touches something.
    pub fn drop_distance(&self, piece: &Piece) -> i32 {
        let mut distance = 0;
        while !self.collides_at(piece, 0, distance + 1) {
            distance += 1;
        }
        distance
    }

    /// Writes the piece's cells into the board.
    pub fn lock(&mut self, piece: &Piece) {
        for (x, y) in piece.cells() {
            let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y)) else {
                continue;
            };
            if x < COLS && y < ROWS {
                self.cells[y][x] = Some(piece.kind);
            }
        }
    }

    /// The indices of every complete row.
    pub fn full_rows(&self) -> Vec<usize> {
        (0..ROWS)
            .filter(|&row| self.cells[row].iter().all(Option::is_some))
            .collect()
    }

    /// Removes `rows` and drops everything above them down.
    pub fn clear_rows(&mut self, rows: &[usize]) {
        if rows.is_empty() {
            return;
        }
        let mut write = ROWS;
        for read in (0..ROWS).rev() {
            if rows.contains(&read) {
                continue;
            }
            write -= 1;
            self.cells[write] = self.cells[read];
        }
        for row in &mut self.cells[..write] {
            *row = [None; COLS];
        }
    }

    /// For tests: sets one cell.
    #[cfg(test)]
    pub(crate) fn set(&mut self, x: usize, y: usize, kind: Kind) {
        self.cells[y][x] = Some(kind);
    }
}

/// The screen the game is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Title,
    Playing,
    Paused,
    GameOver,
    Settings,
}

/// A sound the game wants to play. The rules only queue these; [`crate::sound`] turns them
/// into audio, so the game still works on machines without an audio device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sfx {
    /// A new run started.
    Start,
    /// A piece rotated.
    Rotate,
    /// A piece went into the hold slot.
    Hold,
    /// A hard drop landed.
    Drop,
    /// A piece locked in place without clearing a line.
    Lock,
    /// This many lines were cleared.
    Clear(usize),
    /// A new level was reached.
    LevelUp,
    /// The stack reached the top.
    GameOver,
    /// A menu or settings item moved.
    Blip,
    /// A setting changed.
    Select,
    /// The game was paused or resumed.
    Pause,
}

/// How wide each playfield cell is drawn, which zooms the whole board.
///
/// In the native window the grid keeps the same font size, so drawing wider cells makes the
/// playfield and panels bigger on screen. If the window is too narrow for the chosen scale,
/// [`Scale::fitted`] falls back to the largest one that fits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Scale {
    /// One character per cell: a small board.
    Small,
    /// Two characters per cell: the normal, beveled look.
    #[default]
    Normal,
    /// Four characters per cell: a big board.
    Large,
}

impl Scale {
    /// The name shown in the settings screen.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Small => "SMALL",
            Self::Normal => "NORMAL",
            Self::Large => "LARGE",
        }
    }

    /// How many characters wide one cell is.
    pub const fn cell_width(self) -> u16 {
        match self {
            Self::Small => 1,
            Self::Normal => 2,
            Self::Large => 4,
        }
    }

    /// The width of the playfield, borders included, at this scale.
    pub const fn board_width(self) -> u16 {
        COLS as u16 * self.cell_width() + 2
    }

    /// The largest scale whose board fits in `width` characters (never below [`Scale::Small`]).
    pub const fn fitted(self, width: u16) -> Self {
        let mut scale = self;
        loop {
            if scale.index() == 0 || scale.board_width() <= width {
                return scale;
            }
            scale = scale.shifted(-1);
        }
    }

    /// The position in the scale order.
    pub const fn index(self) -> usize {
        match self {
            Self::Small => 0,
            Self::Normal => 1,
            Self::Large => 2,
        }
    }

    /// The scale at `index`, wrapped into range.
    pub const fn from_index(index: usize) -> Self {
        match index % 3 {
            0 => Self::Small,
            1 => Self::Normal,
            _ => Self::Large,
        }
    }

    /// The next scale, `steps` positions away (wrapping).
    pub const fn shifted(self, steps: i32) -> Self {
        let index = (self.index() as i32 + steps).rem_euclid(3);
        Self::from_index(index as usize)
    }
}

/// How fast holding the down key moves a piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DropSpeed {
    /// About six rows per second.
    Slow,
    /// About eight rows per second.
    #[default]
    Normal,
    /// About fourteen rows per second.
    Fast,
}

impl DropSpeed {
    /// The name shown in the settings screen.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Slow => "SLOW",
            Self::Normal => "NORMAL",
            Self::Fast => "FAST",
        }
    }

    /// Seconds per row while the down key is held.
    pub const fn interval(self) -> f32 {
        match self {
            Self::Slow => 0.17,
            Self::Normal => 0.12,
            Self::Fast => 0.07,
        }
    }

    /// The position in [`DropSpeed::ALL`].
    pub const fn index(self) -> usize {
        match self {
            Self::Slow => 0,
            Self::Normal => 1,
            Self::Fast => 2,
        }
    }

    /// The speed at `index`, wrapped into range.
    pub const fn from_index(index: usize) -> Self {
        match index % 3 {
            0 => Self::Slow,
            1 => Self::Normal,
            _ => Self::Fast,
        }
    }

    /// The speed `steps` positions away (wrapping).
    pub const fn shifted(self, steps: i32) -> Self {
        let index = (self.index() as i32 + steps).rem_euclid(3);
        Self::from_index(index as usize)
    }
}

/// The master volume of the sound effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Volume {
    Low,
    #[default]
    Medium,
    High,
}

impl Volume {
    /// The name shown in the settings screen.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Low => "LOW",
            Self::Medium => "MEDIUM",
            Self::High => "HIGH",
        }
    }

    /// The volume passed to the audio mixer, `0.0..=1.0`.
    pub const fn level(self) -> f32 {
        match self {
            Self::Low => 0.45,
            Self::Medium => 0.7,
            Self::High => 0.95,
        }
    }

    /// The position in [`Volume::ALL`].
    pub const fn index(self) -> usize {
        match self {
            Self::Low => 0,
            Self::Medium => 1,
            Self::High => 2,
        }
    }

    /// The volume at `index`, wrapped into range.
    pub const fn from_index(index: usize) -> Self {
        match index % 3 {
            0 => Self::Low,
            1 => Self::Medium,
            _ => Self::High,
        }
    }

    /// The volume `steps` positions away (wrapping).
    pub const fn shifted(self, steps: i32) -> Self {
        let index = (self.index() as i32 + steps).rem_euclid(3);
        Self::from_index(index as usize)
    }
}

/// Everything the player can change in the settings screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Whether sound effects play.
    pub sound: bool,
    /// Master volume of the effects.
    pub volume: Volume,
    /// Speed of the down key.
    pub soft_drop: DropSpeed,
    /// Size of the playfield (the `+` / `-` zoom).
    pub scale: Scale,
    /// Whether the game window opens fullscreen.
    pub fullscreen: bool,
    /// Whether the landing shadow is drawn.
    pub shadow: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            sound: true,
            volume: Volume::Medium,
            soft_drop: DropSpeed::Normal,
            scale: Scale::Normal,
            fullscreen: false,
            shadow: true,
        }
    }
}

impl Settings {
    /// How many rows the settings screen shows.
    pub const ROWS: usize = 6;

    /// The name of the setting on `row`.
    pub const fn label(row: usize) -> &'static str {
        match row {
            0 => "SOUND",
            1 => "VOLUME",
            2 => "DOWN KEY",
            3 => "ZOOM",
            4 => "FULLSCREEN",
            5 => "SHADOW",
            _ => "",
        }
    }

    /// How the setting on `row` is drawn: an `ON / OFF` switch or a named choice.
    pub fn value(self, row: usize) -> &'static str {
        match row {
            0 => on_off(self.sound),
            1 => self.volume.label(),
            2 => self.soft_drop.label(),
            3 => self.scale.label(),
            4 => on_off(self.fullscreen),
            5 => on_off(self.shadow),
            _ => "",
        }
    }

    /// Moves the setting on `row` by `direction`; returns whether anything changed.
    pub fn adjust(&mut self, row: usize, direction: i32) -> bool {
        let step = direction.signum();
        let before = *self;
        match row {
            0 => self.sound = step > 0,
            1 => self.volume = self.volume.shifted(step),
            2 => self.soft_drop = self.soft_drop.shifted(step),
            3 => self.scale = self.scale.shifted(step),
            4 => self.fullscreen = step > 0,
            5 => self.shadow = step > 0,
            _ => {}
        }
        *self != before
    }

    /// Flips a switch or steps through a choice; returns whether anything changed.
    pub fn toggle(&mut self, row: usize) -> bool {
        match row {
            0 => {
                self.sound = !self.sound;
                true
            }
            4 => {
                self.fullscreen = !self.fullscreen;
                true
            }
            5 => {
                self.shadow = !self.shadow;
                true
            }
            _ => self.adjust(row, 1),
        }
    }

    /// Reads the settings from a save file, using defaults for missing values.
    pub fn load(save: &SaveFile) -> Self {
        let defaults = Self::default();
        Self {
            sound: save.get_or("sound", defaults.sound),
            volume: Volume::from_index(
                save.get_or("volume", defaults.volume.index() as u32) as usize
            ),
            soft_drop: DropSpeed::from_index(
                save.get_or("soft_drop", defaults.soft_drop.index() as u32) as usize,
            ),
            scale: Scale::from_index(save.get_or("scale", defaults.scale.index() as u32) as usize),
            fullscreen: save.get_or("fullscreen", defaults.fullscreen),
            shadow: save.get_or("shadow", defaults.shadow),
        }
    }

    /// Writes the settings to a save file.
    pub fn write(self, save: &mut SaveFile) {
        save.set("sound", self.sound);
        save.set("volume", self.volume.index() as u32);
        save.set("soft_drop", self.soft_drop.index() as u32);
        save.set("scale", self.scale.index() as u32);
        save.set("fullscreen", self.fullscreen);
        save.set("shadow", self.shadow);
    }
}

fn on_off(value: bool) -> &'static str {
    if value { "ON" } else { "OFF" }
}

/// A line-clear animation in progress.
#[derive(Clone, Debug)]
pub struct Clearing {
    pub rows: Vec<usize>,
    pub timer: f32,
}

/// A short message shown over the board after a clear.
#[derive(Clone, Debug)]
pub struct Banner {
    pub text: String,
    pub timer: f32,
}

/// The whole game state.
pub struct Cascade {
    pub board: Board,
    pub active: Option<Piece>,
    pub next: VecDeque<Kind>,
    pub hold: Option<Kind>,
    pub can_hold: bool,
    pub score: u32,
    pub lines: u32,
    pub level: u32,
    pub best: u32,
    pub mode: Mode,
    pub clearing: Option<Clearing>,
    pub banner: Option<Banner>,
    pub time: f32,
    /// The player's saved preferences.
    pub settings: Settings,
    /// The highlighted row of the settings screen.
    pub settings_row: usize,
    settings_return: Mode,
    /// A fullscreen change the window should apply on the next frame.
    window_action: Option<bool>,
    sfx: Vec<Sfx>,
    gravity: f32,
    lock_timer: f32,
    lock_resets: u8,
    das_dir: i32,
    das_timer: f32,
    combo: u32,
    bag: Vec<Kind>,
    rng: Rng,
    save: SaveFile,
}

impl Cascade {
    /// Loads the best score and starts on the title screen.
    pub fn new() -> Self {
        let save = SaveFile::open(SAVE_APP);
        let best = save.get_or("best", 0);
        let settings = Settings::load(&save);
        let mut game = Self {
            board: Board::default(),
            active: None,
            next: VecDeque::new(),
            hold: None,
            can_hold: true,
            score: 0,
            lines: 0,
            level: 1,
            best,
            mode: Mode::Title,
            clearing: None,
            banner: None,
            time: 0.0,
            settings,
            settings_row: 0,
            settings_return: Mode::Title,
            window_action: None,
            sfx: Vec::new(),
            gravity: 0.0,
            lock_timer: 0.0,
            lock_resets: 0,
            das_dir: 0,
            das_timer: 0.0,
            combo: 0,
            bag: Vec::new(),
            rng: Rng::from_time(),
            save,
        };
        game.fill_queue();
        game
    }

    /// One fixed update: menu keys and, while playing, the whole game step.
    pub fn tick(&mut self, dt: f32, input: &InputState) {
        self.time += dt;
        if let Some(banner) = self.banner.as_mut() {
            banner.timer -= dt;
        }
        if self.banner.as_ref().is_some_and(|b| b.timer <= 0.0) {
            self.banner = None;
        }

        match self.mode {
            Mode::Title => {
                if confirm(input) {
                    self.start_game();
                } else if typed(input, &['o', 'O']) {
                    self.open_settings();
                } else {
                    self.handle_zoom(input);
                }
            }
            Mode::Playing => {
                if pressed(input, KeyCode::Esc) || typed(input, &['p', 'P']) {
                    self.mode = Mode::Paused;
                    self.sfx.push(Sfx::Pause);
                    self.update_best();
                    self.save_best();
                    return;
                }
                if typed(input, &['q', 'Q']) {
                    self.back_to_title();
                    return;
                }
                if typed(input, &['r', 'R']) {
                    self.start_game();
                    return;
                }
                if typed(input, &['o', 'O']) {
                    self.open_settings();
                    return;
                }
                self.handle_zoom(input);
                self.update_playing(dt, input);
            }
            Mode::Paused => {
                if pressed(input, KeyCode::Esc) || typed(input, &['p', 'P']) {
                    self.mode = Mode::Playing;
                    self.sfx.push(Sfx::Pause);
                } else if typed(input, &['q', 'Q']) {
                    self.back_to_title();
                } else if typed(input, &['r', 'R']) {
                    self.start_game();
                } else if typed(input, &['o', 'O']) {
                    self.open_settings();
                } else {
                    self.handle_zoom(input);
                }
            }
            Mode::GameOver => {
                if confirm(input) || typed(input, &['r', 'R']) {
                    self.start_game();
                } else if pressed(input, KeyCode::Esc) || typed(input, &['q', 'Q']) {
                    self.back_to_title();
                }
            }
            Mode::Settings => self.update_settings(input),
        }
    }

    /// Queues the sound effects produced since the last call (empty when sound is off).
    pub fn take_sfx(&mut self) -> Vec<Sfx> {
        std::mem::take(&mut self.sfx)
    }

    /// The fullscreen change the window should apply, if the player just asked for one.
    pub fn take_window_action(&mut self) -> Option<bool> {
        self.window_action.take()
    }

    /// Opens the settings screen, remembering where to return to.
    pub fn open_settings(&mut self) {
        self.settings_return = match self.mode {
            Mode::Playing => Mode::Paused,
            mode => mode,
        };
        self.mode = Mode::Settings;
        self.settings_row = 0;
        self.sfx.push(Sfx::Blip);
    }

    /// Keys and changes on the settings screen.
    fn update_settings(&mut self, input: &InputState) {
        let rows = Settings::ROWS;
        let mut moved = false;
        if pressed(input, KeyCode::Up) || typed(input, &['w', 'W']) {
            self.settings_row = (self.settings_row + rows - 1) % rows;
            moved = true;
        }
        if pressed(input, KeyCode::Down) || typed(input, &['s', 'S']) {
            self.settings_row = (self.settings_row + 1) % rows;
            moved = true;
        }

        let row = self.settings_row;
        let mut changed = false;
        if pressed(input, KeyCode::Left) || typed(input, &['a', 'A', '-', '_']) {
            changed |= self.settings.adjust(row, -1);
        }
        if pressed(input, KeyCode::Right) || typed(input, &['d', 'D', '+', '=']) {
            changed |= self.settings.adjust(row, 1);
        }
        if pressed(input, KeyCode::Enter) || typed(input, &[' ']) {
            changed |= self.settings.toggle(row);
        }

        if changed {
            if row == 4 {
                self.window_action = Some(self.settings.fullscreen);
            }
            self.sfx.push(Sfx::Select);
            self.save_settings();
        }
        if moved && !changed {
            self.sfx.push(Sfx::Blip);
        }
        if pressed(input, KeyCode::Esc) || typed(input, &['o', 'O', 'q', 'Q']) {
            self.mode = self.settings_return;
            self.sfx.push(Sfx::Blip);
        }
    }

    /// The `-` / `+` keys zoom the playfield (or the `[` / `]` pair).
    fn handle_zoom(&mut self, input: &InputState) {
        if pressed(input, KeyCode::Char('+')) || typed(input, &['=', ']']) {
            self.zoom(1);
        } else if pressed(input, KeyCode::Char('-')) || typed(input, &['_', '[']) {
            self.zoom(-1);
        }
    }

    /// Changes the playfield scale and saves it. In the window this makes the board and the
    /// panels bigger or smaller; a scale too wide for the window falls back to a smaller one.
    pub fn zoom(&mut self, steps: i32) {
        let scale = self.settings.scale.shifted(steps);
        if scale != self.settings.scale {
            self.settings.scale = scale;
            self.save_settings();
            self.sfx.push(Sfx::Select);
        }
    }

    /// Resets everything and starts a new game.
    pub fn start_game(&mut self) {
        self.board.reset();
        self.active = None;
        self.next.clear();
        self.bag.clear();
        self.hold = None;
        self.can_hold = true;
        self.score = 0;
        self.lines = 0;
        self.level = 1;
        self.combo = 0;
        self.gravity = 0.0;
        self.lock_timer = 0.0;
        self.lock_resets = 0;
        self.das_dir = 0;
        self.das_timer = 0.0;
        self.clearing = None;
        self.banner = None;
        self.mode = Mode::Playing;
        self.spawn_next();
        self.sfx.push(Sfx::Start);
    }

    /// Ends the current run and shows the title screen.
    pub fn back_to_title(&mut self) {
        self.update_best();
        self.save_best();
        self.mode = Mode::Title;
        self.active = None;
        self.clearing = None;
        self.sfx.push(Sfx::Blip);
    }

    /// How many seconds between gravity steps at the current level.
    pub fn drop_interval(&self) -> f32 {
        let level = i32::try_from(self.level.saturating_sub(1)).unwrap_or(0);
        (0.85 * 0.85_f32.powi(level)).max(0.045)
    }

    fn update_playing(&mut self, dt: f32, input: &InputState) {
        // A line clear freezes the board for a moment.
        if let Some(mut clearing) = self.clearing.take() {
            clearing.timer += dt;
            if clearing.timer >= CLEAR_TIME {
                self.finish_clear(&clearing.rows);
            } else {
                self.clearing = Some(clearing);
            }
            return;
        }
        if self.active.is_none() {
            self.spawn_next();
        }
        if self.active.is_none() {
            return;
        }

        // Horizontal movement with delay and repeat.
        if pressed(input, KeyCode::Left) || typed(input, &['a', 'A']) {
            self.das_dir = -1;
            self.das_timer = DAS_DELAY;
            self.shift(-1);
        }
        if pressed(input, KeyCode::Right) || typed(input, &['d', 'D']) {
            self.das_dir = 1;
            self.das_timer = DAS_DELAY;
            self.shift(1);
        }
        let held = match self.das_dir {
            -1 => {
                input.is_down(KeyCode::Left)
                    || input.any_down(&[KeyCode::Char('a'), KeyCode::Char('A')])
            }
            1 => {
                input.is_down(KeyCode::Right)
                    || input.any_down(&[KeyCode::Char('d'), KeyCode::Char('D')])
            }
            _ => false,
        };
        if held {
            self.das_timer -= dt;
            while self.das_timer <= 0.0 {
                self.shift(self.das_dir);
                self.das_timer += DAS_REPEAT;
            }
        } else {
            self.das_dir = 0;
        }

        // Rotation.
        if pressed(input, KeyCode::Up) || typed(input, &['x', 'X']) || typed(input, &['w', 'W']) {
            self.rotate(1);
        }
        if typed(input, &['z', 'Z']) {
            self.rotate(-1);
        }

        let hard_drop = typed(input, &[' ']);
        if !hard_drop && typed(input, &['c', 'C']) {
            self.hold_piece();
        }
        if hard_drop {
            self.hard_drop();
        }

        // Gravity: the normal speed, or a fast soft drop while Down is held.
        let soft = input.is_down(KeyCode::Down)
            || input.any_down(&[KeyCode::Char('s'), KeyCode::Char('S')]);
        let interval = if soft {
            self.settings.soft_drop.interval()
        } else {
            self.drop_interval()
        };
        self.gravity += dt;
        while self.gravity >= interval {
            self.gravity -= interval;
            if !self.step_down(soft) {
                self.gravity = 0.0;
                break;
            }
        }

        // A resting piece starts the lock timer.
        if let Some(piece) = self.active {
            if self.board.collides_at(&piece, 0, 1) {
                self.lock_timer += dt;
                if self.lock_timer >= LOCK_DELAY {
                    self.lock_active(false);
                }
            } else {
                self.lock_timer = 0.0;
            }
        }
    }

    /// Moves the active piece one column; returns `false` when blocked.
    fn shift(&mut self, dx: i32) {
        let Some(piece) = self.active else {
            return;
        };
        if self.board.collides_at(&piece, dx, 0) {
            return;
        }
        self.active = Some(Piece {
            x: piece.x + dx,
            ..piece
        });
        self.touch_lock_delay();
    }

    /// Rotates the active piece with simple wall kicks.
    fn rotate(&mut self, direction: i32) {
        let Some(piece) = self.active else {
            return;
        };
        let rotation = (i32::from(piece.rotation) + direction).rem_euclid(4);
        let Ok(rotation) = u8::try_from(rotation) else {
            return;
        };
        let kicks: [(i32, i32); 8] = if direction > 0 {
            [
                (0, 0),
                (-1, 0),
                (1, 0),
                (-2, 0),
                (2, 0),
                (0, -1),
                (-1, -1),
                (1, -1),
            ]
        } else {
            [
                (0, 0),
                (1, 0),
                (-1, 0),
                (2, 0),
                (-2, 0),
                (0, -1),
                (1, -1),
                (-1, -1),
            ]
        };
        // A tall piece turned near the top would stick out above the well: it is pushed
        // down just far enough to fit, before the kicks are tried.
        let above = Piece { rotation, ..piece }
            .cells()
            .iter()
            .map(|cell| cell.1)
            .min()
            .map_or(0, |top| (-top).max(0));
        for (dx, dy) in kicks {
            let candidate = Piece {
                rotation,
                x: piece.x + dx,
                y: piece.y + dy + above,
                ..piece
            };
            if !self.board.collides(&candidate) {
                self.active = Some(candidate);
                self.touch_lock_delay();
                self.sfx.push(Sfx::Rotate);
                return;
            }
        }
    }

    /// Swaps the active piece with the held one (once per piece).
    fn hold_piece(&mut self) {
        if !self.can_hold {
            return;
        }
        let Some(current) = self.active else {
            return;
        };
        let kind = if let Some(held) = self.hold {
            self.hold = Some(current.kind);
            held
        } else {
            self.hold = Some(current.kind);
            self.take_next()
        };
        let piece = Piece::spawn(kind);
        self.can_hold = false;
        self.gravity = 0.0;
        self.lock_timer = 0.0;
        self.lock_resets = 0;
        self.das_dir = 0;
        self.sfx.push(Sfx::Hold);
        if self.board.collides(&piece) {
            self.active = None;
            self.game_over();
        } else {
            self.active = Some(piece);
        }
    }

    /// Drops the piece to the floor and locks it.
    fn hard_drop(&mut self) {
        let Some(piece) = self.active else {
            return;
        };
        let distance = self.board.drop_distance(&piece);
        if distance > 0 {
            self.score += u32::try_from(distance).unwrap_or(0) * 2;
            self.active = Some(Piece {
                y: piece.y + distance,
                ..piece
            });
        }
        self.update_best();
        self.lock_active(true);
    }

    /// Moves the active piece down one row; returns `false` when it cannot.
    fn step_down(&mut self, award: bool) -> bool {
        let Some(piece) = self.active else {
            return false;
        };
        if self.board.collides_at(&piece, 0, 1) {
            return false;
        }
        self.active = Some(Piece {
            y: piece.y + 1,
            ..piece
        });
        self.lock_timer = 0.0;
        self.lock_resets = 0;
        if award {
            self.score += 1;
            self.update_best();
        }
        true
    }

    /// After a move or rotation, gives a resting piece a little more time.
    fn touch_lock_delay(&mut self) {
        if self.lock_timer > 0.0 && self.lock_resets < MAX_LOCK_RESETS {
            self.lock_timer = 0.0;
            self.lock_resets += 1;
        }
    }

    /// Writes the active piece into the board and starts a clear or the next piece.
    fn lock_active(&mut self, hard_drop: bool) {
        let Some(piece) = self.active.take() else {
            return;
        };
        if hard_drop {
            self.sfx.push(Sfx::Drop);
        }
        self.board.lock(&piece);
        let rows = self.board.full_rows();
        self.gravity = 0.0;
        self.lock_timer = 0.0;
        self.lock_resets = 0;
        self.das_dir = 0;
        if rows.is_empty() {
            self.combo = 0;
            if !hard_drop {
                self.sfx.push(Sfx::Lock);
            }
            self.spawn_next();
        } else {
            self.sfx.push(Sfx::Clear(rows.len()));
            self.clearing = Some(Clearing { rows, timer: 0.0 });
        }
    }

    /// Applies a finished line clear: score, level and the next piece.
    fn finish_clear(&mut self, rows: &[usize]) {
        let count = rows.len();
        self.board.clear_rows(rows);
        let old_level = self.level;
        let base = match count {
            1 => 100,
            2 => 300,
            3 => 500,
            4 => 800,
            _ => 1200,
        };
        self.combo += 1;
        let mut gained = base * old_level;
        if self.combo > 1 {
            gained += 50 * (self.combo - 1) * old_level;
        }
        self.score += gained;
        self.lines += u32::try_from(count).unwrap_or(0);
        self.level = 1 + self.lines / 10;
        self.update_best();

        let name = match count {
            1 => "SINGLE",
            2 => "DOUBLE",
            3 => "TRIPLE",
            4 => "QUAD",
            _ => "CASCADE!",
        };
        let text = if self.level > old_level {
            self.sfx.push(Sfx::LevelUp);
            format!("LEVEL {}", self.level)
        } else if self.combo > 1 {
            format!("{name}  x{}", self.combo)
        } else {
            name.to_owned()
        };
        self.banner = Some(Banner { text, timer: 1.1 });
        self.clearing = None;
        self.spawn_next();
    }

    /// Pulls the next piece from the queue and puts it on the board.
    fn spawn_next(&mut self) {
        let kind = self.take_next();
        let piece = Piece::spawn(kind);
        self.can_hold = true;
        self.gravity = 0.0;
        self.lock_timer = 0.0;
        self.lock_resets = 0;
        self.das_dir = 0;
        if self.board.collides(&piece) {
            self.active = None;
            self.game_over();
        } else {
            self.active = Some(piece);
        }
    }

    fn take_next(&mut self) -> Kind {
        self.fill_queue();
        let kind = self.next.pop_front().unwrap_or(Kind::Square);
        self.fill_queue();
        kind
    }

    fn fill_queue(&mut self) {
        while self.next.len() < 5 {
            if self.bag.is_empty() {
                self.bag.extend_from_slice(&Kind::ALL);
                self.rng.shuffle(&mut self.bag);
            }
            match self.bag.pop() {
                Some(kind) => self.next.push_back(kind),
                None => break,
            }
        }
    }

    fn game_over(&mut self) {
        self.mode = Mode::GameOver;
        self.active = None;
        self.clearing = None;
        self.banner = None;
        self.sfx.push(Sfx::GameOver);
        self.update_best();
        self.save_best();
    }

    fn update_best(&mut self) {
        if self.score > self.best {
            self.best = self.score;
        }
    }

    fn save_best(&mut self) {
        self.save.set("best", self.best);
        let _ = self.save.save();
    }

    fn save_settings(&mut self) {
        self.settings.write(&mut self.save);
        let _ = self.save.save();
    }
}

fn pressed(input: &InputState, key: KeyCode) -> bool {
    input.was_pressed(key)
}

fn typed(input: &InputState, chars: &[char]) -> bool {
    chars.iter().any(|&ch| input.was_pressed(KeyCode::Char(ch)))
}

fn confirm(input: &InputState) -> bool {
    pressed(input, KeyCode::Enter) || typed(input, &[' '])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_piece_keeps_its_distinct_cells_in_every_rotation() {
        for kind in Kind::ALL {
            let count = kind.base_cells().len();
            assert!((3..=5).contains(&count), "{kind:?} has {count} cells");
            for rotation in 0..4 {
                let cells = kind.cells(rotation);
                assert_eq!(cells.len(), count);
                for &(x, y) in &cells {
                    let size = kind.box_size();
                    assert!((0..size).contains(&x) && (0..size).contains(&y));
                }
                for (index, cell) in cells.iter().enumerate() {
                    assert!(
                        cells[index + 1..].iter().all(|other| other != cell),
                        "{kind:?} rotation {rotation} repeats {cell:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn every_rotation_returns_to_the_start() {
        for kind in Kind::ALL {
            let start = kind.cells(0);
            assert_eq!(kind.cells(4), start);
            assert_eq!(kind.cells(8), start);
        }
    }

    #[test]
    fn the_square_does_not_move_when_rotated() {
        let mut cells = Kind::Square.cells(0);
        cells.sort_unstable();
        for rotation in 1..4 {
            let mut rotated = Kind::Square.cells(rotation);
            rotated.sort_unstable();
            assert_eq!(rotated, cells);
        }
    }

    #[test]
    fn pieces_cannot_leave_the_playfield() {
        let board = Board::default();
        let piece = Piece {
            kind: Kind::Square,
            rotation: 0,
            x: -1,
            y: 0,
        };
        assert!(board.collides(&piece));
        let piece = Piece {
            kind: Kind::Square,
            rotation: 0,
            x: 0,
            y: -1,
        };
        assert!(board.collides(&piece), "above the top is outside");
        let piece = Piece {
            kind: Kind::Square,
            rotation: 0,
            x: COLS as i32 - 2,
            y: 0,
        };
        assert!(!board.collides(&piece));
        let piece = Piece {
            kind: Kind::Long,
            rotation: 0,
            x: COLS as i32 - 4,
            y: 0,
        };
        assert!(board.collides(&piece));
    }

    #[test]
    fn a_full_row_is_cleared_and_the_rows_above_fall() {
        let mut board = Board::default();
        for x in 0..COLS {
            board.set(x, ROWS - 1, Kind::Long);
        }
        board.set(0, ROWS - 2, Kind::Tee);
        assert_eq!(board.full_rows(), vec![ROWS - 1]);
        board.clear_rows(&[ROWS - 1]);
        assert_eq!(board.get(0, ROWS - 1), Some(Kind::Tee));
        assert_eq!(board.get(1, ROWS - 1), None);
        assert_eq!(board.get(0, ROWS - 2), None);
    }

    #[test]
    fn dropping_stops_on_the_stack() {
        let mut board = Board::default();
        board.set(4, ROWS - 2, Kind::Long);
        let piece = Piece {
            kind: Kind::Tee,
            rotation: 0,
            x: 3,
            y: 0,
        };
        // The tee's stem (column 4) ends in row 2, so it rests on row ROWS - 2 after
        // ROWS - 5 steps.
        assert_eq!(board.drop_distance(&piece), ROWS as i32 - 5);
    }

    #[test]
    fn the_queue_always_has_a_piece() {
        let mut game = Cascade::new();
        for _ in 0..100 {
            let _ = game.take_next();
            assert_eq!(game.next.len(), 5);
        }
    }

    #[test]
    fn every_screen_size_renders() {
        use vnce::core::{Buffer, Size};

        let mut game = Cascade::new();
        game.start_game();
        for x in 0..COLS {
            game.board.set(x, ROWS - 1, Kind::Long);
        }
        game.clearing = Some(Clearing {
            rows: vec![ROWS - 1],
            timer: 0.1,
        });
        game.banner = Some(Banner {
            text: "CASCADE!".to_owned(),
            timer: 1.0,
        });

        for mode in [
            Mode::Playing,
            Mode::Paused,
            Mode::GameOver,
            Mode::Title,
            Mode::Settings,
        ] {
            game.mode = mode;
            game.settings_row = 2;
            for scale in [Scale::Small, Scale::Normal, Scale::Large] {
                game.settings.scale = scale;
                for (width, height) in [
                    (24, 22),
                    (30, 22),
                    (40, 24),
                    (42, 24),
                    (56, 24),
                    (80, 24),
                    (120, 40),
                    (23, 21),
                    (26, 24),
                    (60, 26),
                ] {
                    let mut buffer = Buffer::empty(Size::new(width, height));
                    let area = buffer.area();
                    crate::ui::draw(&mut buffer, area, &game, &crate::ui::Scenery::PLAIN);
                    // And with a backdrop, which colors every cell.
                    let mut picture = vnce::raster::Canvas::new(width.into(), height.into());
                    crate::backdrop::paint(&mut picture, 1.0, 0.5);
                    let scenery = crate::ui::Scenery {
                        backdrop: Some(&picture),
                        renderer: "GPU",
                    };
                    crate::ui::draw(&mut buffer, area, &game, &scenery);
                }
            }
        }
    }

    #[test]
    fn the_scale_shrinks_to_fit_the_view() {
        assert_eq!(Scale::Large.fitted(120), Scale::Large);
        assert_eq!(Scale::Large.fitted(50), Scale::Large);
        assert_eq!(Scale::Large.fitted(42), Scale::Normal);
        assert_eq!(Scale::Large.fitted(26), Scale::Normal);
        assert_eq!(Scale::Large.fitted(24), Scale::Small);
        assert_eq!(Scale::Small.fitted(10), Scale::Small);
        assert_eq!(Scale::Small.board_width(), 14);
        assert_eq!(Scale::Normal.board_width(), 26);
        assert_eq!(Scale::Large.board_width(), 50);
    }

    #[test]
    fn every_piece_turns_right_after_it_spawns() {
        let mut game = Cascade::new();
        game.start_game();
        for kind in Kind::ALL {
            game.board.reset();
            game.active = Some(Piece::spawn(kind));
            for turn in 1..=4 {
                game.rotate(1);
                let piece = game.active.expect("the piece is still there");
                assert_eq!(piece.rotation, turn % 4, "{kind:?} did not turn");
                assert!(!game.board.collides(&piece));
            }
        }
    }

    #[test]
    fn the_game_queues_sound_effects() {
        let mut game = Cascade::new();
        let _ = game.take_sfx();
        game.start_game();
        assert_eq!(game.take_sfx(), vec![Sfx::Start]);

        game.rotate(1);
        assert!(game.take_sfx().contains(&Sfx::Rotate));

        game.hard_drop();
        let effects = game.take_sfx();
        assert!(effects.contains(&Sfx::Drop));
    }

    #[test]
    fn the_soft_drop_speeds_are_ordered() {
        assert!(DropSpeed::Slow.interval() > DropSpeed::Normal.interval());
        assert!(DropSpeed::Normal.interval() > DropSpeed::Fast.interval());
        // The default is deliberately calm: about eight rows per second.
        assert!(DropSpeed::default().interval() >= 0.1);
    }

    #[test]
    fn settings_change_and_wrap_around() {
        let mut settings = Settings::default();
        let start = settings;
        assert!(settings.adjust(1, 1));
        assert_eq!(settings.volume, start.volume.shifted(1));
        assert_eq!(settings.volume.shifted(-1), start.volume);
        assert!(!settings.adjust(9, 1), "bad rows are ignored");
        assert!(settings.toggle(0));
        assert!(!settings.sound);
        assert!(settings.toggle(0));
        assert!(settings.sound);
        assert!(settings.toggle(4));
        assert!(settings.fullscreen);
        assert!(settings.toggle(4));
        assert!(!settings.fullscreen);
        assert!(settings.toggle(5));
        assert!(!settings.shadow);
        assert!(settings.toggle(5));
        assert!(settings.shadow);

        let mut also = start;
        assert!(also.adjust(1, -1));
        assert_eq!(also.volume, Volume::Low);
        assert!(also.adjust(1, -1));
        assert_eq!(also.volume, Volume::High, "the choices wrap around");
        assert!(also.adjust(3, -1));
        assert_eq!(also.scale, Scale::Small);
        assert!(also.adjust(3, -1));
        assert_eq!(also.scale, Scale::Large, "the zoom wraps around");
    }
}
