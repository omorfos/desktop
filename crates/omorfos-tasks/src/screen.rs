//! Lines written over a terminal, with the escape sequences every terminal
//! since the VT100 knows (ADR 137).
//!
//! Only the rows that changed since the screen before are written, each put
//! where it goes and erased before it is written, so that a screen reader
//! that says what is written says what changed and not, each second, all
//! that did not (ADR 137); the whole screen where what it showed is not
//! known, as at first, or the terminal's size has changed. Nothing
//! scrolls, and a row that ends in the terminal's last column leaves
//! nothing of it to be erased after.

use std::ops::Range;

use rustix::termios::Winsize;
use unicode_width::UnicodeWidthChar;

/// What has a terminal show a screen of its own, which the one it showed
/// comes back from, hide its cursor until it is put where it stands,
/// send what is pasted between
/// `ESC [ 200 ~` and `ESC [ 201 ~`, so that it is told from what is typed,
/// and wrap no line: a row it draws wider than its characters were
/// counted, as an emoji asked for by the character after it, is cut at the
/// edge rather than written over the start of the next.
pub(crate) const ENTER: &str = "\x1b[?1049h\x1b[?25l\x1b[?2004h\x1b[?7l";

/// What gives a terminal back as it was: its lines wrapped, what is pasted
/// sent as it is typed, its cursor shown, and its screen as before
/// [`ENTER`].
pub(crate) const LEAVE: &str = "\x1b[?7h\x1b[?2004l\x1b[?25h\x1b[?1049l";

/// What a terminal is written in: the characters it can be sent, and those
/// its font has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Glyphs {
    /// Any character, in UTF-8, the graphs in blocks.
    Unicode,
    /// Any character, in UTF-8, but with a font that has neither blocks
    /// nor arrows: the Linux console's. The graphs are drawn in ASCII.
    Console,
    /// ASCII alone, as where the locale's characters are not UTF-8: a
    /// character's bytes in UTF-8 would be other characters there, or the
    /// start of an instruction to the terminal. Every other character is
    /// written as a `?` for each column it takes, but those with a stand-in
    /// nearer to them, as the degree, and the graphs in ASCII.
    Ascii,
}

impl Glyphs {
    /// Whether the graphs, the arrows and the sign of the order are drawn
    /// in ASCII.
    pub(crate) fn plain(self) -> bool {
        self != Self::Unicode
    }
}

/// What a terminal is written with: its characters, and whether in colour,
/// which is left out where the user asked for none (`NO_COLOR`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Writing {
    /// The characters it can be sent, and those its font has.
    pub(crate) glyphs: Glyphs,
    /// Whether colours are written.
    pub(crate) colour: bool,
    /// Whether faint text is written faint: not on the Linux console,
    /// which draws it too faint to read.
    pub(crate) faint: bool,
}

/// One of the terminal's own colours, of the eight every terminal has,
/// so that its theme, and the contrast the user chose, hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Colour {
    /// As what is well.
    Green,
    /// As what is getting full.
    Yellow,
    /// As what is full.
    Red,
    /// As a key, which the foot names before what it does.
    Cyan,
}

impl Colour {
    /// The number that sets it as the colour of the text.
    fn code(self) -> &'static str {
        match self {
            Self::Red => "31",
            Self::Green => "32",
            Self::Yellow => "33",
            Self::Cyan => "36",
        }
    }
}

/// How text stands out, by the terminal's own means: never by colour
/// alone, as what is coloured says in words what its colour does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Style {
    /// In bold, as the heads of the columns are.
    pub(crate) bold: bool,
    /// Faint, as a figure that is nothing is.
    pub(crate) dim: bool,
    /// In reverse, as the chosen row is.
    pub(crate) reverse: bool,
    /// In a colour, as a bar is by how full it is.
    pub(crate) colour: Option<Colour>,
}

impl Style {
    /// As the terminal writes.
    pub(crate) const PLAIN: Self = Self {
        bold: false,
        dim: false,
        reverse: false,
        colour: None,
    };
    /// In bold.
    pub(crate) const BOLD: Self = Self {
        bold: true,
        ..Self::PLAIN
    };
    /// Faint.
    pub(crate) const DIM: Self = Self {
        dim: true,
        ..Self::PLAIN
    };
    /// In reverse.
    pub(crate) const REVERSE: Self = Self {
        reverse: true,
        ..Self::PLAIN
    };
    /// As a key that is named, before what it does: in bold, which says
    /// it where there is no colour, and in cyan.
    pub(crate) const KEY: Self = Self {
        bold: true,
        colour: Some(Colour::Cyan),
        ..Self::PLAIN
    };

    /// In `colour`, and otherwise as the terminal writes.
    pub(crate) const fn coloured(colour: Colour) -> Self {
        Self {
            colour: Some(colour),
            ..Self::PLAIN
        }
    }

    /// This, and `over` as well: its colour where it has one.
    fn with(self, over: Self) -> Self {
        Self {
            bold: self.bold || over.bold,
            dim: self.dim || over.dim,
            reverse: self.reverse || over.reverse,
            colour: over.colour.or(self.colour),
        }
    }

    /// Into `frame`, what sets the terminal to write in this, as `writing`
    /// says: its colour left out where none is wanted, and faint where it
    /// is not; and whether anything was.
    fn set(self, writing: Writing, frame: &mut String) -> bool {
        let codes = [
            self.bold.then_some("1"),
            (self.dim && writing.faint).then_some("2"),
            self.reverse.then_some("7"),
            self.colour.filter(|_| writing.colour).map(Colour::code),
        ];
        let mut codes = codes.into_iter().flatten().peekable();
        let any = codes.peek().is_some();
        if any {
            frame.push_str("\x1b[");
            for (at, code) in codes.enumerate() {
                if at > 0 {
                    frame.push(';');
                }
                frame.push_str(code);
            }
            frame.push('m');
        }
        any
    }
}

/// A part of a line that stands out more than the rest of it: where it is
/// in its text, in bytes, and how.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Span {
    /// Where it is.
    pub(crate) at: Range<usize>,
    /// How it stands out, over the style of the whole line.
    pub(crate) style: Style,
}

/// A line of the screen, cut to its width already.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Line {
    /// What it says.
    pub(crate) text: String,
    /// How all of it stands out.
    pub(crate) style: Style,
    /// Its parts that stand out more, in order, none over another.
    pub(crate) spans: Vec<Span>,
    /// Where the terminal's cursor stands, in bytes of its text, where it
    /// stands on this line: what a screen reader follows.
    pub(crate) cursor: Option<usize>,
}

impl Line {
    /// `text`, as the terminal writes.
    pub(crate) fn plain(text: String) -> Self {
        Self::styled(text, Style::PLAIN)
    }

    /// `text`, all of it in `style`.
    pub(crate) fn styled(text: String, style: Style) -> Self {
        Self {
            text,
            style,
            spans: Vec::new(),
            cursor: None,
        }
    }

    /// `text` added at its end, in `style` over the style of the line.
    pub(crate) fn push(&mut self, text: &str, style: Style) {
        let start = self.text.len();
        self.text.push_str(text);
        if style != Style::PLAIN && !text.is_empty() {
            let at = start..self.text.len();
            self.spans.push(Span { at, style });
        }
    }

    /// `line` added at its end, each part of it as it stood out there, and
    /// its cursor, where this line has none.
    pub(crate) fn append(&mut self, line: &Line) {
        let start = self.text.len();
        for (text, style) in line.segments() {
            self.push(text, style);
        }
        self.cursor = self.cursor.or(line.cursor.map(|at| start + at));
    }

    /// The line cut to its first `length` bytes, which end a character.
    pub(crate) fn truncate(&mut self, length: usize) {
        self.text.truncate(length);
        self.spans.retain(|span| span.at.start < length);
        for span in &mut self.spans {
            span.at.end = span.at.end.min(length);
        }
        self.cursor = self.cursor.map(|at| at.min(length));
    }

    /// Its text in parts each of one style, in order: the style of the
    /// whole, and over it that of each part that stands out more.
    pub(crate) fn segments(&self) -> impl Iterator<Item = (&str, Style)> {
        let starts = std::iter::once(0).chain(self.spans.iter().map(|span| span.at.end));
        let spans = self.spans.iter().map(Some).chain([None]);
        starts
            .zip(spans)
            .flat_map(move |(from, span)| {
                let to = span.map_or(self.text.len(), |span| span.at.start);
                let between = (from..to, self.style);
                let span = span.map(|span| (span.at.clone(), self.style.with(span.style)));
                [Some(between), span].into_iter().flatten()
            })
            .filter(|(at, _)| !at.is_empty())
            .map(|(at, style)| (&self.text[at], style))
    }
}

/// How large a terminal is, in characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Size {
    /// How many columns it has.
    pub(crate) columns: u16,
    /// How many rows.
    pub(crate) rows: u16,
}

impl Size {
    /// The size `said`, as the terminal says it; each of its sides that it
    /// says nothing of, as a serial line says nothing, is taken to be what
    /// a VT100's was, 80 columns by 24 rows.
    pub(crate) fn of(said: Winsize) -> Self {
        let or = |said: u16, otherwise| match said {
            0 => otherwise,
            said => said,
        };
        Self {
            columns: or(said.ws_col, 80),
            rows: or(said.ws_row, 24),
        }
    }
}

/// What a terminal shows, as it was last written: what the next screen is
/// written over, so that only the rows that changed are written again, and
/// a screen reader that says what is written is not set talking each
/// second by what did not.
#[derive(Debug, Default)]
pub(crate) struct Screen {
    /// The lines last written, and the size of the terminal they were
    /// written to; nothing where what it shows is not known, as at first.
    shown: Option<(Size, Vec<Line>)>,
}

impl Screen {
    /// Has the next screen written whole, whatever it was before.
    pub(crate) fn forget(&mut self) {
        self.shown = None;
    }

    /// Into `frame`, what writes `lines` over a terminal of `size`, as
    /// `writing` says: each that differs from what its row shows, in what
    /// it says or how it stands out, on its row from the top, each part of
    /// it in its style, its row erased before, and a row no line is for
    /// erased; every row where the size is not that of the screen before,
    /// or what was shown is not known. The cursor is hidden while they are
    /// written, and put, and shown, where the first line that holds it
    /// says, as a screen reader follows it, even where no row was written;
    /// where none holds it, it is hidden.
    pub(crate) fn frame(
        &mut self,
        mut lines: Vec<Line>,
        size: Size,
        writing: Writing,
        frame: &mut String,
    ) {
        let rows = usize::from(size.rows);
        lines.truncate(rows);
        let before = match self.shown.take() {
            Some((was, before)) if was == size => Some(before),
            _ => None,
        };
        let mut hidden = false;
        for row in 0..rows {
            let line = lines.get(row);
            let same = before
                .as_ref()
                .is_some_and(|before| looks(before.get(row)) == looks(line));
            if same {
                continue;
            }
            if !hidden {
                frame.push_str("\x1b[?25l");
                hidden = true;
            }
            write(line, row, writing, frame);
        }
        let cursor = lines.iter().enumerate().find_map(|(row, line)| {
            let at = line.cursor?;
            let written = |character| written_columns(character, writing.glyphs);
            Some((row, line.text[..at].chars().map(written).sum()))
        });
        match cursor {
            Some((row, column)) => {
                place(frame, row, column);
                frame.push_str("\x1b[?25h");
            }
            None if !hidden => frame.push_str("\x1b[?25l"),
            None => {}
        }
        self.shown = Some((size, lines));
    }
}

/// How `line` looks, where there is one: what it says, and how it and each
/// of its parts stand out; but not where the cursor stands on it, which
/// moving writes nothing again. A row no line is for looks as an empty
/// line does.
fn looks(line: Option<&Line>) -> (&str, Style, &[Span]) {
    line.map_or(("", Style::PLAIN, &[]), |line| {
        (&line.text, line.style, &line.spans)
    })
}

/// Into `frame`, what writes `line`, or nothing, on `row`, as `writing`
/// says: the row erased, and each part of the line in its style.
fn write(line: Option<&Line>, row: usize, writing: Writing, frame: &mut String) {
    place(frame, row, 0);
    frame.push_str("\x1b[2K");
    for (text, style) in line.into_iter().flat_map(Line::segments) {
        let set = style.set(writing, frame);
        if writing.glyphs == Glyphs::Ascii {
            for character in text.chars() {
                match (character, stand_in(character)) {
                    (' '..='~', _) => frame.push(character),
                    (_, Some(stand_in)) => frame.push_str(stand_in),
                    (other, None) => (0..columns(other)).for_each(|_| frame.push('?')),
                }
            }
        } else {
            frame.push_str(text);
        }
        if set {
            frame.push_str("\x1b[m");
        }
    }
}

/// Into `frame`, what puts the cursor at `row` and `column`, each counted
/// from none.
fn place(frame: &mut String, row: usize, column: usize) {
    frame.push_str("\x1b[");
    frame.push_str(&(row + 1).to_string());
    frame.push(';');
    frame.push_str(&(column + 1).to_string());
    frame.push('H');
}

/// How many columns of a terminal `character` takes.
fn columns(character: char) -> usize {
    character.width().unwrap_or(0)
}

/// The characters written otherwise than as a `?` where only ASCII is, and
/// what each is written as: the degree as nothing, so that `68 °C` is
/// `68 C`, which reads as it does, where `68 ?C` would not.
const STAND_INS: [(char, &str); 1] = [('°', "")];

/// What stands in for `character` where only ASCII is, where anything
/// does.
fn stand_in(character: char) -> Option<&'static str> {
    STAND_INS
        .iter()
        .find(|(stood, _)| *stood == character)
        .map(|(_, stand_in)| *stand_in)
}

/// How many columns `character` takes as it is written in `glyphs`: in
/// ASCII, as its stand-in does, where it has one.
fn written_columns(character: char, glyphs: Glyphs) -> usize {
    match (glyphs, stand_in(character)) {
        (Glyphs::Ascii, Some(stand_in)) => stand_in.len(),
        _ => columns(character),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(columns: u16, rows: u16) -> Size {
        Size::of(Winsize {
            ws_row: rows,
            ws_col: columns,
            ws_xpixel: 0,
            ws_ypixel: 0,
        })
    }

    #[test]
    fn a_terminal_is_as_large_as_it_says_and_a_vt100_where_it_says_nothing() {
        assert_eq!(
            size(132, 50),
            Size {
                columns: 132,
                rows: 50
            }
        );
        assert_eq!(
            size(0, 0),
            Size {
                columns: 80,
                rows: 24
            }
        );
        assert_eq!(
            size(0, 10),
            Size {
                columns: 80,
                rows: 10
            }
        );
    }

    #[test]
    fn every_row_is_put_in_its_place_and_erased_and_each_line_written_in_its_style() {
        let lines = [
            Line::styled("Number".to_owned(), Style::BOLD),
            Line::styled("1 init".to_owned(), Style::REVERSE),
            Line::plain("q quit".to_owned()),
        ];
        assert_eq!(
            framed(&lines, 4, true),
            "\x1b[?25l\
             \x1b[1;1H\x1b[2K\x1b[1mNumber\x1b[m\
             \x1b[2;1H\x1b[2K\x1b[7m1 init\x1b[m\
             \x1b[3;1H\x1b[2Kq quit\
             \x1b[4;1H\x1b[2K"
        );
    }

    #[test]
    fn lines_beyond_the_rows_are_not_written() {
        let lines = [Line::plain("a".to_owned()), Line::plain("b".to_owned())];
        assert_eq!(framed(&lines, 1, true), "\x1b[?25l\x1b[1;1H\x1b[2Ka");
    }

    /// A terminal of UTF-8 and blocks, in colour and faint where asked.
    const UNICODE: Writing = Writing {
        glyphs: Glyphs::Unicode,
        colour: true,
        faint: true,
    };

    /// Into `written`, what writes `lines` over a terminal of `rows` rows
    /// showing nothing known yet, as `writing` says: all of them.
    fn frame(lines: &[Line], rows: u16, writing: Writing, written: &mut String) {
        let size = Size { columns: 80, rows };
        Screen::default().frame(lines.to_vec(), size, writing, written);
    }

    /// A screen of a head, the chosen row, which holds the cursor, and a
    /// foot.
    fn three() -> Vec<Line> {
        let mut chosen = Line::styled("> 1 init".to_owned(), Style::REVERSE);
        chosen.cursor = Some(0);
        vec![
            Line::styled("Number".to_owned(), Style::BOLD),
            chosen,
            Line::plain("q quit".to_owned()),
        ]
    }

    #[test]
    fn only_the_lines_that_changed_are_written_again_and_the_cursor_put_after() {
        let size = Size {
            columns: 80,
            rows: 4,
        };
        let mut screen = Screen::default();
        let mut written = String::new();
        screen.frame(three(), size, UNICODE, &mut written);
        assert_eq!(written.matches("\x1b[2K").count(), 4, "all of it first");
        // The same again: no line, and the cursor where it stands.
        written.clear();
        screen.frame(three(), size, UNICODE, &mut written);
        assert_eq!(written, "\x1b[2;1H\x1b[?25h");
        // One line changed: that row alone.
        let mut changed = three();
        changed[2] = Line::plain("q quits".to_owned());
        written.clear();
        screen.frame(changed.clone(), size, UNICODE, &mut written);
        assert_eq!(
            written,
            "\x1b[?25l\x1b[3;1H\x1b[2Kq quits\x1b[2;1H\x1b[?25h"
        );
        // A line that only stands out otherwise has changed.
        changed[2].style = Style::BOLD;
        written.clear();
        screen.frame(changed.clone(), size, UNICODE, &mut written);
        assert!(
            written.contains("\x1b[3;1H\x1b[2K\x1b[1mq quits"),
            "{written:?}"
        );
        // The cursor moved, and nothing else: no line.
        changed[1].cursor = None;
        changed[2].cursor = Some(2);
        written.clear();
        screen.frame(changed.clone(), size, UNICODE, &mut written);
        assert_eq!(written, "\x1b[3;3H\x1b[?25h");
        // A line gone is erased; and with no cursor, it stays hidden.
        changed.truncate(2);
        written.clear();
        screen.frame(changed, size, UNICODE, &mut written);
        assert_eq!(written, "\x1b[?25l\x1b[3;1H\x1b[2K");
        written.clear();
        screen.frame(three()[..2].to_vec(), size, UNICODE, &mut written);
        assert_eq!(written, "\x1b[2;1H\x1b[?25h");
        let mut hidden = three()[..2].to_vec();
        hidden[1].cursor = None;
        written.clear();
        screen.frame(hidden, size, UNICODE, &mut written);
        assert_eq!(written, "\x1b[?25l", "the cursor hidden, and nothing else");
    }

    #[test]
    fn everything_is_written_again_where_the_size_changed_or_the_screen_is_forgotten() {
        let size = Size {
            columns: 80,
            rows: 4,
        };
        let mut screen = Screen::default();
        let mut written = String::new();
        screen.frame(three(), size, UNICODE, &mut written);
        for size in [
            Size {
                columns: 79,
                ..size
            },
            Size { rows: 5, ..size },
        ] {
            written.clear();
            screen.frame(three(), size, UNICODE, &mut written);
            assert!(
                written.starts_with("\x1b[?25l\x1b[1;1H\x1b[2K"),
                "{written:?}"
            );
            assert_eq!(
                written.matches("\x1b[2K").count(),
                usize::from(size.rows),
                "{written:?}"
            );
        }
        screen.forget();
        written.clear();
        screen.frame(three(), Size { rows: 5, ..size }, UNICODE, &mut written);
        assert_eq!(written.matches("\x1b[2K").count(), 5, "{written:?}");
    }

    /// What `lines` are written as on a terminal of `rows` rows in Unicode,
    /// in colour or not.
    fn framed(lines: &[Line], rows: u16, colour: bool) -> String {
        let mut written = String::new();
        let writing = Writing { colour, ..UNICODE };
        frame(lines, rows, writing, &mut written);
        written
    }

    #[test]
    fn a_line_is_made_of_parts_each_in_its_own_style_over_the_style_of_the_whole() {
        let mut line = Line::plain("Memory ".to_owned());
        line.push("", Style::DIM);
        line.push("4 GiB", Style::BOLD);
        line.push(" of ", Style::PLAIN);
        line.push("||", Style::coloured(Colour::Red));
        assert_eq!(line.text, "Memory 4 GiB of ||");
        assert_eq!(
            line.segments().collect::<Vec<_>>(),
            [
                ("Memory ", Style::PLAIN),
                ("4 GiB", Style::BOLD),
                (" of ", Style::PLAIN),
                ("||", Style::coloured(Colour::Red)),
            ]
        );
        let mut chosen = Line::styled("> 1 ".to_owned(), Style::REVERSE);
        chosen.push("0", Style::DIM);
        chosen.push(" init", Style::PLAIN);
        let reverse_dim = Style {
            dim: true,
            ..Style::REVERSE
        };
        assert_eq!(
            chosen.segments().collect::<Vec<_>>(),
            [
                ("> 1 ", Style::REVERSE),
                ("0", reverse_dim),
                (" init", Style::REVERSE)
            ]
        );
        let mut red = Line::styled("[".to_owned(), Style::coloured(Colour::Red));
        red.push("|", Style::coloured(Colour::Green));
        assert_eq!(
            red.segments().collect::<Vec<_>>(),
            [
                ("[", Style::coloured(Colour::Red)),
                ("|", Style::coloured(Colour::Green))
            ],
            "a part's colour over the line's"
        );
    }

    #[test]
    fn a_line_appended_keeps_its_styles_and_its_cursor() {
        let mut line = Line::plain("Tab".to_owned());
        assert!(line.spans.is_empty(), "a plain line has no parts");
        let mut more = Line::styled(" shows".to_owned(), Style::BOLD);
        more.push(" heat", Style::DIM);
        more.cursor = Some(1);
        line.append(&more);
        assert_eq!(
            line.segments().collect::<Vec<_>>(),
            [
                ("Tab", Style::PLAIN),
                (" shows", Style::BOLD),
                (
                    " heat",
                    Style {
                        dim: true,
                        ..Style::BOLD
                    }
                )
            ],
            "each part over the style of the line it was in"
        );
        assert_eq!(line.cursor, Some(4), "where it stood in what was appended");
        let mut first = Line::plain("a".to_owned());
        first.cursor = Some(0);
        let mut second = Line::plain("b".to_owned());
        second.cursor = Some(1);
        first.append(&second);
        assert_eq!(first.cursor, Some(0), "the first cursor is kept");
    }

    #[test]
    fn a_line_cut_short_cuts_its_parts_and_keeps_its_cursor_within_it() {
        let mut line = Line::plain("ab".to_owned());
        line.push("cd", Style::BOLD);
        line.push("ef", Style::DIM);
        line.cursor = Some(5);
        line.truncate(3);
        assert_eq!(line.text, "abc");
        assert_eq!(
            line.segments().collect::<Vec<_>>(),
            [("ab", Style::PLAIN), ("c", Style::BOLD)]
        );
        assert_eq!(line.cursor, Some(3));
        line.truncate(2);
        assert_eq!(line.segments().collect::<Vec<_>>(), [("ab", Style::PLAIN)]);
        assert!(line.spans.is_empty(), "{line:?}");
    }

    #[test]
    fn each_part_is_written_in_its_style_and_its_colour_only_where_colour_is_wanted() {
        let mut line = Line::plain("Processor ".to_owned());
        line.push("[", Style::PLAIN);
        line.push("|", Style::coloured(Colour::Green));
        line.push("|", Style::coloured(Colour::Yellow));
        line.push("|", Style::coloured(Colour::Red));
        line.push("]", Style::PLAIN);
        line.push(" 0", Style::DIM);
        line.push(" load", Style::BOLD);
        let lines = [line];
        assert_eq!(
            framed(&lines, 1, true),
            "\x1b[?25l\x1b[1;1H\x1b[2KProcessor [\x1b[32m|\x1b[m\x1b[33m|\x1b[m\x1b[31m|\x1b[m]\
             \x1b[2m 0\x1b[m\x1b[1m load\x1b[m"
        );
        assert_eq!(
            framed(&lines, 1, false),
            "\x1b[?25l\x1b[1;1H\x1b[2KProcessor [|||]\x1b[2m 0\x1b[m\x1b[1m load\x1b[m",
            "no colour, but the rest"
        );
        let chosen = [Line::styled(
            "1 init".to_owned(),
            Style {
                colour: Some(Colour::Red),
                ..Style::REVERSE
            },
        )];
        assert_eq!(
            framed(&chosen, 1, true),
            "\x1b[?25l\x1b[1;1H\x1b[2K\x1b[7;31m1 init\x1b[m"
        );
    }

    #[test]
    fn a_key_is_written_bold_and_cyan_and_bold_alone_where_no_colour_is_wanted() {
        let mut line = Line::plain(String::new());
        line.push("q", Style::KEY);
        line.push(" quit", Style::PLAIN);
        let lines = [line];
        assert_eq!(
            framed(&lines, 1, true),
            "\x1b[?25l\x1b[1;1H\x1b[2K\x1b[1;36mq\x1b[m quit"
        );
        assert_eq!(
            framed(&lines, 1, false),
            "\x1b[?25l\x1b[1;1H\x1b[2K\x1b[1mq\x1b[m quit"
        );
    }

    #[test]
    fn the_cursor_is_hidden_while_the_screen_is_written_and_shown_where_a_line_holds_it() {
        let mut chosen = Line::styled("> 中 init".to_owned(), Style::REVERSE);
        chosen.cursor = Some(0);
        let mut search = Line::plain("Search: 中x".to_owned());
        search.cursor = Some(search.text.len());
        let written = framed(
            &[Line::plain("head".to_owned()), chosen, search.clone()],
            3,
            true,
        );
        assert!(written.starts_with("\x1b[?25l\x1b[1;1H"), "{written:?}");
        assert!(
            written.ends_with("\x1b[2;1H\x1b[?25h"),
            "the first: {written:?}"
        );
        let written = framed(&[Line::plain("head".to_owned()), search.clone()], 2, true);
        // By the columns before it: `中` takes two.
        assert!(written.ends_with("\x1b[2;12H\x1b[?25h"), "{written:?}");
        let mut ascii = String::new();
        let writing = Writing {
            glyphs: Glyphs::Ascii,
            ..UNICODE
        };
        frame(
            &[Line::plain("head".to_owned()), search.clone()],
            2,
            writing,
            &mut ascii,
        );
        assert!(ascii.ends_with("\x1b[2;12H\x1b[?25h"), "{ascii:?}");
        let written = framed(&[Line::plain("head".to_owned()), search], 1, true);
        assert!(
            !written.contains("\x1b[?25h"),
            "held by a line not written, it stays hidden: {written:?}"
        );
    }

    #[test]
    fn in_ascii_every_other_character_is_a_question_mark_for_each_column_it_takes() {
        // In UTF-8, `ț` ends in the byte a terminal of eight-bit characters
        // takes for the start of a sequence, here one that would follow.
        let mut line = Line::plain("ț12;1] ".to_owned());
        line.push("中e\u{301}°", Style::BOLD);
        let lines = [line];
        let writing = |glyphs| Writing { glyphs, ..UNICODE };
        let mut written = String::new();
        frame(&lines, 1, writing(Glyphs::Ascii), &mut written);
        // The degree is left out, as in `68 C`, which reads as `68 °C`
        // does, where `68 ?C` would not.
        assert_eq!(written, "\x1b[?25l\x1b[1;1H\x1b[2K?12;1] \x1b[1m??e\x1b[m");
        assert!(written.bytes().all(|byte| byte < 0x80), "{written:?}");
        written.clear();
        frame(&lines, 1, writing(Glyphs::Console), &mut written);
        assert_eq!(
            written,
            "\x1b[?25l\x1b[1;1H\x1b[2Kț12;1] \x1b[1m中e\u{301}°\x1b[m"
        );
    }

    #[test]
    fn in_ascii_a_degree_is_left_out_and_the_cursor_stands_by_what_was_written() {
        let mut line = Line::plain("68 °C 中x".to_owned());
        line.cursor = Some(line.text.len());
        let mut written = String::new();
        let writing = Writing {
            glyphs: Glyphs::Ascii,
            ..UNICODE
        };
        frame(&[line], 1, writing, &mut written);
        // Eight columns written, `68 C ??x`, and the cursor after them.
        assert_eq!(
            written,
            "\x1b[?25l\x1b[1;1H\x1b[2K68 C ??x\x1b[1;9H\x1b[?25h"
        );
    }

    #[test]
    fn where_faint_text_is_too_faint_to_read_nothing_is_written_faint() {
        let mut line = Line::plain("swap ".to_owned());
        line.push("0 B", Style::DIM);
        line.push(" load", Style::BOLD);
        let mut chosen = Line::styled("> ".to_owned(), Style::REVERSE);
        chosen.push("0.0%", Style::DIM);
        let lines = [line, chosen];
        let mut written = String::new();
        let console = Writing {
            faint: false,
            ..UNICODE
        };
        frame(&lines, 2, console, &mut written);
        assert_eq!(
            written,
            "\x1b[?25l\x1b[1;1H\x1b[2Kswap 0 B\x1b[1m load\x1b[m\
             \x1b[2;1H\x1b[2K\x1b[7m> \x1b[m\x1b[7m0.0%\x1b[m"
        );
        written.clear();
        frame(&lines, 2, UNICODE, &mut written);
        assert!(written.contains("\x1b[2m0 B\x1b[m"), "{written:?}");
        assert!(written.contains("\x1b[2;7m0.0%\x1b[m"), "{written:?}");
    }
}
