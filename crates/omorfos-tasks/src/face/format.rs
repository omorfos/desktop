//! How the face writes what it shows: text cut to a width in a
//! terminal's columns, each figure in its unit, and graphs.

use omorfos_i18n::{Value, Words};
use unicode_width::UnicodeWidthChar;

use crate::system::Usage;

/// The eighths of a block a graph is drawn in, from none to a whole.
const BLOCKS: [char; 9] = [' ', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];

/// The same steps, in what the Linux console's font has.
const ASCII: [char; 9] = [' ', '.', ':', '-', '=', '+', '*', '#', '@'];

/// The eighths of a block a bar ends in, from the left, from none to seven.
const EIGHTHS: [char; 8] = [' ', '▏', '▎', '▍', '▌', '▋', '▊', '▉'];

/// The messages that say an amount of bytes, in units each 1024 times the
/// one before.
const UNITS: [&str; 6] = [
    "bytes",
    "kibibytes",
    "mebibytes",
    "gibibytes",
    "tebibytes",
    "pebibytes",
];

/// How many columns of a terminal `character` takes: none for one that
/// joins another, two for a wide one.
fn columns(character: char) -> usize {
    character.width().unwrap_or(0)
}

/// How many columns of a terminal `text` takes.
pub(super) fn width(text: &str) -> usize {
    text.chars().map(columns).sum()
}

/// As much of `text` as fits in `width` columns, from its start; a wide
/// character that would not fit whole is left out.
pub(super) fn cut(text: &str, width: usize) -> &str {
    let mut taken = 0;
    for (at, character) in text.char_indices() {
        taken += columns(character);
        if taken > width {
            return &text[..at];
        }
    }
    text
}

/// `text` broken at its spaces into lines of at most `width` columns, as
/// many as it takes, its words in order and a space between each two on a
/// line: so that what is said is said whole, however narrow the terminal.
/// A word wider than a line alone is cut to it, as nothing else can be
/// done with it.
pub(super) fn wrapped(text: &str, width: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split(' ').filter(|word| !word.is_empty()) {
        let word = cut(word, width);
        match lines.last_mut() {
            Some(line) if self::width(line) + 1 + self::width(word) <= width => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_owned()),
        }
    }
    lines
}

/// Which side of its column a cell keeps to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Side {
    /// The left, as words do.
    Left,
    /// The right, as figures do.
    Right,
}

/// `text` cut to `width` columns and filled out to them with spaces, kept
/// to `side`.
pub(super) fn fit(text: &str, width: usize, side: Side) -> String {
    let text = cut(text, width);
    let fill = " ".repeat(width - self::width(text));
    match side {
        Side::Left => format!("{text}{fill}"),
        Side::Right => format!("{fill}{text}"),
    }
}

/// `value` as the face writes every figure: with one decimal below ten, as
/// 3.4, and whole from there, as 23. Which it is is judged of the value
/// rounded to its tenths, so that 9.96 is 10 as 10.04 is, and never 10.0.
pub(crate) fn figure(value: f64) -> String {
    if (value * 10.0).round() < 100.0 {
        format!("{value:.1}")
    } else {
        format!("{value:.0}")
    }
}

/// The share `share`, where one is the whole, in hundredths.
pub(crate) fn percent(words: &Words, share: f64) -> String {
    let value = figure(share * 100.0);
    words.say("percent", &[("value", Value::Words(&value))])
}

/// An amount of `bytes`, in the largest unit of which there is at least
/// one: whole bytes, or as many of a unit as [`figure`] writes.
pub(crate) fn bytes(words: &Words, bytes: f64) -> String {
    let mut value = bytes;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    let value = match unit {
        0 => format!("{value:.0}"),
        _ => figure(value),
    };
    words.say(UNITS[unit], &[("value", Value::Words(&value))])
}

/// `usage` said by `message`: what is used of all there is.
pub(crate) fn used_of(words: &Words, message: &str, usage: Usage) -> String {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a machine's bytes of memory are far fewer than a float holds exactly"
    )]
    let (used, total) = (
        bytes(words, usage.used as f64),
        bytes(words, usage.total as f64),
    );
    words.say(
        message,
        &[
            ("used", Value::Words(&used)),
            ("total", Value::Words(&total)),
        ],
    )
}

/// `bytes` each second.
pub(crate) fn rate(words: &Words, bytes: f64) -> String {
    let amount = self::bytes(words, bytes);
    words.say("per-second", &[("amount", Value::Words(&amount))])
}

/// `value`, a number of `unit`, as [`figure`] writes it.
pub(crate) fn amount(words: &Words, unit: &str, value: f64) -> String {
    let value = figure(value);
    words.say(unit, &[("value", Value::Words(&value))])
}

/// The step of a graph that stands for `share` of its height, where one is
/// the whole: in blocks, or in what the Linux console has, for `console`.
pub(super) fn step(share: f64, console: bool) -> char {
    let steps = if console { ASCII } else { BLOCKS };
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a share held between none and one, of eight steps, is a whole step of them"
    )]
    let at = (share.clamp(0.0, 1.0) * 8.0).round() as usize;
    steps[at]
}

/// A graph of the last `width` of `values`, oldest first and the latest
/// at the right, each a step of its share of `most`; filled out to the
/// left with spaces where there are fewer values. Nothing is drawn of a
/// figure whose most is none.
pub(super) fn graph(
    values: impl ExactSizeIterator<Item = f64>,
    most: f64,
    width: usize,
    console: bool,
) -> String {
    let skipped = values.len().saturating_sub(width);
    let mut graph = " ".repeat(width - (values.len() - skipped));
    let share = |value: f64| if most > 0.0 { value / most } else { 0.0 };
    graph.extend(
        values
            .skip(skipped)
            .map(|value| step(share(value), console)),
    );
    graph
}

/// What fills a bar `width` wide to `share` of it, where one is the whole:
/// in blocks to the nearest eighth of one, or in what the Linux console has,
/// for `console`, to the nearest whole.
pub(super) fn fill(share: f64, width: usize, console: bool) -> String {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a bar is as wide as a terminal, far less than a float holds exactly"
    )]
    let cells = share.clamp(0.0, 1.0) * width as f64;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a share held between none and one, of a bar's width, is a whole step of it; \
                  one that is not a number is none"
    )]
    let steps = |per: f64| (cells * per).round() as usize;
    if console {
        "|".repeat(steps(1.0))
    } else {
        let eighths = steps(8.0);
        let mut fill = "█".repeat(eighths / 8);
        if eighths % 8 > 0 {
            fill.push(EIGHTHS[eighths % 8]);
        }
        fill
    }
}

/// A graph of the last `width` of `values`, as [`graph`] draws it, each a
/// step of its share of the most among them: of a figure that has no most
/// of its own, as a rate.
pub(super) fn peaked(
    values: impl ExactSizeIterator<Item = f64> + Clone,
    width: usize,
    console: bool,
) -> String {
    let skipped = values.len().saturating_sub(width);
    let most = values.clone().skip(skipped).fold(0.0, f64::max);
    graph(values, most, width, console)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words() -> Words {
        Words::in_languages(&omorfos_i18n::TASKS, &[])
    }

    #[test]
    fn text_is_cut_by_the_columns_it_takes_never_inside_a_wide_character() {
        assert_eq!(width("ab中"), 4);
        assert_eq!(cut("ab中c", 3), "ab");
        assert_eq!(cut("ab中c", 4), "ab中");
        assert_eq!(cut("ab", 10), "ab");
        assert_eq!(cut("e\u{301}x", 1), "e\u{301}", "a mark joins its letter");
        assert_eq!(cut("abc", 0), "");
    }

    #[test]
    fn text_is_broken_at_its_spaces_into_lines_of_the_width_by_columns() {
        assert_eq!(
            wrapped("End 中中 now?  y ends it", 8),
            ["End 中中", "now? y", "ends it"]
        );
        assert_eq!(wrapped("a wordtoolong b", 4), ["a", "word", "b"]);
        assert_eq!(wrapped("ab cd", 5), ["ab cd"], "just fitting");
        assert_eq!(wrapped("ab cd", 0), ["", ""], "nothing fits, and it ends");
        assert_eq!(wrapped("", 10), Vec::<String>::new());
    }

    #[test]
    fn a_cell_is_filled_out_to_its_width_on_the_side_it_keeps_to() {
        assert_eq!(fit("中a", 5, Side::Left), "中a  ");
        assert_eq!(fit("42", 5, Side::Right), "   42");
        assert_eq!(fit("中中中", 5, Side::Left), "中中 ");
    }

    #[test]
    fn a_figure_has_one_decimal_below_ten_and_none_above() {
        assert_eq!(figure(3.44), "3.4");
        assert_eq!(figure(0.0), "0.0");
        assert_eq!(figure(10.0), "10");
        assert_eq!(figure(123.6), "124");
    }

    #[test]
    fn a_figure_that_rounds_up_to_ten_is_written_whole_as_ten_is() {
        assert_eq!(figure(9.96), "10");
        assert_eq!(figure(9.94), "9.9");
        let words = words();
        assert_eq!(percent(&words, 0.0996), "10%");
        assert_eq!(bytes(&words, 9.96 * 1024.0), "10 KiB");
    }

    #[test]
    fn shares_are_said_in_hundredths() {
        let words = words();
        assert_eq!(percent(&words, 0.034), "3.4%");
        assert_eq!(percent(&words, 0.5), "50%");
        assert_eq!(percent(&words, 2.5), "250%", "a process on several cores");
    }

    #[test]
    fn bytes_are_said_in_the_largest_unit_there_is_one_of() {
        let words = words();
        assert_eq!(bytes(&words, 0.0), "0 B");
        assert_eq!(bytes(&words, 1023.0), "1023 B");
        assert_eq!(bytes(&words, 1024.0), "1.0 KiB");
        assert_eq!(bytes(&words, 1536.0 * 1024.0), "1.5 MiB");
        assert_eq!(bytes(&words, 300.0 * 1024.0 * 1024.0 * 1024.0), "300 GiB");
        assert_eq!(bytes(&words, 2.0 * 1024f64.powi(4)), "2.0 TiB");
        assert_eq!(bytes(&words, 3.0 * 1024f64.powi(6)), "3072 PiB");
        assert_eq!(rate(&words, 2048.0), "2.0 KiB/s");
        assert_eq!(amount(&words, "celsius", 54.4), "54 °C");
        assert_eq!(amount(&words, "celsius", 54.6), "55 °C");
        assert_eq!(amount(&words, "watts", 9.54), "9.5 W");
        assert_eq!(amount(&words, "watts", 15.4), "15 W");
    }

    #[test]
    fn a_step_is_in_eighths_of_a_block_and_in_ascii_on_the_console() {
        assert_eq!(step(0.0, false), ' ');
        assert_eq!(step(0.5, false), '▄');
        assert_eq!(step(1.0, false), '█');
        assert_eq!(step(7.0, false), '█', "held to the whole");
        assert_eq!(step(-1.0, false), ' ');
        assert_eq!(step(f64::NAN, false), ' ');
        assert_eq!(step(0.5, true), '=');
        assert_eq!(step(1.0, true), '@');
    }

    #[test]
    fn a_graph_draws_the_latest_values_at_the_right() {
        let values = [0.0, 0.25, 0.5, 1.0];
        assert_eq!(graph(values.into_iter(), 1.0, 6, false), "   ▂▄█");
        assert_eq!(graph(values.into_iter(), 2.0, 2, false), "▂▄");
        assert_eq!(graph(values.into_iter(), 0.0, 4, true), "    ");
        assert_eq!(graph([].into_iter(), 1.0, 3, true), "   ");
    }

    #[test]
    fn a_bar_is_filled_to_its_share_in_eighths_of_a_block_and_in_ascii_on_the_console() {
        assert_eq!(fill(0.5, 8, false), "████");
        assert_eq!(fill(0.53, 8, false), "████▎", "4.24 of 8");
        assert_eq!(fill(0.57, 8, false), "████▌", "4.56 of 8");
        assert_eq!(fill(0.01, 8, false), "▏", "0.08 of 8, nearest an eighth");
        assert_eq!(fill(0.999, 8, false), "████████");
        assert_eq!(fill(1.0, 4, false), "████");
        assert_eq!(fill(2.0, 4, false), "████", "held to the whole");
        assert_eq!(fill(0.0, 4, false), "");
        assert_eq!(fill(-1.0, 4, true), "");
        assert_eq!(fill(f64::NAN, 4, false), "");
        assert_eq!(fill(0.53, 8, true), "||||");
        assert_eq!(fill(0.99, 8, true), "||||||||");
        assert_eq!(fill(0.5, 0, true), "");
    }

    #[test]
    fn a_graph_of_what_has_no_most_is_drawn_up_to_the_most_it_shows() {
        let values = [8.0, 1.0, 2.0, 4.0];
        assert_eq!(peaked(values.into_iter(), 5, false), " █▁▂▄");
        assert_eq!(
            peaked(values.into_iter(), 3, false),
            "▂▄█",
            "of those shown"
        );
        assert_eq!(peaked([0.0, 0.0].into_iter(), 3, true), "   ");
    }
}
