//! Completion on Tab in bash, zsh and fish, made from what each program
//! already says of itself, as its manual page is, so that what a shell
//! offers and what the program takes cannot disagree; and kept in
//! `completions/` by a test that makes the scripts again.
//!
//! What is offered depends only on the words typed before the one being
//! completed, written out in each script as a list of those words and what
//! follows them: no shell has to understand the program.

use std::fmt::Write as _;

use crate::help::{ASKED, About};

/// What a shell offers on Tab after some words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Offer {
    /// These words, each with what it is, or nothing said of it.
    Words(Vec<(String, String)>),
    /// The names of files.
    Files,
    /// The names of programs that can be run.
    Programs,
}

/// What is offered after the words typed so far, written one after the
/// other with a space between: none for the first word.
pub type Offers = Vec<(String, Offer)>;

/// The scripts that complete the program `about` tells of, in bash, zsh
/// and fish, each with the path under `completions/` it is kept at: its
/// commands and options, as `about` has them, and `known`, what else it
/// is to offer after the words given with each, added to what follows them
/// already.
///
/// # Errors
///
/// Returns a word to be offered or typed that a shell would read as more
/// than itself, as one with a space, a quote or a `$` in it would be.
pub fn scripts(about: &About, known: Offers) -> Result<[(String, String); 3], String> {
    let mut offers = told(about);
    for (after, offer) in known {
        add(&mut offers, &after, offer);
    }
    let words = offers.iter().flat_map(|(after, offer)| {
        let offered = match offer {
            Offer::Words(words) => words.iter().map(|(word, _)| word.as_str()).collect(),
            Offer::Files | Offer::Programs => Vec::new(),
        };
        after.split_whitespace().chain(offered)
    });
    let taking = taking(about);
    if let Some(word) = words
        .chain(taking.iter().copied())
        .find(|word| !plain(word))
    {
        return Err(format!("`{word}` is not to be offered as it is"));
    }
    let name = about.name;
    Ok([
        (format!("bash/{name}"), bash(name, &taking, &offers)),
        (format!("zsh/_{name}"), zsh(name, &taking, &offers)),
        (format!("fish/{name}.fish"), fish(name, &taking, &offers)),
    ])
}

/// What `about` says is offered: at first its commands' first words and
/// its options; after each word of a command, the next; after a command,
/// its options; and after an option that takes a path, files.
fn told(about: &About) -> Offers {
    let mut offers = Offers::new();
    for (said, does) in about.commands {
        let words: Vec<&str> = said.split_whitespace().collect();
        // The words typed as they are, up to the first of what stands for
        // something, as `KEY`, or may be left out, as `[--whole]`.
        let literal = words.iter().take_while(|word| {
            word.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
        });
        let literal: Vec<&str> = literal.copied().collect();
        for (place, word) in literal.iter().enumerate() {
            // A word that only begins a command, as `config` does, is told
            // by the commands it begins.
            let last = place + 1 == literal.len();
            let what = if last { *does } else { "" };
            let offer = Offer::Words(vec![((*word).to_owned(), what.to_owned())]);
            add(&mut offers, &literal[..place].join(" "), offer);
        }
        let options = words.iter().filter_map(|word| {
            let option = word.strip_prefix('[')?.strip_suffix(']')?;
            option
                .starts_with("--")
                .then(|| (option.to_owned(), String::new()))
        });
        let options: Vec<(String, String)> = options.collect();
        if !options.is_empty() {
            add(&mut offers, &literal.join(" "), Offer::Words(options));
        }
    }
    for (said, does) in about.options.iter().chain(ASKED) {
        let (forms, takes) = forms(said);
        for word in forms {
            let offer = Offer::Words(vec![(word.to_owned(), (*does).to_owned())]);
            add(&mut offers, "", offer);
            if takes == "PATH" {
                add(&mut offers, word, Offer::Files);
            }
        }
    }
    offers
}

/// The options that take a value, as `--socket PATH`, which are passed
/// over with it before what follows is looked up.
fn taking(about: &About) -> Vec<&'static str> {
    let options = about.options.iter().map(|(said, _)| forms(said));
    let taking = options.filter(|(_, takes)| !takes.is_empty());
    taking.flat_map(|(forms, _)| forms).collect()
}

/// The forms of an option as it is said, as `-n` and `--name` of `-n,
/// --name NAME`, and what each takes after it: `NAME`, or nothing.
fn forms(said: &'static str) -> (Vec<&'static str>, &'static str) {
    let taking = said
        .rsplit_once(' ')
        .filter(|(_, takes)| !takes.starts_with('-'));
    let (forms, takes) = taking.unwrap_or((said, ""));
    (forms.split(", ").collect(), takes)
}

/// `offer` added to what is offered after `after`: words to the words
/// there, or in place of what is there otherwise.
fn add(offers: &mut Offers, after: &str, offer: Offer) {
    let Some((_, there)) = offers.iter_mut().find(|(there, _)| there == after) else {
        offers.push((after.to_owned(), offer));
        return;
    };
    match (there, offer) {
        (Offer::Words(words), Offer::Words(more)) => {
            for (word, what) in more {
                if !words.iter().any(|(there, _)| *there == word) {
                    words.push((word, what));
                }
            }
        }
        (there, offer) => *there = offer,
    }
}

/// Whether `word` is read by every shell as itself, wherever it is put.
fn plain(word: &str) -> bool {
    !word.is_empty()
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '+' | '-'))
}

/// `text` in single quotes, as bash and zsh read it.
fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// `text` in single quotes, as fish reads it.
fn fish_quoted(text: &str) -> String {
    format!("'{}'", text.replace('\\', r"\\").replace('\'', r"\'"))
}

/// What is said of a word, on one line.
fn line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The line every script begins with, after any its shell needs first.
fn made(name: &str, shell: &str) -> String {
    format!(
        "# Completion of {name} on Tab in {shell}, made by omorfos's tests from what it says \
         of itself:\n# not to be changed by hand.\n"
    )
}

/// The script for bash, as bash-completion loads it by the program's name.
fn bash(name: &str, taking: &[&str], offers: &Offers) -> String {
    let function = format!("_{}", name.replace('-', "_"));
    let mut script = made(name, "bash");
    let _ = write!(
        script,
        "{function}() {{\n    \
         local current=${{COMP_WORDS[COMP_CWORD]}}\n    \
         local -a typed=(\"${{COMP_WORDS[@]:1:COMP_CWORD-1}}\")\n    \
         while (( ${{#typed[@]}} > 1 )); do\n        \
         case ${{typed[0]}} in\n"
    );
    for option in taking {
        let _ = writeln!(
            script,
            "            {}) typed=(\"${{typed[@]:2}}\") ;;",
            quoted(option)
        );
    }
    script.push_str(
        "            *) break ;;\n        esac\n    done\n    \
         local IFS=' '\n    case \"${typed[*]}\" in\n",
    );
    for (after, offer) in offers {
        // Files are named as files are, a directory with a slash after.
        let (named, found) = match offer {
            Offer::Words(words) => {
                let words: Vec<&str> = words.iter().map(|(word, _)| word.as_str()).collect();
                let words = quoted(&words.join(" "));
                ("", format!("compgen -W {words} -- \"$current\""))
            }
            Offer::Files => (
                "compopt -o filenames; ",
                "compgen -f -- \"$current\"".to_owned(),
            ),
            Offer::Programs => ("", "compgen -c -- \"$current\"".to_owned()),
        };
        let _ = writeln!(
            script,
            "        {}) {named}mapfile -t COMPREPLY < <({found}) ;;",
            quoted(after)
        );
    }
    let _ = write!(
        script,
        "        *) COMPREPLY=() ;;\n    esac\n}}\ncomplete -F {function} {name}\n"
    );
    script
}

/// The script for zsh, a function's body as `compinit` loads it from the
/// file named after the program with `_` before it.
fn zsh(name: &str, taking: &[&str], offers: &Offers) -> String {
    let mut script = format!("#compdef {name}\n");
    script.push_str(&made(name, "zsh"));
    script.push_str(
        "local -a typed offered\n\
         typed=(\"${(@)words[2,CURRENT-1]}\")\n\
         while (( $#typed > 1 )); do\n    \
         case $typed[1] in\n",
    );
    for option in taking {
        let _ = writeln!(
            script,
            "        ({}) typed=(\"${{(@)typed[3,-1]}}\") ;;",
            quoted(option)
        );
    }
    script.push_str(
        "        (*) break ;;\n    esac\ndone\n\
         case \"${(j: :)typed}\" in\n",
    );
    for (after, offer) in offers {
        let found = match offer {
            Offer::Words(words) => {
                let words = words.iter().map(|(word, what)| {
                    let what = line(what);
                    let said = if what.is_empty() {
                        word.clone()
                    } else {
                        format!("{word}:{what}")
                    };
                    quoted(&said)
                });
                format!("offered=({})", words.collect::<Vec<_>>().join(" "))
            }
            Offer::Files => "_files; return".to_owned(),
            Offer::Programs => "_command_names -e; return".to_owned(),
        };
        let _ = writeln!(script, "    ({}) {found} ;;", quoted(after));
    }
    let _ = write!(
        script,
        "    (*) return 1 ;;\nesac\n_describe -t words {} offered\n",
        quoted(name)
    );
    script
}

/// The script for fish, as it loads it by the program's name.
fn fish(name: &str, taking: &[&str], offers: &Offers) -> String {
    let function = format!("__{}_complete", name.replace('-', "_"));
    let mut script = made(name, "fish");
    let taking: Vec<String> = taking.iter().map(|option| fish_quoted(option)).collect();
    let _ = write!(
        script,
        "function {function}\n    \
         set -l typed (commandline -opc)[2..-1]\n    \
         while test (count $typed) -gt 1; and contains -- $typed[1] {}\n        \
         set typed $typed[3..-1]\n    \
         end\n    \
         set -l joined (string join ' ' -- $typed)\n    \
         switch \"$joined\"\n",
        taking.join(" ")
    );
    for (after, offer) in offers {
        let found = match offer {
            Offer::Words(words) => {
                let words = words.iter().map(|(word, what)| {
                    format!("{} {}", fish_quoted(word), fish_quoted(&line(what)))
                });
                let words: Vec<String> = words.collect();
                format!("printf '%s\\t%s\\n' {}", words.join(" "))
            }
            Offer::Files => "__fish_complete_path (commandline -ct)".to_owned(),
            Offer::Programs => "__fish_complete_command (commandline -ct)".to_owned(),
        };
        let _ = write!(
            script,
            "        case {}\n            {found}\n",
            fish_quoted(after)
        );
    }
    let _ = write!(
        script,
        "    end\nend\ncomplete -c {name} -f -a '({function})'\n"
    );
    script
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    use super::*;

    /// A program with a command of a word, a command of two words that
    /// shares its first with one of a word and something typed, a command
    /// with an option of its own, and options of which one takes a path and
    /// one a name; what is said of them has what a shell gives a meaning
    /// to.
    const TOOL: About = About {
        name: "omorfos-tool",
        what: "A tool.",
        usage: " [--to PATH] [-n NAME] <COMMAND>",
        commands: &[
            ("go", "Go, as `there` says; it's quick"),
            ("set KEY VALUE", "Set $KEY: to \\ VALUE"),
            ("set reset", "Reset it"),
            ("pick [--all] [NAME]...", "Pick some"),
            ("keep --long", "Keep it long"),
            ("run PROGRAM", "Run a program"),
            ("ID", "Nothing to offer"),
        ],
        options: &[("--to PATH", "Where to"), ("-n, --name NAME", "A name")],
        examples: &[],
        notes: "",
        version: "1.0.0",
    };

    fn words(words: &[(&str, &str)]) -> Offer {
        let words = words
            .iter()
            .map(|(word, what)| ((*word).to_owned(), (*what).to_owned()));
        Offer::Words(words.collect())
    }

    /// The three scripts for [`TOOL`], with keys to set, a value of one
    /// of them, `reset` told again, and programs to run.
    fn made() -> [(String, String); 3] {
        let known = vec![
            (
                "set".to_owned(),
                words(&[("alpha.on", "On"), ("reset", "Again")]),
            ),
            (
                "set alpha.on".to_owned(),
                words(&[("true", ""), ("false", "")]),
            ),
            ("run".to_owned(), Offer::Programs),
        ];
        scripts(&TOOL, known).unwrap()
    }

    /// The script for `shell` among `made`, written in `directory`.
    fn written(directory: &Path, shell: &str) -> String {
        let made = made();
        let (path, script) = made
            .iter()
            .find(|(path, _)| path.starts_with(shell))
            .unwrap();
        let file = directory.join(path.replace('/', "-"));
        fs::write(&file, script).unwrap();
        file.to_str().unwrap().to_owned()
    }

    /// What `shell` offers with `line` typed, each a line, from `script`
    /// run with `program`, which is given the script's path and the line.
    fn offered(shell: &str, arguments: &[&str], script: &str, line: &str) -> Vec<String> {
        let output = Command::new(shell)
            .args(arguments)
            .args(["omorfos-tool", script, line])
            .output()
            .unwrap();
        // Where nothing is offered, zsh's completion fails, as it is to.
        let err = String::from_utf8_lossy(&output.stderr);
        assert!(err.is_empty(), "{shell} with `{line}`: {err}");
        let out = String::from_utf8(output.stdout).unwrap();
        out.lines().map(str::to_owned).collect()
    }

    /// What bash offers, with `compopt`, which works only while bash itself
    /// completes, said as a line of its own.
    fn bash_offers(script: &str, line: &str) -> Vec<String> {
        let run = r#"
            compopt() { printf 'compopt %s\n' "$*"; }
            source "$1"
            read -ra COMP_WORDS <<< "omorfos-tool $2"
            [[ $2 == *' ' || -z $2 ]] && COMP_WORDS+=('')
            COMP_CWORD=$(( ${#COMP_WORDS[@]} - 1 ))
            _omorfos_tool
            (( ${#COMPREPLY[@]} == 0 )) || printf '%s\n' "${COMPREPLY[@]}"
        "#;
        offered("bash", &["--norc", "--noprofile", "-c", run], script, line)
    }

    /// What zsh offers: each word with what is said of it, as `_describe`
    /// is given them, and `_files` and `_command_names` by name.
    fn zsh_offers(script: &str, line: &str) -> Vec<String> {
        let run = r#"
            words=(omorfos-tool ${=2})
            [[ $2 == *' ' || -z $2 ]] && words+=('')
            CURRENT=$#words
            _describe() { print -rl -- "${(@P)${@[-1]}}" }
            _files() { print FILES }
            _command_names() { print PROGRAMS $@ }
            source "$1"
        "#;
        offered("zsh", &["-f", "-c", run], script, line)
    }

    /// What fish offers, as it completes a line itself.
    fn fish_offers(script: &str, line: &str) -> Vec<String> {
        // What follows `-c` is all $argv, the name the others take as $0 first.
        let run = "source $argv[2]; complete -C \"omorfos-tool $argv[3]\"";
        offered("fish", &["--no-config", "-c", run], script, line)
    }

    #[test]
    fn each_script_is_kept_where_its_shell_looks_for_it_by_the_programs_name() {
        let paths = made().map(|(path, _)| path);
        assert_eq!(
            paths,
            [
                "bash/omorfos-tool",
                "zsh/_omorfos-tool",
                "fish/omorfos-tool.fish"
            ]
        );
        for (_, script) in made() {
            assert!(script.contains("made by omorfos's tests"), "{script}");
        }
        assert!(made()[1].1.starts_with("#compdef omorfos-tool\n"));
    }

    #[test]
    fn what_is_known_of_the_words_after_an_option_takes_the_place_of_files() {
        let directory = tempfile::TempDir::new().unwrap();
        let known = vec![("--to".to_owned(), words(&[("here", "")]))];
        let made = scripts(&TOOL, known).unwrap();
        let script = directory.path().join("bash");
        fs::write(&script, &made[0].1).unwrap();
        assert_eq!(bash_offers(script.to_str().unwrap(), "--to "), ["here"]);
    }

    #[test]
    fn a_word_a_shell_would_read_as_more_than_itself_is_refused() {
        for word in ["two words", "$HOME", "it's", "a:b", "*"] {
            let known = vec![("go".to_owned(), words(&[(word, "")]))];
            let refused = scripts(&TOOL, known).unwrap_err();
            assert_eq!(refused, format!("`{word}` is not to be offered as it is"));
        }
        let typed = vec![("go $HOME".to_owned(), Offer::Files)];
        assert!(scripts(&TOOL, typed).is_err());
        let odd = About {
            options: &[("--to=X Y", "Odd")],
            ..TOOL
        };
        assert_eq!(
            scripts(&odd, Vec::new()).unwrap_err(),
            "`--to=X` is not to be offered as it is"
        );
    }

    #[test]
    fn bash_offers_the_commands_and_options_and_what_follows_each() {
        let directory = tempfile::TempDir::new().unwrap();
        let script = written(directory.path(), "bash");
        let offers = |line: &str| bash_offers(&script, line);
        assert_eq!(
            offers(""),
            [
                "go",
                "set",
                "pick",
                "keep",
                "run",
                "--to",
                "-n",
                "--name",
                "-h",
                "--help",
                "-V",
                "--version"
            ]
        );
        assert_eq!(offers("s"), ["set"]);
        assert_eq!(offers("set "), ["reset", "alpha.on"]);
        assert_eq!(offers("set alpha.on "), ["true", "false"]);
        assert_eq!(offers("set alpha.on true "), Vec::<String>::new());
        assert_eq!(offers("pick "), ["--all"]);
        // An option written as a word of the command is typed as one.
        assert_eq!(offers("keep "), ["--long"]);
        assert_eq!(offers("go "), Vec::<String>::new());
        // Options that take something are passed over with it.
        assert_eq!(offers("--to /tmp -n me set alpha.on f"), ["false"]);
        assert_eq!(offers("--name me s"), ["set"]);
        // Files after an option that takes a path, named as files.
        fs::write(directory.path().join("kept"), "").unwrap();
        let file = format!("{}/ke", directory.path().display());
        let kept = format!("{}/kept", directory.path().display());
        assert_eq!(
            offers(&format!("--to {file}")),
            ["compopt -o filenames", &kept]
        );
        // Programs where one is to be run.
        assert!(offers("run bas").contains(&"bash".to_owned()));
    }

    #[test]
    fn zsh_offers_each_word_with_what_it_is() {
        let directory = tempfile::TempDir::new().unwrap();
        let script = written(directory.path(), "zsh");
        let offers = |line: &str| zsh_offers(&script, line);
        let first = offers("");
        assert_eq!(first[0], "go:Go, as `there` says; it's quick");
        assert_eq!(first[1], "set:Set $KEY: to \\ VALUE");
        assert_eq!(first[5], "--to:Where to");
        assert_eq!(offers("set "), ["reset:Reset it", "alpha.on:On"]);
        assert_eq!(offers("set alpha.on "), ["true", "false"]);
        assert_eq!(offers("--to /tmp -n me set alpha.on "), ["true", "false"]);
        assert_eq!(offers("--to "), ["FILES"]);
        assert_eq!(offers("run "), ["PROGRAMS -e"]);
        assert_eq!(offers("go "), Vec::<String>::new());
    }

    #[test]
    fn fish_offers_each_word_with_what_it_is_and_completes_files_and_programs() {
        let directory = tempfile::TempDir::new().unwrap();
        let script = written(directory.path(), "fish");
        let offers = |line: &str| fish_offers(&script, line);
        let first = offers("");
        let go = "go\tGo, as `there` says; it's quick".to_owned();
        assert!(first.contains(&go), "{first:?}");
        assert_eq!(offers("s"), ["set\tSet $KEY: to \\ VALUE"]);
        assert_eq!(offers("set "), ["alpha.on\tOn", "reset\tReset it"]);
        assert_eq!(offers("set alpha.on t"), ["true"]);
        assert_eq!(offers("--to /tmp -n me set alpha.on f"), ["false"]);
        assert_eq!(offers("go "), Vec::<String>::new());
        fs::write(directory.path().join("kept"), "").unwrap();
        let file = format!("{}/ke", directory.path().display());
        let kept = format!("{}/kept", directory.path().display());
        assert_eq!(offers(&format!("--to {file}")), [kept]);
        assert!(
            offers("run bas")
                .iter()
                .any(|line| line.starts_with("bash"))
        );
    }
}
