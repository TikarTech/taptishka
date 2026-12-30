//! Fade-in for characters the user has just typed.
//!
//! A terminal never draws a key press itself: the character shows up
//! when the program echoes it through the PTY. So nothing here delays or
//! predicts input. A typed character is remembered together with the
//! cell it should land in, and only if exactly that character then
//! appears exactly there, with the cursor right behind it, is its glyph
//! faded in. Program output, scrollback, pasted text and anything that
//! is not echoed (passwords) never matches.
//!
//! The effect is the glyph's alpha only. Cell backgrounds, the cursor,
//! layout and the terminal state are not touched, and nothing runs once
//! the last fade has finished.

use rio_backend::crosswords::grid::row::Row;
use rio_backend::crosswords::pos::{Column, Pos};
use rio_backend::crosswords::square::{Square, Wide};
use rio_backend::crosswords::style::Style;
use rio_backend::sugarloaf::grid::CellText;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

const DURATION: Duration = Duration::from_millis(90);
/// Alpha of the first frame. Above zero, so a key press is visible in
/// the very first frame that has its echo.
const START_ALPHA: f32 = 0.3;
/// An echo later than this is not waited for.
const ECHO_TIMEOUT: Duration = Duration::from_millis(1000);
/// Keys waiting for their echo. Far above what a person can get ahead.
const MAX_PENDING: usize = 64;

/// Where the next key will be echoed, read from the live terminal
/// before the key is sent to it.
pub struct EchoPoint<'a> {
    pub route_id: usize,
    pub cursor: Pos,
    /// Changes whenever lines move into the scrollback, which would
    /// move the row the keys were typed on.
    pub history: (usize, u64),
    /// The cursor row and its styles, as they are before the echo.
    pub row: &'a [(char, Style)],
}

/// Keys sent and not yet seen on screen, all on one row.
struct Burst {
    route_id: usize,
    row: usize,
    /// Column the front of `keys` should appear in.
    col: usize,
    history: (usize, u64),
    before: Vec<(char, Style)>,
    keys: VecDeque<(char, Instant)>,
}

struct Fade {
    route_id: usize,
    row: usize,
    col: usize,
    ch: char,
    start: Instant,
}

/// One panel's snapshot, as the frame is about to draw it.
pub struct PanelView<'a> {
    pub route_id: usize,
    pub rows: &'a [Row<Square>],
    pub row_styles: &'a [Vec<Style>],
    pub cursor: Pos,
    pub history: (usize, u64),
    /// `false` while scrolled back, on the alternate screen or in vi mode.
    pub live: bool,
}

#[derive(Default)]
pub struct InputFade {
    pub enabled: bool,
    burst: Option<Burst>,
    fades: Vec<Fade>,
}

impl InputFade {
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled,
            ..Self::default()
        }
    }

    /// The user sent something that is not plain typing (Backspace,
    /// Enter, arrows, a shortcut, a paste): cells may move, so keys
    /// still waiting for an echo are forgotten.
    pub fn interrupt(&mut self) {
        self.burst = None;
    }

    /// The user typed `text`, which is about to be sent to the PTY.
    pub fn typed(&mut self, at: EchoPoint<'_>, text: &str, now: Instant) {
        if !self.enabled || at.cursor.row.0 < 0 {
            self.burst = None;
            return;
        }
        let row = at.cursor.row.0 as usize;
        let col = at.cursor.col.0;

        // Keep waiting on the earlier keys only if the cursor is still
        // somewhere their echo could have left it.
        let continues = self.burst.as_ref().is_some_and(|b| {
            b.route_id == at.route_id
                && b.row == row
                && b.history == at.history
                && b.before.len() == at.row.len()
                && (b.col..=b.col + 2 * b.keys.len()).contains(&col)
                && b.keys.len() < MAX_PENDING
                && b.keys
                    .front()
                    .is_some_and(|(_, sent)| now - *sent < ECHO_TIMEOUT)
        });
        if !continues {
            self.burst = Some(Burst {
                route_id: at.route_id,
                row,
                col,
                history: at.history,
                before: at.row.to_vec(),
                keys: VecDeque::new(),
            });
        }

        if let Some(burst) = self.burst.as_mut() {
            burst
                .keys
                .extend(cell_starts(text).map(|c| (c, now)).take(MAX_PENDING));
        }
    }

    /// Match echoed keys against `panel` and drop finished fades.
    /// Returns the rows whose glyphs must be rebuilt this frame: every
    /// row that is fading, and every row that just stopped.
    pub fn update(&mut self, panel: &PanelView<'_>, now: Instant) -> Vec<usize> {
        self.match_echo(panel, now);

        let mut dirty = Vec::new();
        self.fades.retain(|fade| {
            if fade.route_id != panel.route_id {
                return true;
            }
            dirty.push(fade.row);
            panel.live
                && now.saturating_duration_since(fade.start) < DURATION
                && panel.rows.get(fade.row).is_some_and(|r| {
                    fade.col < r.len() && r[Column(fade.col)].c() == fade.ch
                })
        });
        dirty.sort_unstable();
        dirty.dedup();
        dirty
    }

    fn match_echo(&mut self, panel: &PanelView<'_>, now: Instant) {
        let Some(burst) = self.burst.as_mut() else {
            return;
        };
        if burst.route_id != panel.route_id {
            return;
        }
        let row = panel.rows.get(burst.row);
        let styles = panel.row_styles.get(burst.row);
        let (Some(row), Some(styles)) = (row, styles) else {
            self.burst = None;
            return;
        };
        if !panel.live
            || panel.history != burst.history
            || row.len() != burst.before.len()
            || panel.cursor.row.0 != burst.row as i32
        {
            // Not necessarily over: a program may park the cursor
            // elsewhere while it repaints. The timeout ends it.
            if burst
                .keys
                .front()
                .is_none_or(|(_, sent)| now - *sent >= ECHO_TIMEOUT)
                || !panel.live
                || panel.history != burst.history
            {
                self.burst = None;
            }
            return;
        }

        let cursor = panel.cursor.col.0;
        while let Some(&(ch, sent)) = burst.keys.front() {
            let col = burst.col;
            if col >= row.len() || now - sent >= ECHO_TIMEOUT {
                self.burst = None;
                return;
            }
            let square = row[Column(col)];
            let width = if square.wide() == Wide::Wide { 2 } else { 1 };
            let shown = square.c();
            let is_blank = ch == ' ' && matches!(shown, ' ' | '\0');
            // Behind the cell, but not further than the keys still
            // waiting could have taken it. In the last column the
            // cursor stays on the cell it has just written.
            let behind = (col + width..=col + 2 * burst.keys.len()).contains(&cursor)
                || (col + width == row.len() && cursor == col);
            if !behind || !(is_blank || shown == ch) {
                break;
            }
            let style = styles.get(col).copied().unwrap_or_default();
            // An unchanged cell was only walked over by the cursor.
            if !is_blank && burst.before[col] != (shown, style) {
                self.fades.retain(|f| {
                    (f.route_id, f.row, f.col) != (panel.route_id, burst.row, col)
                });
                self.fades.push(Fade {
                    route_id: panel.route_id,
                    row: burst.row,
                    col,
                    ch,
                    start: now,
                });
            }
            burst.col += width;
            burst.keys.pop_front();
        }
        if burst.keys.is_empty() {
            self.burst = None;
        }
    }

    /// Whether `route_id` needs another frame.
    pub fn is_fading(&self, route_id: usize) -> bool {
        self.fades.iter().any(|f| f.route_id == route_id)
    }

    /// Lower the alpha of the fading glyphs among a rebuilt row's cells.
    pub fn apply(
        &self,
        route_id: usize,
        row: usize,
        cells: &mut [CellText],
        now: Instant,
    ) {
        for fade in &self.fades {
            if fade.route_id != route_id || fade.row != row {
                continue;
            }
            let t = now.saturating_duration_since(fade.start).as_secs_f32()
                / DURATION.as_secs_f32();
            let left = 1.0 - t.min(1.0);
            let alpha = START_ALPHA + (1.0 - START_ALPHA) * (1.0 - left * left);
            for cell in cells.iter_mut() {
                if cell.grid_pos[0] as usize == fade.col {
                    cell.color[3] = (cell.color[3] as f32 * alpha).round() as u8;
                    cell.bools |= CellText::BOOL_FADE_COLOR;
                }
            }
        }
    }
}

/// The characters of `text` that start a cell of their own: joiners,
/// selectors, combining marks and whatever a joiner attaches do not.
fn cell_starts(text: &str) -> impl Iterator<Item = char> + '_ {
    let mut joined = false;
    text.chars().filter(move |&c| {
        let attaches = std::mem::replace(&mut joined, c == '\u{200D}');
        !attaches
            && !c.is_control()
            && !matches!(
                c,
                '\u{200D}'
                    | '\u{0300}'..='\u{036F}'
                    | '\u{20D0}'..='\u{20FF}'
                    | '\u{FE00}'..='\u{FE0F}'
                    | '\u{1F3FB}'..='\u{1F3FF}'
            )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rio_backend::crosswords::pos::Line;

    const COLS: usize = 10;

    /// A one-row screen showing `text`, wide characters marked as such.
    fn screen(text: &str) -> (Vec<Row<Square>>, Vec<Vec<Style>>) {
        let mut row = Row::<Square>::new(COLS);
        let mut col = 0;
        for c in text.chars() {
            let mut square = Square::from_char(c);
            if c as u32 >= 0x3000 {
                square.set_wide(Wide::Wide);
                row[Column(col)] = square;
                let mut spacer = Square::from_char(' ');
                spacer.set_wide(Wide::Spacer);
                row[Column(col + 1)] = spacer;
                col += 2;
            } else {
                row[Column(col)] = square;
                col += 1;
            }
        }
        (vec![row], vec![vec![Style::default(); COLS]])
    }

    fn cells(rows: &[Row<Square>]) -> Vec<(char, Style)> {
        (0..COLS)
            .map(|i| (rows[0][Column(i)].c(), Style::default()))
            .collect()
    }

    fn pos(col: usize) -> Pos {
        Pos::new(Line(0), Column(col))
    }

    fn type_at(fade: &mut InputFade, before: &str, col: usize, text: &str, now: Instant) {
        let (rows, _) = screen(before);
        let row = cells(&rows);
        let at = EchoPoint {
            route_id: 1,
            cursor: pos(col),
            history: (0, 0),
            row: &row,
        };
        fade.typed(at, text, now);
    }

    fn frame(fade: &mut InputFade, shown: &str, col: usize, now: Instant) -> Vec<usize> {
        let (rows, styles) = screen(shown);
        let panel = PanelView {
            route_id: 1,
            rows: &rows,
            row_styles: &styles,
            cursor: pos(col),
            history: (0, 0),
            live: true,
        };
        fade.update(&panel, now)
    }

    fn faded(fade: &InputFade) -> Vec<usize> {
        let mut cols: Vec<_> = fade.fades.iter().map(|f| f.col).collect();
        cols.sort_unstable();
        cols
    }

    fn glyph(col: u16) -> CellText {
        CellText {
            grid_pos: [col, 0],
            color: [255; 4],
            ..CellText::default()
        }
    }

    #[test]
    fn echo_fades_in_then_finishes() {
        let (mut fade, t) = (InputFade::new(true), Instant::now());
        type_at(&mut fade, "$ ", 2, "a", t);
        assert!(frame(&mut fade, "$ ", 2, t).is_empty());
        assert_eq!(frame(&mut fade, "$ a", 3, t), [0]);

        let mut row = [glyph(0), glyph(2)];
        fade.apply(1, 0, &mut row, t);
        assert_eq!(row[0].color[3], 255);
        assert_eq!(row[1].color[3], 77);

        // The finishing frame still rebuilds the row, at full alpha.
        assert_eq!(frame(&mut fade, "$ a", 3, t + DURATION), [0]);
        assert!(!fade.is_fading(1));
        let mut row = [glyph(2)];
        fade.apply(1, 0, &mut row, t + DURATION);
        assert_eq!(row[0], glyph(2));
    }

    #[test]
    fn fast_keys_echoed_in_pieces_all_fade() {
        let (mut fade, t) = (InputFade::new(true), Instant::now());
        for c in ["a", "b", "c"] {
            type_at(&mut fade, "", 0, c, t);
        }
        frame(&mut fade, "a", 1, t);
        assert_eq!(faded(&fade), [0]);
        frame(&mut fade, "abc", 3, t);
        assert_eq!(faded(&fade), [0, 1, 2]);
    }

    #[test]
    fn spaces_wide_characters_and_combining_marks() {
        let (mut fade, t) = (InputFade::new(true), Instant::now());
        type_at(&mut fade, "", 0, "я 中e\u{301}", t);
        frame(&mut fade, "я 中e", 5, t);
        assert_eq!(faded(&fade), [0, 2, 4]);
        assert_eq!(
            cell_starts("👨\u{200D}👩👍\u{1F3FD}").collect::<String>(),
            "👨👍"
        );
    }

    #[test]
    fn last_column() {
        let (mut fade, t) = (InputFade::new(true), Instant::now());
        type_at(&mut fade, "123456789", 9, "x", t);
        frame(&mut fade, "123456789x", 9, t);
        assert_eq!(faded(&fade), [9]);
    }

    #[test]
    fn output_is_not_input() {
        let t = Instant::now();

        // A line that starts like the typed key but runs on.
        let mut fade = InputFade::new(true);
        type_at(&mut fade, "", 0, "a", t);
        frame(&mut fade, "a lot", 5, t);
        assert!(faded(&fade).is_empty());

        // A password prompt, then late text in the same place.
        let mut fade = InputFade::new(true);
        type_at(&mut fade, "pw: ", 4, "s", t);
        frame(&mut fade, "pw: s", 5, t + ECHO_TIMEOUT);
        assert!(faded(&fade).is_empty());

        // The cursor walking over a character that was already there.
        let mut fade = InputFade::new(true);
        type_at(&mut fade, "hello", 2, "l", t);
        frame(&mut fade, "hello", 3, t);
        assert!(faded(&fade).is_empty());
    }

    #[test]
    fn backspace_and_interrupt() {
        let (mut fade, t) = (InputFade::new(true), Instant::now());
        type_at(&mut fade, "", 0, "a", t);
        frame(&mut fade, "a", 1, t);
        fade.interrupt();
        // Erased mid-fade: dropped, and its row rebuilt once more.
        assert_eq!(frame(&mut fade, "", 0, t), [0]);
        assert!(!fade.is_fading(1));

        type_at(&mut fade, "", 0, "b", t);
        fade.interrupt();
        frame(&mut fade, "b", 1, t);
        assert!(faded(&fade).is_empty());
    }

    #[test]
    fn disabled_does_nothing() {
        let (mut fade, t) = (InputFade::new(false), Instant::now());
        type_at(&mut fade, "", 0, "a", t);
        assert!(frame(&mut fade, "a", 1, t).is_empty());
    }

    /// The whole path on a real terminal: bytes parsed, snapshot taken
    /// the way a frame takes it, keys matched against it.
    mod on_a_terminal {
        use super::*;
        use crate::context::renderable::RenderableContent;
        use rio_backend::ansi::CursorShape;
        use rio_backend::crosswords::{Crosswords, CrosswordsSize, Mode};
        use rio_backend::event::{VoidListener, WindowId};
        use rio_backend::performer::handler::Processor;

        struct Session {
            term: Crosswords<VoidListener>,
            parser: Processor,
            content: RenderableContent,
            fade: InputFade,
            now: Instant,
        }

        impl Session {
            fn new(output: &str) -> Self {
                let term = Crosswords::new(
                    CrosswordsSize::new(40, 4),
                    CursorShape::Block,
                    VoidListener,
                    WindowId::from(0),
                    0,
                    100,
                );
                let content = RenderableContent::new(term.cursor());
                let mut session = Self {
                    term,
                    parser: Processor::default(),
                    content,
                    fade: InputFade::new(true),
                    now: Instant::now(),
                };
                session.output(output);
                session
            }

            fn key(&mut self, text: &str) {
                let cursor = self.term.grid.cursor.pos;
                let row = self.term.grid.row(cursor.row);
                let mut styles = Vec::new();
                self.term.grid.resolve_row_styles(row, &mut styles);
                let cells: Vec<_> = row
                    .into_iter()
                    .zip(styles)
                    .map(|(sq, style)| (sq.c(), style))
                    .collect();
                let at = EchoPoint {
                    route_id: 1,
                    cursor,
                    history: (self.term.history_size(), self.term.lines_evicted()),
                    row: &cells,
                };
                self.fade.typed(at, text, self.now);
            }

            /// PTY output, then the frame that draws it.
            fn output(&mut self, bytes: &str) -> Vec<usize> {
                self.parser.advance(&mut self.term, bytes.as_bytes());
                self.content.update_from_terminal(&mut self.term, true);
                let c = &self.content;
                self.fade.update(
                    &PanelView {
                        route_id: 1,
                        rows: &c.visible_rows,
                        row_styles: &c.row_styles,
                        cursor: c.cursor.pos,
                        history: (c.history_size, c.lines_evicted),
                        live: c.display_offset == 0
                            && !c.is_alt_screen
                            && !self.term.mode().contains(Mode::VI),
                    },
                    self.now,
                )
            }
        }

        #[test]
        fn plain_echo_and_a_repaint_that_recolors_the_line() {
            let mut s = Session::new("PS> ");
            s.key("l");
            s.output("\x1b[?25l\x1b[93ml\x1b[0m\x1b[?25h");
            assert_eq!(faded(&s.fade), [4]);
            let started = s.fade.fades[0].start;
            s.now += Duration::from_millis(30);
            s.key("s");
            // ConPTY rewrites the command from its start.
            s.output("\x1b[1;5H\x1b[93mls\x1b[0m");
            assert_eq!(faded(&s.fade), [4, 5]);
            // The first character did not start over.
            assert_eq!(s.fade.fades[0].start, started);
        }

        #[test]
        fn typing_over_a_dim_prediction() {
            let mut s = Session::new("> g\x1b[2mit\x1b[0m\x1b[1;4H");
            s.key("i");
            s.output("i\x1b[2mt\x1b[0m\x1b[1;5H");
            assert_eq!(faded(&s.fade), [3]);
        }

        #[test]
        fn output_scrollback_and_full_screen_programs_do_not_fade() {
            let mut s = Session::new("");
            s.output("a build log line\r\n");
            assert!(faded(&s.fade).is_empty());

            s.key("j");
            s.output("\x1b[?1049hjjj\x1b[1;2H");
            assert!(faded(&s.fade).is_empty());

            let mut s = Session::new("1\r\n2\r\n3\r\n$ ");
            s.key("q");
            // Something scrolls the screen before the echo arrives.
            s.output("\r\n\r\n$ q");
            assert!(faded(&s.fade).is_empty());
        }
    }
}
