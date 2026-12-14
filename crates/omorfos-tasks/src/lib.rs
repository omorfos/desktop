//! The task manager (ADR 137): what is running and what the machine is
//! doing, read from the kernel's own files, and ending what has to end;
//! shown in a terminal, or in a window of its own (ADR 138).
//!
//! Reading is apart from what is read. [`parse`] says what each file of
//! `/proc` and `/sys` says from its text, and cleans every word a process
//! or a device chose for itself, as its name and its command line, before
//! anything else sees it. [`Reader`] reads those files under a root it is
//! given, `/` but in the tests: the processes as a [`Reading`], the
//! system's figures as a [`System`]. [`Tasks`] and [`Gauges`] are the
//! models over successive readings of each, knowing nothing of files or of
//! the clock: the time between readings is given to them. [`Gauges`] keeps
//! the history of each figure a graph draws, in [`Ring`]s made once.
//! [`Question`] ends a process, only once it has been asked and answered
//! yes, and only the process the question named.
//!
//! What a face does that is not about how it is shown, as taking each
//! reading or holding it, asking whether a process is to be ended, and
//! saying what has just happened, is `Watch`'s, which every face wraps;
//! the readings are made on a thread of their own, which wakes a face
//! through a pipe it waits on with whatever else it waits for.
//!
//! The face in a terminal is made of plain functions over those models:
//! the keys from the bytes a terminal sends, the lines shown from the
//! face's state, and the escape sequences that write them. The face in a
//! [`window`] is a pane that knows nothing of Wayland, and a client that
//! carries its events and pictures. [`start`] chooses the face and runs
//! it.

use omorfos_ipc::help::About;

mod end;
mod face;
mod gauges;
mod keys;
mod model;
pub mod parse;
mod process;
mod read;
mod readings;
mod screen;
mod start;
mod system;
mod terminal;
#[cfg(test)]
mod testing;
mod watch;
pub mod window;

pub use end::{Answer, Ending, Question, Refused, Yes};
pub use gauges::{Busy, DiskWork, Figures, Gauges, HISTORY, History, Ring, Stall, Track};
pub use model::{Choice, Column, Order, Row, Tasks};
pub use process::{Id, Process, Reading};
pub use read::{Reader, Units};
pub use readings::{Look, Reads};
pub use start::start;
pub use system::{
    Activity, Battery, Card, Compressed, Core, DiskTimes, Fan, Faults, Files, Heat, Left, Load,
    Memory, Paging, Parts, Pressure, Pressures, Status, System, Traffic, Usage,
};

/// What `omorfos-tasks` says of itself, as its `--help` and its manual
/// page say it.
pub const ABOUT: About = About {
    name: "omorfos-tasks",
    what: "The task manager of the omorfos desktop: what is running and what the machine is \
           doing, and ending what has to end.",
    usage: " [--window]",
    commands: &[],
    options: &[(
        "--window",
        "Open its window, on the Wayland display, though started in a terminal",
    )],
    examples: &[],
    notes: "Started in a terminal, it is shown in that terminal, and needs nothing of omorfos: \
            nor a session, nor a compositor, so that it can be started on a virtual terminal \
            when the session has stopped answering. Started otherwise, as from the launcher, \
            it opens a window of its own on the Wayland display that WAYLAND_DISPLAY names; \
            with neither a terminal nor a display, it says so and exits with status 1.\n\
            \n\
            At the top it shows, quietly, a line each for the processor, memory and the share \
            of the time tasks waited, each its figure before a bar of it, which is green, then \
            yellow and red as it fills; beside them the load and the swap in use; and under \
            them a line naming what else the machine says. Tab shows all of it as one table: \
            each core, memory, swap, the share of the time tasks waited for each of what they \
            wait for, the load, and where the machine says them, each disk, each network \
            interface, the hottest sensors, the battery and the graphics card, each figure set \
            to the right in a column of figures and its graph after it, every graph from the \
            same column, where the terminal is wide enough for every name and figure whole, \
            and narrower, each part on columns of its own, a row too wide broken over lines, \
            each row keeping the most lines it has taken though its figure narrows, until the \
            terminal is made wider or narrower or Tab puts the top away; each device is given its first row before the cores more \
            than their line, and a part with fewer rows than \
            figures has them side by side, its first always, and how many more there are \
            where there is room to say so; lines part the processor, memory and what waits, \
            and the devices, where there are rows for them; and Tab again puts it away. A \
            line parts the top \
            from the rows while graphs are drawn. Under that, every process, by its number, \
            user, share of the processor, memory, name and command line, sorted again at each \
            reading, once a second. A reading of the processes held up for longer than the \
            time since the one before, as by a process stuck in the kernel, gives no process \
            its share of the processor, as the first does not.\n\
            \n\
            The arrows, or j and k, choose a process, which stays chosen as the rows move; \
            Page Up, Page Down, Home and End move further. / searches the names, command lines \
            and users as it is typed, up to 256 characters: Enter keeps the search, Escape \
            lets it go, and the process chosen before a search that found nothing is chosen \
            again. c, m, n, p \
            and u sort by the processor, memory, name, number and user, and the same key \
            again sorts the other way; t shows the kernel's threads, or hides them. Tab shows \
            the whole top, and puts it away again. g leaves \
            out every bar and graph, their figures kept, for a screen reader or a braille \
            display, and brings them back. Space holds the screen still, for the rows to be \
            read one by one: the system is read on, and nothing of it shown until Space is \
            pressed again, which shows the newest reading; the keys work meanwhile, on what is \
            held. e or \
            Delete asks whether to end the chosen process, and only y answers yes: n, Enter and \
            Escape answer no. It is asked to end with SIGTERM; one still there at the next \
            reading is offered SIGKILL, asked again, with e. The task manager's own row is not \
            ended, but said to be quit instead. Keys typed before the question is \
            shown do not answer it, and y counts only once the question has been on the \
            screen half a second with nothing typed or pasted: any key or paste sooner starts \
            the half second again, and a paste at any time does; n, Enter and Escape count at \
            once. What is pasted is not taken for keys: it is typed into a search, and does \
            nothing otherwise; but a paste that holds what a terminal ends a paste with is \
            ended there, and what follows is taken as typed, which is why y waits. A capital \
            letter does what its small one does, so that Caps Lock left on changes nothing, but \
            in a search, where it is typed as it is. q or Ctrl+C quits.\n\
            \n\
            The terminal's cursor stands at the start of the chosen row, at the question or \
            the search when one is up, and at what has just happened until the next key, as \
            the console's screen readers, as Speakup and Fenrir, follow it; and only the lines \
            that changed are written again. A question, and what has happened, are broken \
            into words over as many lines as they take, and where the terminal is too narrow \
            for every column, the user and then the number are left out, so that the name is \
            shown. Each key at the foot is in bold and cyan, and what it does plain. Colours \
            are the terminal's own, and none at all where NO_COLOR is set to anything; nothing \
            is told by colour alone.\n\
            \n\
            On the Linux console, where TERM is linux, the bars, graphs and lines are drawn in \
            ASCII, and nothing is faint, as the console draws faint text too faint to read. \
            Where the characters of the locale, as LC_ALL, LC_CTYPE or LANG say it, are not UTF-8, \
            everything is written in ASCII, the graphs among it, the degree left out, as in \
            68 C, and any other character as a question mark. Ended \
            from outside by a signal, it leaves the terminal as it held it, on a screen of its \
            own with every key given as pressed, and its cursor hidden where it was ended \
            while it drew; the reset command mends it.\n\
            \n\
            Its window is one sheet of glass with its titlebar, what is behind both blurred \
            alike and dimmer with them where another window has the keyboard, and solid in \
            the same colour where the compositor blurs nothing behind programs, as with \
            reduce_transparency. In its window, a button that folds the sidebar, the search, \
            Hold and View stand along the top; under them, at the left, a sidebar of \
            Processes and Resources, each with its sign, chooses what the window shows. The \
            sidebar folds to a strip of its signs by its button, and by itself where the window \
            is too narrow for it open, the content following as it folds and opens; folded, \
            its signs are pressed and reached by Tab as open, and each says its view's name in \
            a tooltip, once the pointer has rested on it half a second or at once where the \
            keyboard is on it, as the button says what a press on it does. Where the window is \
            too narrow for it open, its button opens it over the window, folding again as a \
            view is chosen, as Tab leaves it, at a press off it, or at Escape, which gives the \
            keyboard back. Processes shows a tile each for the \
            processor, memory, with the swap in use beside all there is of it, the busiest \
            disk and the network, each its figure in words and a small graph of the last two \
            minutes, the last tiles left out where the window is too narrow for every figure \
            whole; under \
            them, the programs the kernel has just ended for want of memory, while it does, and \
            what the machine does not say; then the processes, by their names, users, shares of \
            the processor, memory and numbers, and at the foot what has just happened and End \
            task; where the window is narrow, the user and then the number are left out. \
            Resources shows a graph of each part of the machine, each under its name and what \
            it says now, in a list the wheel scrolls, and, under More, what matters less, in \
            graphs and in words; View opens a menu in which List and Grid lay them out one to \
            a row or as many side by side as the width holds, a grid as it opens, kept while \
            the window is open; where two cannot stand side by side they are a list, and the \
            menu says so, List ticked and Grid taking nothing, saying it needs a wider window, \
            until the window is wide enough again; Show as tables puts each graph's readings as a table in its place; \
            and Every second, Every 2 seconds and Every 5 seconds choose how often the machine is \
            read, every second as it opens, the second time a quarter of a second after the \
            first, kept while the window is open, and are all View's menu holds in Processes; \
            Enter, \
            Space or Down on View opens it, Up, Down, Home and End walk it, Enter or Space \
            choose, and Escape, or a press off it, closes it. A faint shade at \
            the top or the foot of the rows of processes, or of the graphs, says there is more \
            past it. Over a graph, the pointer points at a moment, the reading nearest it, \
            which every graph shown marks with a fine line, its head saying its figure then and \
            when that was in place of its newest, so that all can be compared and nothing \
            covers a graph, until the pointer leaves the graphs; on any graph from the \
            keyboard, Left and Right move that moment a reading at a time, Home and End go to \
            the oldest and the newest, and Escape puts it away. A moment pointed at from the \
            keyboard, or a reading chosen in a table, stays that reading as new ones arrive, \
            until it is older than the graphs show; a table left on its newest reading keeps \
            the newest. g \
            anywhere in Resources but the search does as Show as tables does. Tab goes round \
            what can be pressed as it is read: the button that folds the sidebar, the search, \
            Hold, View, the sidebar, the list and End task; or, in Resources, the same to the \
            sidebar and then each graph; and Shift+Tab back; in the sidebar, Up, Down, Home and End \
            move, and Enter or Space shows a view. \
            The window opens with the keyboard on the list. The search is ringed whenever it \
            has the keyboard; anything else, once a key has been pressed; Escape puts a \
            tooltip away first. Ctrl+Q or Ctrl+W closes the window, which is kept no smaller \
            than its views need beside the sidebar's strip. What is typed in the search, or on the \
            list, finds the processes by their names, command lines and users, and Escape lets \
            it go. On the list, the arrows, Page Up, Page Down, Home and End choose a process, \
            and Up from the first row reaches the headings, where Enter sorts by one, as a press \
            on it does; a press on a row chooses the process drawn there. While the pointer is \
            over the rows, a reading changes the figures and not the places of the rows, so \
            that nothing moves under it, a process that ends meanwhile keeping its row, marked \
            as ended, until the pointer leaves them, and up to a hundred rows kept so, past which \
            they are sorted again once. \
            Hold, or Space on the list, holds everything still, as Space does in a terminal. \
            End task, or Delete on the list, asks in the window whether the chosen process is \
            to be ended, the keyboard on Keep running: End answers only once the question has \
            been shown for half a second and the keyboard has rested on it as long, and what \
            was typed or pressed before then answers nothing, nor the click or key that wakes \
            the screens where they went off while it was asked; Escape, and Enter on Keep \
            running, answer no. End sends SIGTERM; a process still there at the next reading \
            is offered Force end, which sends SIGKILL, asked again. The window says nothing \
            to a screen reader yet; the face in a terminal is read by one.",
    version: env!("CARGO_PKG_VERSION"),
};
