//! The keys a terminal sends, from the bytes it sends them as.
//!
//! A key that is a character arrives as itself, in UTF-8; the others as
//! the escape sequences every terminal since the VT100 sends: `ESC [`, or
//! `ESC O` where the terminal has its cursor keys in application mode,
//! then what tells them apart. Escape pressed alone is `ESC` alone, the
//! byte every sequence starts with, and it is told apart from the start of
//! a sequence by what came with it: the bytes of a key pressed arrive
//! together, in one read, so an `ESC` with `[` or `O` and more after it in
//! the same read starts a sequence, and one with nothing after it, or
//! anything else, is Escape. Escape followed by `[` and nothing more,
//! within one read, is taken for Escape and `[`, as typed.

use omorfos_shell::clean::clean;

/// A key pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Key {
    /// The arrow up.
    Up,
    /// The arrow down.
    Down,
    /// Page Up.
    PageUp,
    /// Page Down.
    PageDown,
    /// Home.
    Home,
    /// End.
    End,
    /// Enter, or Return.
    Enter,
    /// Escape.
    Escape,
    /// Backspace.
    Backspace,
    /// Tab.
    Tab,
    /// Delete.
    Delete,
    /// Ctrl+C, which the terminal gives the program as a key while it has
    /// the keys raw, rather than interrupting it.
    Interrupt,
    /// A character typed.
    Char(char),
    /// A character pasted, which is no key: it is typed into a search,
    /// and is nothing otherwise.
    Pasted(char),
    /// A paste starting, which is no key either: said even where nothing
    /// is pasted, so that a paste that ends itself at once, and goes on
    /// as typed, is told from what is typed.
    Paste,
}

/// The escape byte, which every sequence starts with and Escape is alone.
const ESCAPE: u8 = 0x1b;

/// Ctrl+C.
const INTERRUPT: u8 = 0x03;

/// What a terminal sends before what is pasted, and after it, where it is
/// asked to tell what is pasted from what is typed.
const PASTE_START: &[u8] = b"\x1b[200~";
const PASTE_END: &[u8] = b"\x1b[201~";

/// What tells the keys from the bytes a terminal sends, read after read: a
/// paste can take more than one read, and its start and end can be parted
/// by the end of one.
#[derive(Debug, Default)]
pub(crate) struct Decoder {
    /// Whether what comes is pasted.
    pasting: bool,
    /// How many bytes of the start of a paste the last read ended with.
    starting: usize,
    /// How many bytes of the end of a paste the last read ended with.
    ending: usize,
}

impl Decoder {
    /// Into `keys`, the keys `bytes` say, in order: all that one read of
    /// the terminal gave. What says no key this program has a use for, as
    /// the arrows left and right, a function key or Ctrl+Z, is left out,
    /// as is a tab pasted, which is no character to search for; and what
    /// is pasted is said as [`Key::Pasted`], after [`Key::Paste`], so that
    /// it is not taken for keys.
    pub(crate) fn decode(&mut self, bytes: &[u8], keys: &mut Vec<Key>) {
        let mut at = 0;
        // The rest of the start of a paste the last read ended with.
        let rest = &PASTE_START[std::mem::take(&mut self.starting)..];
        if rest.len() < PASTE_START.len() && bytes.starts_with(rest) {
            self.pasting = true;
            keys.push(Key::Paste);
            at = rest.len();
        }
        while let Some(&byte) = bytes.get(at) {
            if self.pasting {
                at += self.paste(&bytes[at..], keys);
                continue;
            }
            let left = &bytes[at..];
            if left.starts_with(PASTE_START) {
                self.pasting = true;
                keys.push(Key::Paste);
                at += PASTE_START.len();
                continue;
            }
            // So much of the start of a paste that it is no key, as
            // `ESC [ 2`, at the end of the read: looked for over the next.
            if left.len() >= 3 && PASTE_START.starts_with(left) {
                self.starting = left.len();
                return;
            }
            let (key, length) = match byte {
                ESCAPE => escaped(&bytes[at + 1..]),
                b'\r' | b'\n' => (Some(Key::Enter), 1),
                0x7f | 0x08 => (Some(Key::Backspace), 1),
                b'\t' => (Some(Key::Tab), 1),
                INTERRUPT => (Some(Key::Interrupt), 1),
                ..0x20 => (None, 1),
                _ => {
                    let (character, length) = character(&bytes[at..]);
                    (character.map(Key::Char), length)
                }
            };
            keys.extend(key);
            at += length;
        }
    }

    /// Into `keys`, what `bytes` paste, up to the end of the paste, which
    /// ends it; and how many bytes that took. Its end can be parted by the
    /// end of a read, and is looked for across it. What starts as its end
    /// does, and is not, is left out, as an escape and what follows it
    /// pasted are no characters to search for. Ctrl+C ends the paste and
    /// is Ctrl+C, so that a paste never ended takes no way out with it.
    fn paste(&mut self, bytes: &[u8], keys: &mut Vec<Key>) -> usize {
        let mut at = 0;
        while let Some(&byte) = bytes.get(at) {
            if byte == PASTE_END[self.ending] {
                self.ending += 1;
                at += 1;
                if self.ending == PASTE_END.len() {
                    *self = Self::default();
                    return at;
                }
            } else if self.ending > 0 {
                // This byte is looked at again, as what may start the end.
                self.ending = 0;
            } else if byte == INTERRUPT {
                self.pasting = false;
                keys.push(Key::Interrupt);
                return at + 1;
            } else {
                let (character, length) = character(&bytes[at..]);
                keys.extend(character.map(Key::Pasted));
                at += length;
            }
        }
        at
    }
}

/// The key that `rest`, all that came after an escape byte in the same
/// read, makes of it, and how many bytes it takes with that byte.
fn escaped(rest: &[u8]) -> (Option<Key>, usize) {
    match rest {
        [introducer @ (b'[' | b'O'), sequence @ ..] if !sequence.is_empty() => {
            let (key, length) = sequence_key(*introducer, sequence);
            (key, 2 + length)
        }
        _ => (Some(Key::Escape), 1),
    }
}

/// The key the sequence `sequence`, after `ESC` and `introducer`, says,
/// and how many of its bytes it takes: up to its final byte, or all of
/// them where the read ends before it.
fn sequence_key(introducer: u8, sequence: &[u8]) -> (Option<Key>, usize) {
    // The Linux console sends its first function keys as `ESC [ [` and a
    // letter.
    if let [b'[', _, ..] = sequence {
        return (None, 2);
    }
    let Some(end) = sequence
        .iter()
        .position(|byte| (0x40..=0x7e).contains(byte))
    else {
        return (None, sequence.len());
    };
    let parameters = &sequence[..end];
    let key = match (introducer, sequence[end]) {
        (_, b'A') => Some(Key::Up),
        (_, b'B') => Some(Key::Down),
        (_, b'H') => Some(Key::Home),
        (_, b'F') => Some(Key::End),
        (b'[', b'~') => numbered(parameters),
        _ => None,
    };
    (key, end + 1)
}

/// The key `ESC [ n ~` says, by its first parameter, `n`.
fn numbered(parameters: &[u8]) -> Option<Key> {
    match parameters.split(|&byte| byte == b';').next() {
        Some(b"1" | b"7") => Some(Key::Home),
        Some(b"3") => Some(Key::Delete),
        Some(b"4" | b"8") => Some(Key::End),
        Some(b"5") => Some(Key::PageUp),
        Some(b"6") => Some(Key::PageDown),
        _ => None,
    }
}

/// The character `bytes` starts with, and its length; or nothing, and the
/// length of what is not UTF-8 there. A control or format character, as
/// one pasted, is no character: what is typed is shown, and such a
/// character drawn in a terminal can be an instruction to it, or turn the
/// text round (ADR 137).
fn character(bytes: &[u8]) -> (Option<char>, usize) {
    let chunk = bytes.utf8_chunks().next();
    let valid = chunk
        .as_ref()
        .and_then(|chunk| chunk.valid().chars().next());
    match valid {
        Some(character) => {
            let mut encoded = [0; 4];
            let encoded = character.encode_utf8(&mut encoded);
            let shown = !clean(encoded).is_empty();
            (shown.then_some(character), encoded.len())
        }
        None => (None, chunk.map_or(1, |chunk| chunk.invalid().len())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(bytes: &[u8]) -> Vec<Key> {
        read(&[bytes])
    }

    /// The keys of `reads`, each what one read of the terminal gave, in
    /// turn.
    fn read(reads: &[&[u8]]) -> Vec<Key> {
        let mut decoder = Decoder::default();
        let mut keys = Vec::new();
        for bytes in reads {
            decoder.decode(bytes, &mut keys);
        }
        keys
    }

    /// A paste of `text`: its start, and each of its characters.
    fn pasted(text: &str) -> Vec<Key> {
        let mut keys = vec![Key::Paste];
        keys.extend(text.chars().map(Key::Pasted));
        keys
    }

    #[test]
    fn the_start_of_a_paste_is_said_even_where_nothing_is_pasted() {
        assert_eq!(
            keys(b"\x1b[200~\x1b[201~y\x1b[201~"),
            [Key::Paste, Key::Char('y')]
        );
        assert_eq!(read(&[b"\x1b[20", b"0~"]), [Key::Paste]);
    }

    #[test]
    fn what_is_pasted_is_told_from_what_is_typed() {
        let mut expected = pasted("ey q");
        expected.push(Key::Char('q'));
        assert_eq!(keys(b"\x1b[200~ey q\x1b[201~q"), expected);
    }

    #[test]
    fn a_paste_is_told_over_reads_however_they_part_it() {
        let mut expected = pasted("abc中");
        expected.push(Key::Char('q'));
        assert_eq!(
            read(&[b"\x1b[200~ab", "c中\x1b[20".as_bytes(), b"1", b"~q"]),
            expected
        );
        assert_eq!(
            read(&[b"\x1b[200~a\x1b", b"[201~q"]),
            [Key::Paste, Key::Pasted('a'), Key::Char('q')]
        );
        let mut expected = vec![Key::Char('j')];
        expected.extend(pasted("ey"));
        assert_eq!(read(&[b"j\x1b[20", b"0~ey\x1b[201~"]), expected);
        assert_eq!(read(&[b"\x1b[2", b"00~e\x1b[201~"]), pasted("e"));
    }

    #[test]
    fn what_starts_as_a_paste_does_at_the_end_of_a_read_and_is_not_one_is_left_out() {
        assert_eq!(read(&[b"\x1b[20", b"x"]), [Key::Char('x')]);
        assert_eq!(
            read(&[b"\x1b[", b"x"]),
            [Key::Escape, Key::Char('['), Key::Char('x')]
        );
    }

    #[test]
    fn what_a_paste_holds_that_starts_like_its_end_and_is_not_is_left_out() {
        assert_eq!(keys(b"\x1b[200~a\x1b[2xb\x1b\x1b[201~"), pasted("axb"));
    }

    #[test]
    fn control_characters_pasted_are_no_key_and_ctrl_c_ends_the_paste_and_quits() {
        assert_eq!(keys(b"\x1b[200~a\r\n\tb\x1b[201~"), pasted("ab"));
        // A paste never ended takes no way out with it.
        assert_eq!(
            keys(b"\x1b[200~a\x03q"),
            [Key::Paste, Key::Pasted('a'), Key::Interrupt, Key::Char('q')]
        );
    }

    #[test]
    fn characters_are_keys_as_typed_in_utf_8() {
        assert_eq!(
            keys("qź中".as_bytes()),
            [Key::Char('q'), Key::Char('ź'), Key::Char('中')]
        );
    }

    #[test]
    fn enter_backspace_tab_and_ctrl_c_are_told_by_their_bytes() {
        assert_eq!(
            keys(b"\r\n\x7f\x08\t\x03"),
            [
                Key::Enter,
                Key::Enter,
                Key::Backspace,
                Key::Backspace,
                Key::Tab,
                Key::Interrupt
            ]
        );
    }

    #[test]
    fn ctrl_z_and_other_control_bytes_are_no_key() {
        assert_eq!(keys(b"\x1a\x00a"), [Key::Char('a')]);
    }

    #[test]
    fn escape_alone_in_a_read_is_escape() {
        assert_eq!(keys(b"\x1b"), [Key::Escape]);
        assert_eq!(keys(b"a\x1b"), [Key::Char('a'), Key::Escape]);
    }

    #[test]
    fn escape_followed_by_what_starts_no_sequence_is_escape_and_that() {
        assert_eq!(keys(b"\x1by"), [Key::Escape, Key::Char('y')]);
        assert_eq!(keys(b"\x1b\x1b"), [Key::Escape, Key::Escape]);
        assert_eq!(keys(b"\x1b["), [Key::Escape, Key::Char('[')]);
    }

    #[test]
    fn the_arrows_up_and_down_are_keys_either_way_a_terminal_sends_them() {
        assert_eq!(
            keys(b"\x1b[A\x1b[B\x1bOA\x1bOB\x1b[1;5A"),
            [Key::Up, Key::Down, Key::Up, Key::Down, Key::Up]
        );
    }

    #[test]
    fn home_end_the_pages_and_delete_are_keys_in_each_form_terminals_send() {
        assert_eq!(
            keys(b"\x1b[H\x1b[F\x1bOH\x1bOF\x1b[1~\x1b[7~\x1b[4~\x1b[8~"),
            [
                Key::Home,
                Key::End,
                Key::Home,
                Key::End,
                Key::Home,
                Key::Home,
                Key::End,
                Key::End
            ]
        );
        assert_eq!(
            keys(b"\x1b[5~\x1b[6~\x1b[3~\x1b[3;2~"),
            [Key::PageUp, Key::PageDown, Key::Delete, Key::Delete]
        );
    }

    #[test]
    fn sequences_of_keys_without_a_use_here_are_left_out_whole() {
        assert_eq!(
            keys(b"\x1b[C\x1b[D\x1b[2~\x1b[~\x1b[15~\x1bOP\x1b[[A\x1bOC~q"),
            [Key::Char('~'), Key::Char('q')]
        );
    }

    #[test]
    fn a_sequence_the_read_ends_inside_is_left_out() {
        assert_eq!(keys(b"q\x1b[12"), [Key::Char('q')]);
    }

    #[test]
    fn control_and_format_characters_typed_or_pasted_are_no_key() {
        // A control character of the eight-bit set, which a terminal may
        // take as the start of a sequence, and a right-to-left override.
        assert_eq!(keys("\u{9b}q\u{202e}".as_bytes()), [Key::Char('q')]);
    }

    #[test]
    fn what_is_not_utf_8_is_left_out_and_what_follows_it_kept() {
        assert_eq!(keys(b"\xff\xfeq\xe4"), [Key::Char('q')]);
    }
}
