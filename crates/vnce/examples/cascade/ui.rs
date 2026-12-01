//! Everything the game draws: the retro title screen, the playfield, the panels and the
//! pause / game-over overlays. It only uses the cell buffer, so it runs in the terminal and
//! in the native window alike.

use std::collections::VecDeque;

use vnce::core::{Buffer, Color, Rect, Style};
use vnce::raster::Canvas;
use vnce::ui::{Block, BorderType, Clear, Line, Widget};

use crate::game::{COLS, Cascade, Kind, Mode, Piece, ROWS, Scale, Settings};

// ---------------------------------------------------------------------------------------
// Theme: a deep teal cavern with gem-colored pieces.
// ---------------------------------------------------------------------------------------

const BG_TOP: Color = Color::rgb(8, 26, 32);
const BG_BOTTOM: Color = Color::rgb(3, 10, 14);
const BOARD_BG: Color = Color::rgb(5, 16, 20);
const PANEL_BG: Color = Color::rgb(9, 24, 30);
const GRID: Color = Color::rgb(22, 48, 56);
const BORDER: Color = Color::rgb(46, 94, 104);
const BORDER_HI: Color = Color::rgb(120, 226, 206);
const TEXT: Color = Color::rgb(214, 236, 232);
const MUTED: Color = Color::rgb(112, 150, 150);
const ACCENT: Color = Color::rgb(246, 186, 96);
const WHITE: Color = Color::rgb(246, 255, 252);
const PURPLE: Color = Color::rgb(222, 150, 232);
const CYAN: Color = Color::rgb(120, 226, 206);
const GREEN: Color = Color::rgb(170, 226, 120);
const DARK_TEXT: Color = Color::rgb(20, 16, 10);
const SELECT_BG: Color = Color::rgb(20, 58, 64);

/// The height of the playfield on screen, borders included.
const BOARD_H: u16 = ROWS as u16 + 2;

/// The geometry of one screen, computed from the terminal size.
struct Layout {
    board: Rect,
    hold: Option<Rect>,
    keys: Option<Rect>,
    next: Option<Rect>,
    stats: Option<Rect>,
    header: Option<Rect>,
    footer: Option<Rect>,
    /// Width of one playfield cell in characters.
    cell: u16,
    too_small: bool,
}

fn layout(area: Rect, scale: Scale) -> Layout {
    let too_small = area.width < 24 || area.height < BOARD_H;
    let scale = scale.fitted(area.width);
    let cell = scale.cell_width();
    let board_w = scale.board_width();
    let bars = area.height >= BOARD_H + 2;
    let header = bars.then(|| Rect::new(0, 0, area.width, 1));
    let footer = bars.then(|| Rect::new(0, area.height - 1, area.width, 1));
    let space = if bars { area.height - 2 } else { area.height };
    let board_y = if bars {
        1 + space.saturating_sub(BOARD_H) / 2
    } else {
        space.saturating_sub(BOARD_H) / 2
    };

    let two_panels = board_w + 34;
    let one_panel = board_w + 19;
    let (board_x, hold, keys, next, stats) = if area.width >= two_panels {
        // Board with a panel on each side.
        let start = (area.width - two_panels) / 2;
        let right = start + 17 + board_w + 2;
        (
            start + 17,
            Some(Rect::new(start, board_y, 15, 7)),
            Some(Rect::new(start, board_y + 8, 15, 16)),
            Some(Rect::new(right, board_y, 15, 16)),
            Some(Rect::new(right, board_y + 16, 15, 8)),
        )
    } else if area.width >= one_panel {
        // Board with one panel on the right.
        let start = (area.width - one_panel) / 2;
        let right = start + board_w + 2;
        (
            start,
            Some(Rect::new(right, board_y + 11, 15, 7)),
            None,
            Some(Rect::new(right, board_y, 15, 11)),
            Some(Rect::new(right, board_y + 18, 15, 6)),
        )
    } else {
        (
            area.width.saturating_sub(board_w) / 2,
            None,
            None,
            None,
            None,
        )
    };

    Layout {
        board: Rect::new(board_x, board_y, board_w, BOARD_H),
        hold,
        keys,
        next,
        stats,
        header,
        footer,
        cell,
        too_small,
    }
}

// ---------------------------------------------------------------------------------------
// Public entry point
// ---------------------------------------------------------------------------------------

/// What is drawn behind the game and by whom.
pub struct Scenery<'a> {
    /// The backdrop, one pixel per cell of the area (a plain gradient without it).
    pub backdrop: Option<&'a Canvas>,
    /// Which processor painted it ("GPU" or "CPU").
    pub renderer: &'a str,
}

impl Scenery<'_> {
    /// A plain gradient, for tests.
    #[cfg(test)]
    pub const PLAIN: Scenery<'static> = Scenery {
        backdrop: None,
        renderer: "CPU",
    };
}

/// Draws the whole screen for the current mode.
pub fn draw(buffer: &mut Buffer, area: Rect, game: &Cascade, scenery: &Scenery<'_>) {
    draw_background(buffer, area, scenery.backdrop);
    let layout = layout(area, game.settings.scale);
    if layout.too_small {
        draw_too_small(buffer, area);
        return;
    }
    if game.mode == Mode::Title {
        draw_title(buffer, area, game, scenery.renderer);
        return;
    }
    if game.mode == Mode::Settings {
        draw_settings(buffer, area, game);
        return;
    }

    draw_play(buffer, &layout, game, scenery.renderer);

    match game.mode {
        Mode::Paused => {
            dim(buffer, area, 0.42);
            draw_pause(buffer, area);
        }
        Mode::GameOver => {
            dim(buffer, area, 0.38);
            draw_game_over(buffer, area, game);
        }
        Mode::Title | Mode::Playing | Mode::Settings => {}
    }
}

// ---------------------------------------------------------------------------------------
// Background and title screen
// ---------------------------------------------------------------------------------------

fn draw_background(buffer: &mut Buffer, area: Rect, backdrop: Option<&Canvas>) {
    // The backdrop gives every cell its own background color.
    if let Some(picture) = backdrop.filter(|picture| {
        (picture.width(), picture.height()) == (u32::from(area.width), u32::from(area.height))
    }) {
        for y in 0..area.height {
            for x in 0..area.width {
                if let Some(pixel) = picture.get(u32::from(x), u32::from(y)) {
                    let color = Color::rgb(pixel.r, pixel.g, pixel.b);
                    buffer.set_style(
                        Rect::new(area.x + x, area.y + y, 1, 1),
                        Style::new().bg(color),
                    );
                }
            }
        }
        return;
    }
    for y in area.top()..area.bottom() {
        let t = if area.height > 1 {
            f32::from(y) / f32::from(area.height - 1)
        } else {
            0.0
        };
        let color = mix(BG_TOP, BG_BOTTOM, t);
        buffer.set_style(Rect::new(area.x, y, area.width, 1), Style::new().bg(color));
    }
}

fn draw_stars(buffer: &mut Buffer, area: Rect, time: f32) {
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            let hash = u32::from(x)
                .wrapping_mul(73_856_093)
                .wrapping_add(u32::from(y).wrapping_mul(19_349_663));
            if hash % 131 == 0 {
                let twinkle = ((time * 1.7 + (hash % 17) as f32).sin() * 0.5 + 0.5) * 0.8;
                let color = mix(Color::rgb(46, 54, 92), Color::rgb(190, 210, 255), twinkle);
                buffer.set_string(x, y, "·", Style::new().fg(color).bold());
            }
        }
    }
}

fn draw_title(buffer: &mut Buffer, area: Rect, game: &Cascade, renderer: &str) {
    draw_stars(buffer, area, game.time);

    let logo = "CASCADE";
    let logo_y = area.y + area.height / 2 - 8;
    let logo_width = big_width(logo);
    let logo_x = area.x + area.width.saturating_sub(logo_width) / 2;

    if area.width >= logo_width + 2 {
        // A dark drop shadow makes the neon letters pop.
        draw_logo(buffer, logo_x + 1, logo_y + 1, logo, true);
        draw_logo(buffer, logo_x, logo_y, logo, false);
    } else {
        center_text(
            buffer,
            area,
            logo_y + 2,
            "C A S C A D E",
            Style::new().fg(ACCENT).bold(),
        );
    }

    // Tag line and high score.
    let tag = if area.width >= 30 {
        "V N C E   A R C A D E"
    } else {
        "VNCE ARCADE"
    };
    let tag_y = logo_y + 7;
    center_text(buffer, area, tag_y, tag, Style::new().fg(MUTED).bold());

    let best = format!("HIGH SCORE   {}", number(game.best));
    center_text(
        buffer,
        area,
        tag_y + 3,
        &best,
        Style::new().fg(ACCENT).bold(),
    );

    // Blinking call to action.
    let prompt_y = tag_y + 6;
    let prompt = if area.width >= 32 {
        "PRESS ENTER TO START"
    } else {
        "ENTER  START"
    };
    if (game.time * 2.2).sin() > -0.15 {
        let width = u16::try_from(prompt.len()).unwrap_or(0) + 6;
        let x = area.x + area.width.saturating_sub(width) / 2;
        buffer.set_style(Rect::new(x, prompt_y, width, 1), Style::new().bg(ACCENT));
        buffer.set_string(x + 3, prompt_y, prompt, Style::new().fg(DARK_TEXT).bold());
    }

    if area.width >= 60 {
        center_text(
            buffer,
            area,
            prompt_y + 3,
            "← →  MOVE     ↑ / X  ROTATE     SPACE  DROP     + -  ZOOM",
            Style::new().fg(MUTED),
        );
        center_text(
            buffer,
            area,
            prompt_y + 4,
            "C  HOLD     P  PAUSE     O  OPTIONS     F11  SCREEN     Q  QUIT",
            Style::new().fg(MUTED),
        );
    }
    center_text(
        buffer,
        area,
        prompt_y + 2,
        "O   OPTIONS",
        Style::new().fg(CYAN).bold(),
    );

    let credit = format!("MADE WITH VNCE  ·  BACKDROP {renderer}  ·  V SWITCH");
    let credit = if credit.chars().count() <= usize::from(area.width) {
        credit
    } else {
        "MADE WITH VNCE".to_owned()
    };
    center_text(
        buffer,
        area,
        area.bottom().saturating_sub(1),
        &credit,
        Style::new().fg(Color::rgb(94, 82, 52)).bold(),
    );
}

fn draw_logo(buffer: &mut Buffer, x: u16, y: u16, text: &str, shadow: bool) {
    let colors = Kind::ALL;
    let mut left = x;
    for (index, ch) in text.chars().enumerate() {
        let color = if shadow {
            Color::rgb(26, 18, 38)
        } else {
            let (r, g, b) = colors[index % colors.len()].rgb();
            Color::rgb(r, g, b)
        };
        draw_big_text(buffer, left, y, &ch.to_string(), color);
        left += BIG_ADVANCE;
    }
}

const BIG_ADVANCE: u16 = 7;

fn big_width(text: &str) -> u16 {
    let count = u16::try_from(text.chars().count()).unwrap_or(0);
    count.saturating_mul(BIG_ADVANCE).saturating_sub(1)
}

/// Draws `text` in a 3 × 5 pixel font, every pixel being two cells wide (square pixels).
fn draw_big_text(buffer: &mut Buffer, x: u16, y: u16, text: &str, color: Color) {
    let mut left = x;
    for ch in text.chars() {
        let rows = glyph(ch);
        for (row, line) in rows.iter().enumerate() {
            for (col, pixel) in line.bytes().enumerate() {
                if pixel == b'#' {
                    let px = left + u16::try_from(col * 2).unwrap_or(0);
                    let py = y + u16::try_from(row).unwrap_or(0);
                    buffer.set_string(px, py, "  ", Style::new().bg(color));
                }
            }
        }
        left += BIG_ADVANCE;
    }
}

/// A tiny 3 × 5 font for the big arcade words.
fn glyph(ch: char) -> [&'static str; 5] {
    match ch {
        'A' => [".#.", "#.#", "###", "#.#", "#.#"],
        'B' => ["##.", "#.#", "##.", "#.#", "##."],
        'C' => [".##", "#..", "#..", "#..", ".##"],
        'D' => ["##.", "#.#", "#.#", "#.#", "##."],
        'E' => ["###", "#..", "##.", "#..", "###"],
        'F' => ["###", "#..", "##.", "#..", "#.."],
        'G' => [".##", "#..", "#.#", "#.#", ".##"],
        'H' => ["#.#", "#.#", "###", "#.#", "#.#"],
        'I' => ["###", ".#.", ".#.", ".#.", "###"],
        'J' => ["..#", "..#", "..#", "#.#", ".#."],
        'K' => ["#.#", "#.#", "##.", "#.#", "#.#"],
        'L' => ["#..", "#..", "#..", "#..", "###"],
        'M' => ["#.#", "###", "###", "#.#", "#.#"],
        'N' => ["#.#", "###", "###", "###", "#.#"],
        'O' => [".#.", "#.#", "#.#", "#.#", ".#."],
        'P' => ["##.", "#.#", "##.", "#..", "#.."],
        'Q' => [".#.", "#.#", "#.#", "##.", ".##"],
        'R' => ["##.", "#.#", "##.", "#.#", "#.#"],
        'S' => [".##", "#..", ".#.", "..#", "##."],
        'T' => ["###", ".#.", ".#.", ".#.", ".#."],
        'U' => ["#.#", "#.#", "#.#", "#.#", "###"],
        'V' => ["#.#", "#.#", "#.#", "#.#", ".#."],
        'W' => ["#.#", "#.#", "###", "###", "#.#"],
        'X' => ["#.#", "#.#", ".#.", "#.#", "#.#"],
        'Y' => ["#.#", "#.#", ".#.", ".#.", ".#."],
        'Z' => ["###", "..#", ".#.", "#..", "###"],
        '0' => ["###", "#.#", "#.#", "#.#", "###"],
        '1' => [".#.", "##.", ".#.", ".#.", "###"],
        '2' => ["##.", "..#", ".#.", "#..", "###"],
        '3' => ["##.", "..#", ".#.", "..#", "##."],
        '4' => ["#.#", "#.#", "###", "..#", "..#"],
        '5' => ["###", "#..", "##.", "..#", "##."],
        '6' => [".##", "#..", "###", "#.#", "###"],
        '7' => ["###", "..#", ".#.", ".#.", ".#."],
        '8' => ["###", "#.#", "###", "#.#", "###"],
        '9' => ["###", "#.#", "###", "..#", "##."],
        ':' => ["...", ".#.", "...", ".#.", "..."],
        '!' => [".#.", ".#.", ".#.", "...", ".#."],
        _ => ["...", "...", "...", "...", "..."],
    }
}

fn draw_too_small(buffer: &mut Buffer, area: Rect) {
    center_text(
        buffer,
        area,
        area.height / 2,
        "TERMINAL TOO SMALL",
        Style::new().fg(Color::rgb(255, 110, 120)).bold(),
    );
    center_text(
        buffer,
        area,
        area.height / 2 + 1,
        "NEED AT LEAST 24 x 24",
        Style::new().fg(MUTED),
    );
}

// ---------------------------------------------------------------------------------------
// The playfield
// ---------------------------------------------------------------------------------------

fn draw_play(buffer: &mut Buffer, layout: &Layout, game: &Cascade, renderer: &str) {
    if let Some(header) = layout.header {
        draw_header(buffer, header, game, layout.stats.is_none(), renderer);
    }
    if let Some(footer) = layout.footer {
        draw_footer(buffer, footer);
    }

    draw_board(
        buffer,
        layout.board,
        game,
        layout.header.is_none(),
        layout.cell,
    );

    if let Some(rect) = layout.hold {
        draw_hold(buffer, rect, game, layout.cell);
    }
    if let Some(rect) = layout.keys {
        draw_keys(buffer, rect);
    }
    if let Some(rect) = layout.next {
        draw_next(buffer, rect, &game.next, layout.cell);
    }
    if let Some(rect) = layout.stats {
        draw_stats(buffer, rect, game);
    }

    if let Some(banner) = &game.banner {
        let inner = layout.board.inner(1, 1);
        let width = u16::try_from(banner.text.chars().count()).unwrap_or(0) + 4;
        let x = inner.x + inner.width.saturating_sub(width) / 2;
        let y = inner.y + inner.height / 2;
        buffer.set_style(Rect::new(x, y, width, 1), Style::new().bg(ACCENT));
        buffer.set_string(x + 2, y, &banner.text, Style::new().fg(DARK_TEXT).bold());
    }
}

fn draw_header(buffer: &mut Buffer, header: Rect, game: &Cascade, compact: bool, renderer: &str) {
    buffer.set_style(header, Style::new().bg(PANEL_BG));
    if compact {
        let info = if header.width >= 36 {
            format!(
                "SCORE {}   LV {}   LINES {}",
                number(game.score),
                game.level,
                game.lines
            )
        } else {
            format!(
                "S {}  LV {}  {}",
                number(game.score),
                game.level,
                game.lines
            )
        };
        center_text(
            buffer,
            header,
            header.y,
            &info,
            Style::new().fg(TEXT).bold(),
        );
        return;
    }

    buffer.set_string(
        header.x + 2,
        header.y,
        "◆ CASCADE",
        Style::new().fg(ACCENT).bold(),
    );

    let best = format!("{renderer}  ·  BEST {}", number(game.best));
    let right = header
        .width
        .saturating_sub(u16::try_from(best.len()).unwrap_or(0) + 2);
    buffer.set_string(header.x + right, header.y, &best, Style::new().fg(MUTED));
}

fn draw_footer(buffer: &mut Buffer, footer: Rect) {
    buffer.set_style(footer, Style::new().bg(PANEL_BG));
    let text = if footer.width >= 86 {
        "←→ MOVE   ↑/X ROTATE   SPACE DROP   C HOLD   +- ZOOM   F11 SCREEN   V GPU   P PAUSE"
    } else if footer.width >= 80 {
        "←→ MOVE   ↑/X ROTATE   SPACE DROP   C HOLD   +- ZOOM   F11 SCREEN   P PAUSE"
    } else if footer.width >= 58 {
        "←→ MOVE   ↑/X ROTATE   C HOLD   +- ZOOM   F11 SCREEN"
    } else if footer.width >= 42 {
        "←→ MOVE   ↑ ROTATE   +- ZOOM   F11 SCREEN"
    } else {
        "+- ZOOM   P PAUSE"
    };
    center_text(buffer, footer, footer.y, text, Style::new().fg(MUTED));
}

fn draw_board(buffer: &mut Buffer, area: Rect, game: &Cascade, compact: bool, cell: u16) {
    let title = if compact {
        format!(" CASCADE · {} ", number(game.score))
    } else {
        " CASCADE ".to_owned()
    };
    let mut block = Block::bordered()
        .border_type(BorderType::Double)
        .border_style(Style::new().fg(BORDER_HI).bg(BOARD_BG))
        .style(Style::new().bg(BOARD_BG))
        .title(Line::styled(title, Style::new().fg(ACCENT).bold()).centered());
    if compact {
        block = block.title_bottom(
            Line::styled(format!(" LV {} ", game.level), Style::new().fg(CYAN)).right_aligned(),
        );
    }
    block.render(area, buffer);
    let inner = block.inner(area);
    if inner.is_empty() {
        return;
    }

    let clearing = game.clearing.as_ref();
    for row in 0..ROWS {
        let y = inner.y + u16::try_from(row).unwrap_or(0);
        for col in 0..COLS {
            let x = inner.x + u16::try_from(col).unwrap_or(0) * cell;
            if clearing.is_some_and(|c| c.rows.contains(&row)) {
                let on = ((clearing.map_or(0.0, |c| c.timer) * 26.0) as i32) % 2 == 0;
                let color = if on { WHITE } else { ACCENT };
                buffer.set_string(x, y, blank(cell), Style::new().bg(color));
            } else if let Some(kind) = game.board.get(col, row) {
                draw_block(buffer, x, y, kind, 1.0, cell);
            } else {
                buffer.set_string(x, y, grid_cell(cell), Style::new().fg(GRID).bg(BOARD_BG));
            }
        }
    }

    if game.mode != Mode::Playing {
        return;
    }

    let Some(piece) = game.active else {
        return;
    };

    // The shadow shows where the piece would land.
    let distance = game.board.drop_distance(&piece);
    if game.settings.shadow && distance > 0 {
        let (r, g, b) = piece.kind.rgb();
        let tint = mix(BOARD_BG, Color::rgb(r, g, b), 0.24);
        for (x, y) in piece.cells() {
            let y = y + distance;
            if (0..COLS as i32).contains(&x) && (0..ROWS as i32).contains(&y) {
                let px = inner.x + u16::try_from(x).unwrap_or(0) * cell;
                let py = inner.y + u16::try_from(y).unwrap_or(0);
                buffer.set_string(px, py, blank(cell), Style::new().bg(tint));
            }
        }
    }

    draw_piece(buffer, inner, piece, 1.0, cell);
}

fn draw_piece(buffer: &mut Buffer, inner: Rect, piece: Piece, shade: f32, cell: u16) {
    for (x, y) in piece.cells() {
        if (0..COLS as i32).contains(&x) && (0..ROWS as i32).contains(&y) {
            let px = inner.x + u16::try_from(x).unwrap_or(0) * cell;
            let py = inner.y + u16::try_from(y).unwrap_or(0);
            draw_block(buffer, px, py, piece.kind, shade, cell);
        }
    }
}

fn draw_hold(buffer: &mut Buffer, area: Rect, game: &Cascade, cell: u16) {
    let inner = draw_panel(buffer, area, "HOLD", PURPLE);
    if inner.is_empty() {
        return;
    }
    match game.hold {
        Some(kind) => {
            let shade = if game.can_hold { 1.0 } else { 0.35 };
            draw_preview(buffer, inner, kind, shade, cell);
        }
        None => center_text(
            buffer,
            inner,
            inner.y + inner.height / 2,
            "·",
            Style::new().fg(BORDER),
        ),
    }
}

fn draw_keys(buffer: &mut Buffer, area: Rect) {
    const ROWS: [(&str, &str); 13] = [
        ("←→", "MOVE"),
        ("↑ X", "ROTATE"),
        ("Z", "ROTATE CCW"),
        ("↓", "SOFT DROP"),
        ("SPC", "HARD DROP"),
        ("C", "HOLD"),
        ("+ -", "ZOOM"),
        ("F11", "FULLSCREEN"),
        ("V", "GPU / CPU"),
        ("O", "OPTIONS"),
        ("P", "PAUSE"),
        ("R", "RESTART"),
        ("Q", "MENU"),
    ];
    let inner = draw_panel(buffer, area, "KEYS", CYAN);
    for (index, (key, action)) in ROWS.iter().enumerate() {
        let y = inner.y + u16::try_from(index).unwrap_or(0);
        if y >= inner.bottom() {
            break;
        }
        buffer.set_string(inner.x, y, key, Style::new().fg(ACCENT).bold());
        let x = inner
            .right()
            .saturating_sub(u16::try_from(action.len()).unwrap_or(0));
        buffer.set_string(x, y, action, Style::new().fg(MUTED));
    }
}

fn draw_next(buffer: &mut Buffer, area: Rect, next: &VecDeque<Kind>, cell: u16) {
    let inner = draw_panel(buffer, area, "NEXT", GREEN);
    if inner.is_empty() {
        return;
    }
    let slots = inner.height / 4;
    for (index, kind) in next.iter().take(slots as usize).enumerate() {
        let top = inner.y + u16::try_from(index).unwrap_or(0) * 4;
        let slot = Rect::new(inner.x, top, inner.width, 4);
        // Separator between the previews.
        if index > 0 {
            let line = "· ".repeat(usize::from(inner.width / 2));
            buffer.set_string(inner.x, top.saturating_sub(1), &line, Style::new().fg(GRID));
        }
        draw_preview(
            buffer,
            slot,
            *kind,
            if index == 0 { 1.0 } else { 0.62 },
            cell,
        );
    }
}

fn draw_stats(buffer: &mut Buffer, area: Rect, game: &Cascade) {
    let inner = draw_panel(buffer, area, "STATS", ACCENT);
    if inner.is_empty() {
        return;
    }
    let rows = [
        ("SCORE", number(game.score), ACCENT),
        ("BEST", number(game.best), PURPLE),
        ("LEVEL", game.level.to_string(), CYAN),
        ("LINES", game.lines.to_string(), GREEN),
    ];
    for (index, (label, value, color)) in rows.iter().enumerate() {
        let y = inner.y + u16::try_from(index).unwrap_or(0);
        if y >= inner.bottom() {
            return;
        }
        buffer.set_string(inner.x, y, label, Style::new().fg(MUTED));
        let value_width = u16::try_from(value.len()).unwrap_or(0);
        let x = inner.right().saturating_sub(value_width);
        buffer.set_string(x, y, value, Style::new().fg(*color).bold());
    }

    let extra = inner.y + 5;
    if extra + 1 < inner.bottom() {
        buffer.set_string(inner.x, extra, "· · · · · ·", Style::new().fg(GRID));
        center_text(
            buffer,
            Rect::new(inner.x, extra + 1, inner.width, 1),
            extra + 1,
            "VNCE",
            Style::new().fg(Color::rgb(84, 76, 54)).bold(),
        );
    }
}

/// Draws a bordered panel and returns the area inside it.
fn draw_panel(buffer: &mut Buffer, area: Rect, title: &str, color: Color) -> Rect {
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(BORDER).bg(PANEL_BG))
        .style(Style::new().bg(PANEL_BG))
        .title(Line::styled(
            format!(" {title} "),
            Style::new().fg(color).bold(),
        ));
    block.render(area, buffer);
    block.inner(area)
}

/// Draws a piece centered in `area`, each board cell being `cell` characters wide.
fn draw_preview(buffer: &mut Buffer, area: Rect, kind: Kind, shade: f32, cell: u16) {
    if area.is_empty() {
        return;
    }
    let cell = preview_cell(area.width, cell);
    let cells = kind.cells(0);
    let min_x = cells.iter().map(|cell| cell.0).min().unwrap_or(0);
    let max_x = cells.iter().map(|cell| cell.0).max().unwrap_or(0);
    let min_y = cells.iter().map(|cell| cell.1).min().unwrap_or(0);
    let max_y = cells.iter().map(|cell| cell.1).max().unwrap_or(0);
    let width = u16::try_from(max_x - min_x + 1).unwrap_or(0) * cell;
    let height = u16::try_from(max_y - min_y + 1).unwrap_or(0);
    let left = area.x + area.width.saturating_sub(width) / 2;
    let top = area.y + area.height.saturating_sub(height) / 2;
    for (x, y) in cells {
        let px = left + u16::try_from(x - min_x).unwrap_or(0) * cell;
        let py = top + u16::try_from(y - min_y).unwrap_or(0);
        draw_block(buffer, px, py, kind, shade, cell);
    }
}

/// How wide a preview cell can be inside `width` characters (the widest piece is five cells).
fn preview_cell(width: u16, wanted: u16) -> u16 {
    let mut cell = wanted.clamp(1, 3);
    while cell > 1 && 5 * cell > width {
        cell -= 1;
    }
    cell
}

const SPACES: &str = "    ";

/// A blank playfield cell of `cell` characters.
fn blank(cell: u16) -> &'static str {
    &SPACES[..usize::from(cell.clamp(1, 4))]
}

fn grid_cell(cell: u16) -> &'static str {
    match cell {
        1 => "·",
        2 => "· ",
        3 => "·  ",
        _ => "·   ",
    }
}

/// Draws one gem, `cell` characters wide: a colored face with a glint in its corner.
fn draw_block(buffer: &mut Buffer, x: u16, y: u16, kind: Kind, shade: f32, cell: u16) {
    let (r, g, b) = kind.rgb();
    let base = shade_of(Color::rgb(r, g, b), shade);
    let light = shade_of(Color::rgb(lighten(r), lighten(g), lighten(b)), shade);
    if cell <= 1 {
        buffer.set_string(x, y, "◆", Style::new().fg(base));
        return;
    }
    let glyph = match cell {
        2 => "▘▗",
        3 => "▘ ▗",
        _ => "▘  ▗",
    };
    buffer.set_string(x, y, glyph, Style::new().fg(light).bg(base));
}

// ---------------------------------------------------------------------------------------
// Pause and game-over overlays
// ---------------------------------------------------------------------------------------

fn draw_pause(buffer: &mut Buffer, area: Rect) {
    let big = big_width("PAUSED");
    let wide = area.width >= big + 6;
    let width = if wide { 46 } else { 32 }
        .min(area.width.saturating_sub(2))
        .max(20);
    let height = if wide { 11 } else { 10 };
    let rect = area.centered(width, height);
    Clear.render(rect, buffer);
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(BORDER_HI).bg(PANEL_BG))
        .style(Style::new().bg(PANEL_BG));
    block.render(rect, buffer);

    if wide {
        let x = rect.x + rect.width.saturating_sub(big) / 2;
        draw_big_text(buffer, x, rect.y + 2, "PAUSED", ACCENT);
        center_text(
            buffer,
            rect,
            rect.y + 8,
            "P / ESC   RESUME",
            Style::new().fg(TEXT).bold(),
        );
        center_text(
            buffer,
            rect,
            rect.y + 9,
            "R   RESTART      O   OPTIONS      Q   MENU",
            Style::new().fg(MUTED),
        );
    } else {
        center_text(
            buffer,
            rect,
            rect.y + 2,
            "P A U S E D",
            Style::new().fg(ACCENT).bold(),
        );
        center_text(
            buffer,
            rect,
            rect.y + 4,
            "P / ESC  RESUME",
            Style::new().fg(TEXT).bold(),
        );
        center_text(
            buffer,
            rect,
            rect.y + 6,
            "R  RESTART",
            Style::new().fg(MUTED),
        );
        center_text(
            buffer,
            rect,
            rect.y + 7,
            "O OPTIONS   Q MENU",
            Style::new().fg(MUTED),
        );
    }
}

fn draw_game_over(buffer: &mut Buffer, area: Rect, game: &Cascade) {
    let big = big_width("GAME OVER");
    let wide = area.width >= big + 6;
    let width = if wide { 66 } else { 40 }
        .min(area.width.saturating_sub(2))
        .max(20);
    let height = if wide { 14 } else { 12 };
    let rect = area.centered(width, height);
    Clear.render(rect, buffer);
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(Color::rgb(235, 96, 112)).bg(PANEL_BG))
        .style(Style::new().bg(PANEL_BG));
    block.render(rect, buffer);

    if wide {
        let x = rect.x + rect.width.saturating_sub(big) / 2;
        draw_big_text(buffer, x, rect.y + 2, "GAME OVER", Color::rgb(255, 96, 112));
    } else {
        center_text(
            buffer,
            rect,
            rect.y + 2,
            "G A M E   O V E R",
            Style::new().fg(Color::rgb(255, 96, 112)).bold(),
        );
    }

    let score = format!("SCORE   {}", number(game.score));
    let stats = format!(
        "LINES {}   ·   LEVEL {}   ·   BEST {}",
        game.lines,
        game.level,
        number(game.best)
    );
    if wide {
        center_text(
            buffer,
            rect,
            rect.y + 8,
            &score,
            Style::new().fg(ACCENT).bold(),
        );
        center_text(buffer, rect, rect.y + 9, &stats, Style::new().fg(MUTED));
        if (game.time * 2.0).sin() > -0.2 {
            center_text(
                buffer,
                rect,
                rect.y + 11,
                "ENTER   RETRY        ESC   MENU",
                Style::new().fg(TEXT).bold(),
            );
        }
    } else {
        center_text(
            buffer,
            rect,
            rect.y + 4,
            &score,
            Style::new().fg(ACCENT).bold(),
        );
        let lines = format!("LINES {}   LEVEL {}", game.lines, game.level);
        center_text(buffer, rect, rect.y + 5, &lines, Style::new().fg(MUTED));
        let best = format!("BEST {}", number(game.best));
        center_text(buffer, rect, rect.y + 6, &best, Style::new().fg(MUTED));
        if (game.time * 2.0).sin() > -0.2 {
            center_text(
                buffer,
                rect,
                rect.y + 8,
                "ENTER  RETRY",
                Style::new().fg(TEXT).bold(),
            );
            center_text(
                buffer,
                rect,
                rect.y + 9,
                "ESC  MENU",
                Style::new().fg(MUTED),
            );
        }
    }
}

// ---------------------------------------------------------------------------------------
// Settings screen
// ---------------------------------------------------------------------------------------

fn draw_settings(buffer: &mut Buffer, area: Rect, game: &Cascade) {
    draw_stars(buffer, area, game.time);

    let width = area.width.saturating_sub(2).clamp(20, 52);
    let height = area.height.saturating_sub(2).clamp(10, 13);
    let rect = area.centered(width, height);
    Clear.render(rect, buffer);
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(BORDER_HI).bg(PANEL_BG))
        .style(Style::new().bg(PANEL_BG));
    block.render(rect, buffer);
    let inner = block.inner(rect);
    if inner.is_empty() {
        return;
    }

    // Heading and a thin divider.
    let heading = "S E T T I N G S";
    if heading.chars().count() <= usize::from(inner.width) {
        center_text(
            buffer,
            inner,
            inner.y,
            heading,
            Style::new().fg(ACCENT).bold(),
        );
    } else {
        center_text(
            buffer,
            inner,
            inner.y,
            "SETTINGS",
            Style::new().fg(ACCENT).bold(),
        );
    }
    if inner.height >= 3 {
        let divider = "· ".repeat(usize::from(inner.width / 2));
        buffer.set_string(inner.x, inner.y + 1, &divider, Style::new().fg(GRID));
    }

    let compact = inner.width < 24;
    for row in 0..Settings::ROWS {
        let y = inner.y + 2 + u16::try_from(row).unwrap_or(0);
        if y >= inner.bottom() {
            break;
        }
        let selected = row == game.settings_row;
        let bg = if selected { SELECT_BG } else { PANEL_BG };
        buffer.set_style(Rect::new(inner.x, y, inner.width, 1), Style::new().bg(bg));

        let marker = if selected { "▸" } else { " " };
        buffer.set_string(inner.x, y, marker, Style::new().fg(ACCENT).bg(bg).bold());
        buffer.set_string(
            inner.x + 2,
            y,
            Settings::label(row),
            Style::new().fg(TEXT).bg(bg).bold(),
        );

        let value = game.settings.value(row);
        let text = if selected && !compact {
            format!("‹ {value} ›")
        } else {
            value.to_owned()
        };
        let text_width = u16::try_from(text.chars().count()).unwrap_or(0);
        let x = inner.right().saturating_sub(text_width + 1);
        let color = if selected { ACCENT } else { CYAN };
        buffer.set_string(x, y, &text, Style::new().fg(color).bg(bg).bold());
    }

    if inner.height >= 9 && inner.width >= 30 {
        center_text(
            buffer,
            inner,
            inner.bottom().saturating_sub(3),
            "SETTINGS ARE SAVED AUTOMATICALLY",
            Style::new().fg(MUTED),
        );
    }
    let hint = if inner.width >= 49 {
        "↑↓ CHOOSE   ←→ CHANGE   ESC BACK   F11 FULLSCREEN"
    } else if inner.width >= 38 {
        "↑↓ CHOOSE   ←→ CHANGE   ESC BACK"
    } else if inner.width >= 30 {
        "↑↓  ←→ CHANGE   ESC BACK"
    } else {
        "↑↓ ←→  ESC BACK"
    };
    center_text(
        buffer,
        inner,
        inner.bottom().saturating_sub(1),
        hint,
        Style::new().fg(TEXT),
    );
}

// ---------------------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------------------

fn center_text(buffer: &mut Buffer, area: Rect, y: u16, text: &str, style: Style) {
    if y < area.y && area.height > 0 {
        return;
    }
    let width = u16::try_from(text.chars().count()).unwrap_or(0);
    let x = area.x + area.width.saturating_sub(width) / 2;
    buffer.set_string(x, y, text, style);
}

fn number(value: u32) -> String {
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

fn lighten(channel: u8) -> u8 {
    let value = u16::from(channel);
    let mixed = value + (255 - value) * 55 / 100;
    u8::try_from(mixed.min(255)).unwrap_or(255)
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    match (a.to_rgb(), b.to_rgb()) {
        (Some((ar, ag, ab)), Some((br, bg, bb))) => {
            let t = t.clamp(0.0, 1.0);
            Color::rgb(
                channel(f32::from(ar) + (f32::from(br) - f32::from(ar)) * t),
                channel(f32::from(ag) + (f32::from(bg) - f32::from(ag)) * t),
                channel(f32::from(ab) + (f32::from(bb) - f32::from(ab)) * t),
            )
        }
        _ => a,
    }
}

fn shade_of(color: Color, factor: f32) -> Color {
    match color.to_rgb() {
        Some((r, g, b)) => Color::rgb(
            channel(f32::from(r) * factor),
            channel(f32::from(g) * factor),
            channel(f32::from(b) * factor),
        ),
        None => color,
    }
}

fn channel(value: f32) -> u8 {
    u8::try_from(value.round().clamp(0.0, 255.0) as i32).unwrap_or(0)
}

/// Darkens every cell of the screen, for overlays.
fn dim(buffer: &mut Buffer, area: Rect, factor: f32) {
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            if let Some(cell) = buffer.cell_mut(x, y) {
                cell.fg = shade_of(cell.fg, factor);
                cell.bg = shade_of(cell.bg, factor);
            }
        }
    }
}
