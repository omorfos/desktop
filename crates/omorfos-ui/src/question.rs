//! A box that asks: what is asked, lines under it, room for whatever the
//! asker puts there, such as a field to type in, and its buttons along the
//! bottom at the right, the one that goes on last. Drawn as the theme's
//! `question`, `question-detail` and `question-button` say, and laid out
//! from the theme's padding and the buttons' own sizes, so that every box
//! that asks is alike. What is asked, and its lines but one that changes
//! while the box is up, are wrapped whole, the box as tall as they make
//! it, so that nothing of what is asked is cut (#400).

use omorfos_config::{Part, States, Theme};

use crate::{Area, Canvas, Scale, Text, button, button_look, button_size};

/// How tall what is asked is, and each line under it, at least: as tall
/// as a line of their font needs, where that is taller.
const ASKED: u32 = 26;
const LINE: u32 = 20;
/// The room above the buttons, and between two of them.
const ABOVE: u32 = 16;
const BETWEEN: u32 = 8;

/// A line under what is asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line<'a> {
    /// Words wrapped onto as many rows as they take, nothing of them cut.
    Whole(&'a str),
    /// Words on one row, cut short where they are wider than the box: for
    /// what changes while the box is up, as a count of seconds, so that the
    /// box keeps its height, and its buttons their places, as it changes.
    One(&'a str),
}

/// A row of words in a box, and where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// Where it is.
    pub area: Area,
    /// What it says.
    pub said: String,
}

/// What a box asks, `N` buttons to answer it with.
#[derive(Debug, Clone, Copy)]
pub struct Asked<'a, const N: usize> {
    /// What is asked, wrapped whole.
    pub question: &'a str,
    /// The lines under it.
    pub lines: &'a [Line<'a>],
    /// How tall the room for what the asker puts there is: none for a box
    /// with only words.
    pub room: u32,
    /// What each button says, in the order they stand.
    pub buttons: [&'a str; N],
}

/// Where everything of a box is, within it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Laid<const N: usize> {
    /// How large it is.
    pub size: (u32, u32),
    /// The rows of what is asked.
    pub question: Vec<Row>,
    /// The rows of the lines under it.
    pub lines: Vec<Row>,
    /// The room for what the asker puts there.
    pub room: Area,
    /// Where each button is.
    pub buttons: [Area; N],
}

/// Lays out a box `width` wide asking what `asked` says: within the
/// `question` part's padding, what is asked, then the lines, each wrapped
/// to the room across unless it is to keep to one row, the room asked for,
/// and the buttons at the bottom, each as large as its words make it, at
/// the right.
#[must_use]
pub fn lay_out<const N: usize>(
    text: &mut Text,
    theme: &Theme,
    width: u32,
    asked: &Asked<'_, N>,
) -> Laid<N> {
    let inset = theme.style(Part::Question, States::NONE).inset();
    let room = width.saturating_sub(inset.across());
    let left = inset.left.cast_signed();
    let mut top = inset.top.cast_signed();
    let asked_font = theme.font(Part::Question, States::NONE);
    let detail_font = theme.font(Part::QuestionDetail, States::NONE);
    let asked_tall = asked_font.line().max(ASKED);
    let line_tall = detail_font.line().max(LINE);
    let mut rows = |said: Vec<String>, tall: u32| -> Vec<Row> {
        said.into_iter()
            .map(|said| {
                let area = (left, top, room, tall);
                top += tall.cast_signed();
                Row { area, said }
            })
            .collect()
    };
    let question = rows(
        text.wrap_whole(asked.question, room, asked_font),
        asked_tall,
    );
    let mut lines = Vec::new();
    for line in asked.lines {
        let said = match *line {
            Line::Whole(said) => text.wrap_whole(said, room, detail_font),
            Line::One(said) => vec![said.to_owned()],
        };
        lines.extend(rows(said, line_tall));
    }
    let given = (left, top, room, asked.room);
    top += (asked.room + ABOVE).cast_signed();
    // From the right, the last first.
    let sizes = asked
        .buttons
        .map(|said| button_size(text, (theme, Part::QuestionButton), said));
    let tall = sizes
        .iter()
        .map(|(_, tall)| *tall)
        .max()
        .unwrap_or_default();
    let mut end = width.saturating_sub(inset.right).cast_signed();
    let mut buttons = sizes.map(|(wide, _)| (0, top, wide, tall));
    for button in buttons.iter_mut().rev() {
        button.0 = end - button.2.cast_signed();
        end = button.0 - BETWEEN.cast_signed();
    }
    let height = top.unsigned_abs() + tall + inset.bottom;
    Laid {
        size: (width, height),
        question,
        lines,
        room: given,
        buttons,
    }
}

/// Paints a box laid out as `laid`, asking what `asked` says, each button
/// in the states `states` gives it, at `scale`. The room asked for is left
/// for the asker to draw on.
#[must_use]
pub fn paint_question<const N: usize>(
    text: &mut Text,
    theme: &Theme,
    (asked, laid): (&Asked<'_, N>, &Laid<N>),
    states: [States; N],
    scale: Scale,
) -> Canvas {
    let (width, height) = laid.size;
    let mut canvas = Canvas::scaled(width, height, scale);
    let style = theme.style(Part::Question, States::NONE);
    canvas.draw_box((0, 0, width, height), &style);
    let font = theme.font(Part::Question, States::NONE);
    for row in &laid.question {
        text.draw(&mut canvas, &row.said, row.area, style.color, font);
    }
    let detail = theme.style(Part::QuestionDetail, States::NONE);
    let detail_font = theme.font(Part::QuestionDetail, States::NONE);
    for row in &laid.lines {
        text.draw(&mut canvas, &row.said, row.area, detail.color, detail_font);
    }
    let buttons = asked.buttons.iter().zip(laid.buttons).zip(states);
    for ((said, area), states) in buttons {
        let (style, font) = button_look(theme, Part::QuestionButton, states);
        button(&mut canvas, text, (&style, font), (said, area));
    }
    canvas
}

/// Which of `laid`'s buttons `point` is on, by its place among them.
#[must_use]
pub fn button_at<const N: usize>(laid: &Laid<N>, (x, y): (i32, i32)) -> Option<usize> {
    let on = |(left, top, width, height): &Area| {
        (*left..*left + width.cast_signed()).contains(&x)
            && (*top..*top + height.cast_signed()).contains(&y)
    };
    laid.buttons.iter().position(on)
}

#[cfg(test)]
mod tests {
    use omorfos_config::State;

    use super::*;

    fn asked<'a>(lines: &'a [Line<'a>], room: u32) -> Asked<'a, 2> {
        Asked {
            question: "Shut down now?",
            lines,
            room,
            buttons: ["Cancel", "Shut down"],
        }
    }

    #[test]
    fn a_box_is_laid_out_within_its_padding_with_its_buttons_at_the_bottom_right() {
        let theme = Theme::default();
        let mut text = Text::new();
        let inset = theme.style(Part::Question, States::NONE).inset();
        let lines = [Line::Whole("One"), Line::One("Two")];
        let laid = lay_out(&mut text, &theme, 380, &asked(&lines, 0));
        let (left, top) = (inset.left.cast_signed(), inset.top.cast_signed());
        let question = Row {
            area: (left, top, 380 - inset.across(), ASKED),
            said: "Shut down now?".to_owned(),
        };
        assert_eq!(laid.question, [question]);
        assert_eq!(laid.lines.len(), 2);
        assert_eq!(laid.lines[1].area.1, top + (ASKED + LINE).cast_signed());
        let [cancel, go_on] = laid.buttons;
        let (go_wide, tall) = button_size(&mut text, (&theme, Part::QuestionButton), "Shut down");
        assert_eq!(
            go_on.0 + go_on.2.cast_signed(),
            (380 - inset.right).cast_signed(),
            "at the right"
        );
        assert_eq!((go_on.2, go_on.3), (go_wide, tall));
        assert_eq!(
            cancel.0 + cancel.2.cast_signed() + BETWEEN.cast_signed(),
            go_on.0,
            "before it"
        );
        assert_eq!(laid.size.1, go_on.1.unsigned_abs() + tall + inset.bottom);

        // Room asked for comes under the lines, and moves the buttons down.
        let roomy = lay_out(&mut text, &theme, 380, &asked(&lines, 50));
        assert_eq!(roomy.room.1, laid.lines[1].area.1 + LINE.cast_signed());
        assert_eq!(roomy.room.3, 50);
        assert_eq!(roomy.buttons[0].1, laid.buttons[0].1 + 50);
        assert_eq!(roomy.size.1, laid.size.1 + 50);
    }

    #[test]
    fn what_is_asked_and_each_line_are_as_tall_as_their_text_and_never_shorter_than_built_in() {
        let css = "dialog.question { font-size: 36pt; }\n\
                   dialog.question > detail { font-size: 30pt; }\n";
        let theme = Theme::parse(css).unwrap();
        let mut text = Text::new();
        let lines = [Line::Whole("One"), Line::One("Two")];
        let laid = lay_out(&mut text, &theme, 380, &asked(&lines, 0));
        // Five thirds of the points: 60 and 50.
        // What is asked takes as many rows as the font makes it at that
        // size, each as tall as its text, and the lines go under the last.
        let question: Vec<Area> = laid.question.iter().map(|row| row.area).collect();
        let rows = [laid.lines[0].area, laid.lines[1].area];
        assert!(question.iter().all(|area| area.3 == 60), "{question:?}");
        let last = question[question.len() - 1];
        assert_eq!(rows[0].1, last.1 + 60);
        assert_eq!((rows[0].3, rows[1].1 - rows[0].1), (50, 50));
        assert_eq!(laid.buttons[0].1, rows[1].1 + 50 + ABOVE.cast_signed());
        // The buttons, written in the box's font, are as tall as their words
        // too, and the box holds them (ADR 136).
        let words = theme.font(Part::QuestionButton, States::NONE).line();
        assert_eq!(words, 60, "the buttons' words are the box's");
        assert!(
            laid.buttons.iter().all(|button| button.3 == 60),
            "{:?}",
            laid.buttons
        );
        let foot = laid.buttons[0].1.unsigned_abs() + 60;
        assert!(laid.size.1 >= foot, "{} under {foot}", laid.size.1);
        // Small text keeps the rows as built in.
        let css = "dialog.question { font-size: 6pt; }\n\
                   dialog.question > detail { font-size: 6pt; }\n";
        let theme = Theme::parse(css).unwrap();
        let laid = lay_out(&mut text, &theme, 380, &asked(&lines, 0));
        assert_eq!(
            (laid.question[0].area.3, laid.lines[0].area.3),
            (ASKED, LINE)
        );
    }

    #[test]
    fn a_buttons_words_at_40pt_are_drawn_whole_within_it_and_clear_of_its_edges() {
        // At 40pt a line is 66 units, and words that rise and fall, as "Jog",
        // are inked over more than the 36 the built-in theme makes a button:
        // they are drawn whole, as tall as they are drawn alone, and touch
        // neither its top nor its foot (ADR 136). The buttons are red, to be
        // told from their words.
        let css = "dialog.question > button { font-size: 40pt; background: #ff0000; \
                   border-radius: 0; color: #00ff00 }";
        let theme = Theme::parse(css).unwrap();
        let mut text = Text::new();
        let lines = [Line::Whole("One"), Line::One("Two")];
        let asked = Asked {
            buttons: ["Jog", "Quit by"],
            ..asked(&lines, 0)
        };
        // Wide enough for both side by side at that size.
        let laid = lay_out(&mut text, &theme, 760, &asked);
        assert!(laid.buttons[0].0 > 0, "{:?}", laid.buttons);
        let states = [States::NONE, States::NONE];
        let canvas = paint_question(&mut text, &theme, (&asked, &laid), states, Scale::ONE);
        let font = theme.font(Part::QuestionButton, States::NONE);
        for (area, said) in laid.buttons.into_iter().zip(asked.buttons) {
            drawn_whole(&mut text, &canvas, (area, 0xffff_0000), (said, font));
        }
    }

    /// Asserts that `said`, in `font`, is drawn in `area` of `canvas`, whose
    /// ground is `ground`, whole: on as many rows as it is drawn alone, none
    /// of them the area's first or last.
    pub(crate) fn drawn_whole(
        text: &mut Text,
        canvas: &Canvas,
        (area, ground): (Area, u32),
        (said, font): (&str, &omorfos_config::Font),
    ) {
        let (left, top, wide, tall) = area;
        let (left, top) = (left.unsigned_abs(), top.unsigned_abs());
        let inked = |canvas: &Canvas, y: u32, ground: u32| {
            (left..left + wide).any(|x| canvas.at(x, y) != ground)
        };
        let rows: Vec<u32> = (top..top + tall)
            .filter(|y| inked(canvas, *y, ground))
            .collect();
        assert!(!rows.is_empty(), "{said}: no ink in {area:?}");
        assert!(rows[0] > top, "{said}: ink on the top row of {area:?}");
        assert!(
            rows[rows.len() - 1] < top + tall - 1,
            "{said}: ink on the foot of {area:?}"
        );
        let line = font.line();
        let mut alone = Canvas::scaled(left + wide, line * 3, Scale::ONE);
        let white = omorfos_config::Color::rgb(255, 255, 255);
        text.draw(
            &mut alone,
            said,
            (left.cast_signed(), line.cast_signed(), wide, line),
            white,
            font,
        );
        let whole: Vec<u32> = (0..line * 3).filter(|y| inked(&alone, *y, 0)).collect();
        let whole = whole[whole.len() - 1] - whole[0] + 1;
        assert_eq!(rows[rows.len() - 1] - rows[0] + 1, whole, "{said}: cut");
    }

    #[test]
    fn what_is_asked_and_a_whole_line_wider_than_the_box_are_wrapped_with_nothing_cut() {
        // A program's name in a sandbox is its identifier, one word as long
        // as D-Bus lets a name be: it is said whole, over as many rows as
        // it takes, and the box grows to hold it (#400).
        let theme = Theme::default();
        let mut text = Text::new();
        let name = format!("org.example.{}", "a".repeat(240));
        let question = format!("{name} wants to share your screen");
        let warning = "It would see everything on it until you stop, every window \
                       and every notification that comes while it is shared.";
        let count = format!("Stopping in 10 seconds{}", " and more".repeat(20));
        let lines = [Line::Whole(warning), Line::One(&count)];
        let asked = Asked {
            question: &question,
            lines: &lines,
            room: 0,
            buttons: ["Cancel", "Share"],
        };
        let laid = lay_out(&mut text, &theme, 440, &asked);
        let inset = theme.style(Part::Question, States::NONE).inset();
        let room = 440 - inset.across();
        let font = theme.font(Part::Question, States::NONE);
        assert!(laid.question.len() > 2, "{:?}", laid.question);
        let said: Vec<&str> = laid.question.iter().map(|row| row.said.as_str()).collect();
        assert_eq!(said.concat().replace(' ', ""), question.replace(' ', ""));
        for (row, below) in laid.question.iter().zip(&laid.question[1..]) {
            assert_eq!(
                below.area.1,
                row.area.1 + row.area.3.cast_signed(),
                "row under row"
            );
        }
        assert!(
            laid.question
                .iter()
                .all(|row| text.measure(&row.said, font) <= room)
        );
        // The warning is wrapped whole too; the count, which changes while
        // the box is up, keeps to one row, so that the box keeps its height.
        let detail = theme.font(Part::QuestionDetail, States::NONE);
        let (warned, counted) = laid.lines.split_at(laid.lines.len() - 1);
        assert!(warned.len() > 1, "{warned:?}");
        assert_eq!(
            warned
                .iter()
                .map(|row| row.said.as_str())
                .collect::<Vec<_>>()
                .join(" "),
            warning.split_whitespace().collect::<Vec<_>>().join(" ")
        );
        assert!(
            warned
                .iter()
                .all(|row| text.measure(&row.said, detail) <= room)
        );
        assert_eq!(counted[0].said, count);
        // The buttons come under it all, and the box holds them.
        let last = &counted[0].area;
        assert_eq!(
            laid.buttons[0].1,
            last.1 + last.3.cast_signed() + ABOVE.cast_signed()
        );
        assert_eq!(
            laid.size.1,
            laid.buttons[0].1.unsigned_abs() + laid.buttons[0].3 + inset.bottom
        );
        // And it is painted as it is laid out: ink on each of its rows.
        let states = [States::NONE, States::NONE];
        let canvas = paint_question(&mut text, &theme, (&asked, &laid), states, Scale::ONE);
        let background = theme.style(Part::Question, States::NONE).background;
        let background = u32::from_be_bytes([
            background.alpha,
            background.red,
            background.green,
            background.blue,
        ]);
        for row in laid.question.iter().chain(&laid.lines) {
            let (left, top, wide, tall) = row.area;
            let inked = (top.unsigned_abs()..top.unsigned_abs() + tall).any(|y| {
                (left.unsigned_abs()..left.unsigned_abs() + wide)
                    .any(|x| canvas.at(x, y) != background)
            });
            assert!(inked, "{row:?} drawn");
        }
    }

    #[test]
    fn a_box_is_painted_with_its_words_and_its_buttons_and_says_which_is_where() {
        let theme = Theme::default();
        let mut text = Text::new();
        let lines = [Line::Whole("Whatever is not saved will be lost.")];
        let asked = asked(&lines, 0);
        let laid = lay_out(&mut text, &theme, 380, &asked);
        let states = [States::NONE, States::NONE.with(State::Active)];
        let canvas = paint_question(&mut text, &theme, (&asked, &laid), states, Scale::ONE);
        assert_eq!(canvas.units(), laid.size);
        let [cancel, go_on] = laid.buttons;
        let (x, y) = (go_on.0 + 4, go_on.1 + 4);
        let accent = theme
            .style(Part::QuestionButton, States::NONE.with(State::Active))
            .background;
        let accent = u32::from_be_bytes([accent.alpha, accent.red, accent.green, accent.blue]);
        assert_eq!(
            canvas.at(x.unsigned_abs(), y.unsigned_abs()),
            accent,
            "the one that goes on"
        );
        assert_eq!(button_at(&laid, (x, y)), Some(1));
        assert_eq!(button_at(&laid, (cancel.0 + 1, cancel.1 + 1)), Some(0));
        assert_eq!(button_at(&laid, (cancel.0 - 2, cancel.1 + 1)), None);
        assert_eq!(button_at(&laid, (x, go_on.1 - 1)), None);
    }
}
