### The launcher's words, in English, which every other language falls back
### on a message at a time (ADR 79).

# Under the text field, when no program matches what is typed. $typed is
# what is typed.
nothing-matches = Nothing matches “{ $typed }”

# Under the answer to a sum typed, which Enter puts on the clipboard.
enter-copies = Enter copies the answer

# Over the best match of all, alone at the top, in the launcher's mode
# that finds everything.
launcher-top-hit = Top hit

# Over the programs found after the best match of all, in the launcher's
# mode that finds everything.
launcher-programs = Programs

# In the launcher's field while nothing is typed, in the mode that finds
# everything.
launcher-search = Search

# In the launcher's field while nothing is typed, in the mode of every
# program.
launcher-search-programs = Search programs

# A mode's name in the row of modes, shown while the pointer is over the
# empty launcher: the mode that finds everything.
launcher-mode-all = All

# The mode of every program, in the row of modes.
launcher-mode-programs = Programs

## The line at the foot of the launcher, which says what the keys do to
## what is lit or typed (ADR 123). Each has the key in it, $key, drawn as
## a key, or written as its name where keys are named; put it where the
## language has it.

# Enter, on a program: starts it.
launcher-legend-open = { $key } Open
# Enter, on the answer to a sum: puts it on the clipboard.
launcher-legend-copy = { $key } Copy the answer
# The arrows: move to another program.
launcher-legend-move = { $key } Move
# Escape, with something typed: takes it away.
launcher-legend-clear = { $key } Clear
# Escape, in a mode with nothing typed: goes back to the mode that finds
# everything.
launcher-legend-all = { $key } Back to all

# At the right of the line: how many are found, $count of them.
launcher-legend-found = { $count } found
# Or, with nothing typed in the mode of every program, how many there are.
launcher-legend-programs = { $count ->
    [one] { $count } program
   *[other] { $count } programs
}

# The arrow keys, by name in that line where `appearance.key_names` is
# `words`, as the compositor names them (#272).
key-up = Up
key-down = Down
key-left = Left
key-right = Right

# While the keyboard is on the modes over the launcher: Enter goes to the
# mode it is on, and Escape goes back to what is typed.
launcher-legend-go = { $key } Go to mode
launcher-legend-back = { $key } Back
