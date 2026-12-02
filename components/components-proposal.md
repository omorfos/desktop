# Proposed: docs/COMPONENTS.md

*(Drafted in the existing docs' voice, so it can be dropped into the repository as-is. Sections marked → AMEND point to changes in existing files rather than new content.)*

---

## Why this file

DESIGN.md says what a part is drawn with — colour, type, radius, spacing, shadow. It does not say how a part *behaves*: what a search field does when it is approached, what a sidebar does when it folds, what red means before it is pressed. Every pattern named here has been drawn once, argued over, and agreed; this file records the agreement, so that the next part drawn repeats it instead of inventing beside it.

The order of authority is: DESIGN.md for how a thing looks, BRAND.md for what colour is allowed to say, ACCESSIBILITY.md for what a thing owes its user, and this file for how the household's parts behave. Where this file and DESIGN.md disagree, DESIGN.md wins, and this file is wrong until mended.

---

## 1. The one accent, and what each colour is allowed to say

- **The accent means: this has attention.** It is the focus ring, the selected row's marker, the armed state of a dangerous button, the focused window's dock indicator, the caret of a field being typed into. Nowhere else.
- **Presence is neutral.** A running program, a merely-visible item, a container that holds things — these are drawn in `--text-faint` or `--border-strong`, never in the accent. The eye should find the accent because it is rare.
- **Danger means: this destroys.** Red appears only on close-of-window, end-of-task, power, and discarding work. It is earned by consequence, not by importance.
- **Warning and success appear only with words or figures beside them.** A battery at 21% shows its warning tint *and* the number 21. Colour is never the only sign (ACCESSIBILITY.md says this; here is how it is done).
- **The five-colour spectrum belongs to the logo, the wallpapers and the lock screen only.** Not to interface chrome, not to charts, not "just this once" because the graph looked dull.

→ AMEND (DESIGN.md, accent section): add one line — *"The accent is also the colour of the armed state and of the caret; a selection is marked by the accent, never by a second hue."*

---

## 2. Icons

- **The library is Lucide.** No other outline set, no emoji, no bespoke glyphs where a Lucide sign exists.
- Drawn at `stroke-width: 2`, round caps and joins, `stroke: currentColor`, `fill: none` — so that state changes ride the text colour and cost nothing.
- **The sizing ladder**, the only sizes an interface icon takes:

| Size | Used for |
|---|---|
| 13 | Inside a field: the search glass |
| 14 | Titlebar and toolbar buttons |
| 15 | Sidebar entries |
| 16 | Standalone: rows, the close button of a card, list signs |
| 34 | The sign of a tile in a file grid (scales with the tile) |

- Modifiers on keys follow `appearance.key_names`: words at rest, glyphs only when the user chooses them.

→ AMEND (DESIGN.md): add this table beside the type and spacing tables.

---

## 3. Motion

Everything is timed from two curves and three durations, so that motion is felt as one manner and not many manners:

| Token | Curve | Duration | Used for |
|---|---|---|---|
| arrive | `cubic-bezier(.2, .8, .3, 1)` | 140 ms | Windows, menus, cards coming in |
| settle | `cubic-bezier(.2, .8, .3, 1)` | 200 ms | A field growing to width, a sidebar folding |
| leave | ease-out | 110 ms | Anything going away — quicker than it came |

A thing that can be animated in must be able to animate out. `appearance.reduce_motion` turns all of it into a fade of 100 ms, which is not the same as nothing: a thing that appears with no transition at all is felt as a flicker.

---

## 4. The anatomy of an application window

A window of the desktop has the same bones, whatever it is:

1. **Titlebar (48):** window buttons at the left, `--surface-dim` without focus; the program's title; then, in the middle or reaching from the middle, the program's own search field (§5); app-owned controls at the right, each a button of 30 by 30 with a sign of 14.
2. **A sidebar (180–200), collapsible.** Places, sections, views — whatever the program divides itself into. Entries are rows of 15-sign-plus-word; the chosen entry carries the wash, not a fill. The fold control sits at the top of the *content*, not the sidebar, so it is still there when the sidebar is gone. Folding animates the column to nothing over `settle`, and never removes the control that folded it.
3. **A body** on level 1 of elevation's rules, padded `room`, rows separated by `--border-faint`.
4. **A footer** where the program acts: hints at the left in caption, buttons at the right — the quiet one ghost, the loud one in its consequence's colour. A status bar, where there is one, states figures in mono and tabular, aligned right.

Nothing in the titlebar competes for the same seat twice. The titlebar never grows a second row; if there is not room, there are too many controls, and a control belongs in the sidebar or the body instead.

---

## 5. The search field, as a household pattern

Called the **ghost search**. It is drawn the same in every program that has one:

- **At rest:** no box, no ground, no edge. A faint glass at 13 and a caption of what it finds, in `--text-faint`. It is found by position, not by border.
- **On approach (hover):** a wash of `--chip-bg` under the whole field. Nothing else moves.
- **On engagement (focus):** the field grows to its working width over `settle`, the wash stays, and an edge of the accent draws round it — the accent saying *this has attention* — and the caret shows.
- **The placeholder stays** at rest, on approach, and while focused. It leaves only when the first character arrives, and returns the moment the field empties. A hint that vanishes when it is needed is worse than no hint.
- **The Esc contract:** Esc while a search has focus empties it first; a second Esc, or Esc when it is empty, gives the key back to the window (closing or clearing as the window arranges).
- Results replace the body, say how many were found, and each result shows where it was found when that is not obvious. Clearing the query puts back exactly what was there — the view behind a search is never lost.

---

## 6. Lists, rows and grids

- A row is hovered into a wash; a row is chosen with the wash and a hairline of `--edge`; neither uses a fill of the accent. The accent in a list is spent on the one marker (a rail, a tick, a caret), not smeared over the whole row.
- Figures in a list — sizes, percentages, pids, dates — are JetBrains Mono, tabular, right-aligned. Labels are left-aligned. They meet in the middle and never fight.
- A grid of tiles sizes its tiles by one variable (`--tile`), and a program that offers sizes exposes one slider, not three fields. Empty is stated — "Nothing matches." — never blank.
- A chooser of views is a **menu**, not a row of buttons: a level-2 float, its entries 32 tall, the present choice ticked in the accent, groups labelled in caption caps. It opens under the button that summoned it and closes on a click abroad or a second press of the same button.

---

## 7. Cards

A card is the same in every place a card is used — dialogs, wizards, floating panels — three zones, and never a monolith:

- **Header:** signs and titles at the strength level; the card's close button at the corner the setting says (`appearance.close_side`: left is omorfos's own, right is the familiar). The close button: a target of 24 by 24, a sign of 16, invisible ground at rest with the sign in `--text-faint`, a wash and full text on approach, the accent ring when the keyboard is on it. Danger on approach is an option for cards whose dismissal loses work, not the default.
- **Body:** sections under captions in caps; rows separated by `--edge-faint`; anything long enough to scroll (licences, logs) scrolls inside a panel of its own rather than stretching the card.
- **Footer:** the dismissal hint ("Escape, or a click outside, puts it away") at the left in `--text-faint`; the actions at the right. The footer is identical in every card, so that the hand learns it once.

---

## 8. The dock's grammar of running

One dot per running program, and the dot says only where attention is wanted:

- **Neutral** (`--border-strong`): running, quietly.
- **Accent, stretched to a dash:** this is the window with focus.
- **Hollow ring in the accent:** running but hidden; the accent asks for attention, the ring says nothing is showing.

Minimised programs are not dimmed — the ring carries the meaning alone. Helper programs (clients, daemons, `-server`s of a suite) may live in the launcher but do not earn a dock seat.

---

## 9. The protocol of the destructive action

Anything that ends work — closing a window on unsaved text, ending a task, powering off — is:

1. **Stated, not styled only:** the button's own words change to name the consequence ("End firefox-esr?").
2. **Armed, not instant:** the second press means it. Four seconds of doing nothing disarms it, back to the quiet colour and the quiet words.
3. **Named in the hint**, in the footer, in one sentence, without shouting.

A confirmation dialog is for consequence the button cannot name; the arm-in-place is for everything else.

---

## 10. Keyboard and Esc, as one law

- Everything clickable is reachable and operable by keys, and shows it: the focus ring is the accent, at 2 px, wherever the keyboard lands — not only under high contrast. (→ AMEND, ACCESSIBILITY.md: promote the accent focus ring from a high-contrast promise to the default of the desktop's own parts; what is under 3 to 1 is advised against, as the accent rules already say.)
- Esc is owed the same meaning everywhere: *undo the latest thing*. A menu first, then a search's text, then the search's focus, then the window. A part that takes focus must be able to give it back by Esc alone.
- What a screen reader would hear is written next to what a designer would see: a switch announces its state, a chooser of users announces "user 1 of 2", a count of results is a sentence, not a number alone.

---

## 11. The checklist for the next part drawn

Before a new part is declared finished, it answers:

1. Only tokens were used; no colour invented inside a component.
2. The accent appears only where attention is meant.
3. It can be driven with the keyboard alone, and Esc can undo it.
4. It has been seen with `reduce_motion` and `reduce_transparency` both on.
5. It has been seen in the light scheme, on cream, not only on navy.
6. Its emptiness, its failure and its overflow each have words.
7. Nothing in it is decoration only.

*(Nothing here overrides DESIGN.md's law — if an effect makes a thing harder to read, slower or less safe, the effect goes, whatever this file says.)*

---

# Suggested amendments, one place each

| Doc | Change |
|---|---|
| `docs/DESIGN.md` | Add the icon sizing table (§2) and the motion tokens (§3) beside the existing tables; add the armed-state line to the accent section (§1). |
| `docs/DESIGN.md` | Titlebar section: name the centre seat as the search field's seat, so programs claim it the same way. |
| `docs/ACCESSIBILITY.md` | Move the accent focus ring from "comes with high contrast" to "default for the desktop's own parts" (§10). |
| `docs/COMPONENTS.md` *(new)* | Everything above. |

**Explicitly *not* documented here, on purpose:** pixel values from any one mock (mocks are proofs, not law — the token tables govern); the greeter's layout (it will change as the screen-reader work lands, and COMPONENTS.md's rules are enough to draw it again); launcher scoring weights (an algorithm belongs in the code and its ADR, not the design docs).