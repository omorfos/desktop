//! The bar: what is on it, where, how it is drawn, and what a click on it
//! asks for.

use omorfos_config::{Color, Part, States, Theme};
use omorfos_icons::{Icons, Sign};
use omorfos_ipc::{Request, State, Window, Workspace};
use omorfos_ui::{Area, Canvas, Motion, Scale, Text, inset};
use serde_json::json;

/// What a button stands for: what a click on it comes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// A workspace of the bar's output, by its number.
    Workspace(u32),
    /// A window, by its identifier.
    Window(u64),
    /// The session being kept awake, which a click lets go.
    Awake,
    /// Which radios are off, which is only read.
    Radios,
    /// The clock, which opens the month.
    Clock,
}

/// What a click on the bar comes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Click {
    /// The compositor is asked for this.
    Ask(Request),
    /// The month is opened, hanging from the button that is here.
    Month(Area),
}

/// What the tooltip of something on the bar is to say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hint {
    /// The date, over the clock.
    Date,
    /// What a click on what says the session is kept awake does.
    Awake,
    /// The whole of a label that is cut short on the bar.
    Whole(String),
}

/// Something on the bar: a workspace, a window or the clock.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Item {
    /// The box it is drawn as, which is also where it is clicked.
    area: Area,
    label: String,
    /// Whether a bell stands before its label: a window that wants the
    /// user's attention, or a workspace with one on it (ADR 37).
    bell: bool,
    /// Whether its box is too narrow for all of its label.
    cut: bool,
    part: Part,
    /// Whether it is the workspace being shown or the window with focus.
    states: States,
    target: Target,
}

/// The bar of one output: a button for each of its workspaces, then one for
/// each window on the workspace it is showing, and at the end what says the
/// session is kept awake, while it is, and the time.
///
/// Each of these, and the bar itself, is a box as the theme describes it,
/// with its margin, border and padding.
///
/// Two bars are equal when they would be drawn alike under one theme, so a
/// bar made from news that changed nothing on it need not be drawn again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bar {
    width: u32,
    height: u32,
    items: Vec<Item>,
}

/// Lays boxes out along the inside of the bar.
struct Row<'a> {
    theme: &'a Theme,
    text: &'a mut Text,
    /// The top of the row and how tall it is.
    top: i32,
    height: u32,
}

impl Row<'_> {
    /// How wide a part's box is to hold `label`, before any limit the theme
    /// puts on it.
    fn needed(&mut self, part: Part, states: States, label: &str) -> u32 {
        let style = self.theme.style(part, states);
        let wide = self.text.measure(label, self.theme.font(part, states));
        wide.saturating_add(style.inset().across())
    }

    /// The box of a part whose margin begins at `left`, `width` wide inside
    /// its margin, and where the margin of the next one begins.
    fn place(&self, part: Part, states: States, left: i32, width: u32) -> (Area, i32) {
        let margin = self.theme.style(part, states).margin;
        let area = (
            left.saturating_add_unsigned(margin.left),
            self.top.saturating_add_unsigned(margin.top),
            width,
            self.height.saturating_sub(margin.down()),
        );
        let next = area.0.saturating_add_unsigned(width);
        (area, next.saturating_add_unsigned(margin.right))
    }
}

impl Bar {
    /// How tall a bar is under `theme`, with the room its margin keeps
    /// clear above and below it: as tall as the theme says, or as what
    /// stands on it needs where that is taller, a line of its words with
    /// its padding, border and margin in whichever of its states writes
    /// them largest, so that larger text makes the bar taller rather than
    /// being cut (ADR 136).
    #[must_use]
    pub fn thickness(theme: &Theme) -> u32 {
        let panel = theme.style(Part::Panel, States::NONE);
        let standing = [Part::Workspace, Part::Task, Part::Clock].map(|part| {
            theme.most(|states| {
                let style = theme.style(part, states);
                let line = theme.font(part, states).line();
                let around = style.inset().down().saturating_add(style.margin.down());
                line.saturating_add(around)
            })
        });
        let needed = standing.into_iter().fold(0, u32::max);
        let tall = theme.tall(Part::Panel, States::NONE, needed);
        tall.saturating_add(panel.margin.down())
    }

    /// The bar for the output called `output`, `width` units of layout
    /// wide, showing what `state` says of that output, and `time` as the
    /// time. The time is whatever is to be read there, such as `14:05`; a
    /// bar told none has no clock. `awake` is what says the session is kept
    /// awake, such as `Awake until 15:30`, and is shown as the clock is,
    /// before it; with none, nothing says so. `radios` is what says which
    /// radios are off, such as `Aeroplane mode`, before that.
    ///
    /// A workspace's button is as wide as its name needs, and the clock as
    /// wide as the time. The windows share what room is left. The theme
    /// may hold any of them to a narrowest or a widest.
    #[must_use]
    pub fn new(
        state: &State,
        output: &str,
        width: u32,
        (time, awake, radios): (&str, &str, &str),
        theme: &Theme,
        text: &mut Text,
    ) -> Self {
        let height = Self::thickness(theme);
        let panel = theme.style(Part::Panel, States::NONE);
        let inside = inset(inset((0, 0, width, height), panel.margin), panel.inset());
        let mut row = Row {
            theme,
            text,
            top: inside.1,
            height: inside.3,
        };
        let mut items = Vec::new();
        let mut left = inside.0;
        let lit = |active: bool| States::NONE.when(omorfos_config::State::Active, active);

        let workspaces = state.workspaces.iter();
        let workspaces = workspaces.filter(|workspace| workspace.output == output);
        for workspace in workspaces.clone() {
            let (part, states) = (Part::Workspace, lit(workspace.active));
            let label = workspace_label(workspace);
            // By its id, as those made for windows are each numbered 0. A
            // compositor too old to say ids says no window wants attention.
            let bell = state
                .windows
                .iter()
                .any(|window| window.attention && window.workspace_id == workspace.id);
            let rung = if bell { RUNG } else { 0 };
            let needed = row.needed(part, states, &label).saturating_add(rung);
            let wide = theme.style(part, states).fit(needed);
            let (area, next) = row.place(part, states, left, wide);
            left = next;
            items.push(Item {
                area,
                label,
                bell,
                cut: needed > wide,
                part,
                states,
                target: Target::Workspace(workspace.number),
            });
        }

        // The clock stands at the far end, what says the session is kept
        // awake before it, and the windows stop short of them.
        let mut end = inside.0.saturating_add_unsigned(inside.2);
        let mut ending = |label: &str, target| {
            (!label.is_empty()).then(|| {
                let (part, states) = (Part::Clock, States::NONE);
                let style = theme.style(part, states);
                let needed = row.needed(part, states, label);
                let wide = style.fit(needed);
                let outer = wide.saturating_add(style.margin.across());
                end = end.saturating_sub_unsigned(outer);
                let (area, _) = row.place(part, states, end, wide);
                Item {
                    area,
                    label: label.to_owned(),
                    bell: false,
                    cut: needed > wide,
                    part,
                    states,
                    target,
                }
            })
        };
        let clock = ending(time, Target::Clock);
        let awake = ending(awake, Target::Awake);
        let radios = ending(radios, Target::Radios);

        let mut workspaces = workspaces;
        let shown = workspaces.find(|workspace| workspace.active);
        let shown = shown.map(|workspace| workspace.number);
        let windows = state.windows.iter();
        let windows: Vec<&Window> = windows
            .filter(|window| window.output == output && Some(window.workspace) == shown)
            .collect();
        let count = u32::try_from(windows.len()).unwrap_or(u32::MAX);
        let room = u32::try_from(end.saturating_sub(left)).unwrap_or(0);
        let share = room.checked_div(count).unwrap_or(0);
        for window in windows {
            let (part, states) = (Part::Task, lit(window.focused));
            let style = theme.style(part, states);
            let wide = style.fit(share.saturating_sub(style.margin.across()));
            let (area, next) = row.place(part, states, left, wide);
            left = next;
            let label = window_label(window);
            let rung = if window.attention { RUNG } else { 0 };
            items.push(Item {
                area,
                cut: row.needed(part, states, &label).saturating_add(rung) > wide,
                label,
                bell: window.attention,
                part,
                states,
                target: Target::Window(window.id),
            });
        }
        items.extend(radios);
        items.extend(awake);
        items.extend(clock);

        Self {
            width,
            height,
            items,
        }
    }

    /// How tall the bar is, in units of layout, with its margin.
    #[must_use]
    pub fn height(&self) -> u32 {
        self.height
    }

    /// What a click `x` units from the bar's left edge comes to: the
    /// compositor asked to show the workspace or to bring up the window
    /// whose button is there, or the month opened under the clock. Nothing
    /// where there is no button, or one that is only read.
    #[must_use]
    pub fn click(&self, x: i32) -> Option<Click> {
        self.at(x).and_then(Self::clicked)
    }

    /// What pressing `target` comes to, as a click on it does: Enter on it
    /// with the keyboard on the bar (ADR 117).
    #[must_use]
    pub fn press(&self, target: Target) -> Option<Click> {
        self.of(target).and_then(Self::clicked)
    }

    /// What is on the bar, from its left edge to its right, which the
    /// keyboard goes through (ADR 117): what can be pressed, and what says
    /// which radios are off, for its tooltip.
    #[must_use]
    pub fn targets(&self) -> Vec<Target> {
        let mut items: Vec<&Item> = self.items.iter().collect();
        items.sort_by_key(|item| item.area.0);
        items.into_iter().map(|item| item.target).collect()
    }

    /// The bar with `ringed` drawn as the keyboard is on it, as `:focus`.
    #[must_use]
    pub fn ringed(mut self, ringed: Option<Target>) -> Self {
        let rung = self
            .items
            .iter_mut()
            .filter(|item| Some(item.target) == ringed);
        for item in rung {
            item.states = item.states.with(omorfos_config::State::Focused);
        }
        self
    }

    /// The tooltip of `target`, and where it is, as `hint` says of where
    /// the pointer is.
    #[must_use]
    pub fn hint_of(&self, target: Target) -> Option<(Area, Hint)> {
        self.of(target).and_then(Self::hinted)
    }

    /// What is `target` on the bar, if it is on it.
    fn of(&self, target: Target) -> Option<&Item> {
        self.items.iter().find(|item| item.target == target)
    }

    /// What a click on `item` comes to.
    fn clicked(item: &Item) -> Option<Click> {
        match item.target {
            // The compositor switches workspace on the screen the pointer
            // is on, which for a click on this bar is this bar's screen.
            Target::Workspace(number) => Some(Click::Ask(Request::Perform {
                action: json!({ "workspace": number }),
            })),
            Target::Window(window) => Some(Click::Ask(Request::Activate { window })),
            // Asked again, it is let go.
            Target::Awake => Some(Click::Ask(Request::Perform {
                action: json!("stay_awake"),
            })),
            Target::Clock => Some(Click::Month(item.area)),
            Target::Radios => None,
        }
    }

    /// What the tooltip of what is `x` units from the bar's left edge
    /// says, and where that is: the date over the clock, what a click does
    /// over what says the session is kept awake, and over anything whose
    /// label is cut short, all of it. Nothing over anything else.
    #[must_use]
    pub fn hint(&self, x: i32) -> Option<(Area, Hint)> {
        self.at(x).and_then(Self::hinted)
    }

    /// The tooltip of `item`, and where it is.
    fn hinted(item: &Item) -> Option<(Area, Hint)> {
        let hint = match item.target {
            Target::Clock => Some(Hint::Date),
            Target::Awake => Some(Hint::Awake),
            Target::Workspace(_) | Target::Window(_) | Target::Radios => {
                item.cut.then(|| Hint::Whole(item.label.clone()))
            }
        };
        hint.map(|hint| (item.area, hint))
    }

    /// What the item at `x` is, if there is one there that a click does
    /// something with: not one that is only read.
    #[must_use]
    pub fn target_at(&self, x: i32) -> Option<Target> {
        let item = self.at(x).filter(|item| item.target != Target::Radios);
        item.map(|item| item.target)
    }

    /// What is `x` units from the bar's left edge, if anything is.
    fn at(&self, x: i32) -> Option<&Item> {
        let mut items = self.items.iter();
        items.find(|item| {
            let (left, _, width, _) = item.area;
            let along = u32::try_from(x.saturating_sub(left)).ok();
            along.is_some_and(|along| along < width)
        })
    }

    /// Where the clock is on the bar, if it is on it.
    #[must_use]
    pub fn clock(&self) -> Option<Area> {
        let mut items = self.items.iter();
        let clock = items.find(|item| item.target == Target::Clock);
        clock.map(|item| item.area)
    }

    /// Draws the bar, with `scale` pixels to a unit of layout. A button
    /// whose workspace has just been shown or whose window has just been
    /// given focus, or has just stopped being, is as far on its way to its
    /// new colours as `motion` has it.
    #[must_use]
    pub fn paint(
        &self,
        (text, icons): (&mut Text, &mut Icons),
        theme: &Theme,
        scale: Scale,
        motion: &mut Motion,
    ) -> Canvas {
        let panel = theme.style(Part::Panel, States::NONE);
        let mut canvas = Canvas::scaled(self.width, self.height, scale);
        let whole = (0, 0, self.width, self.height);
        canvas.draw_box(inset(whole, panel.margin), &panel);
        for item in &self.items {
            let key = match item.target {
                Target::Workspace(number) => u64::from(number),
                Target::Window(id) => id,
                Target::Clock => 0,
                Target::Awake => 1,
                Target::Radios => 2,
            };
            let style = motion.style(theme, item.part, key, item.states);
            canvas.draw_box(item.area, &style);
            let label = inset(item.area, style.inset());
            let label = if item.bell {
                rung(&mut canvas, icons, label, style.color, scale)
            } else {
                label
            };
            let font = theme.font(item.part, item.states);
            text.draw(&mut canvas, &item.label, label, style.color, font);
        }
        canvas
    }
}

/// How large a bell is, in units of layout, as a sign is drawn (DESIGN.md).
const BELL: u32 = 16;
/// How far a bell stands from the label after it.
const BELL_APART: u32 = 6;
/// The room a bell takes before a label.
const RUNG: u32 = BELL + BELL_APART;

/// Draws a bell at the start of `room`, upright in the middle of it, in
/// `ink`, and gives the room left after it for the label. Where there is
/// no room for it, none, so that it never reaches into the next button.
fn rung(canvas: &mut Canvas, icons: &mut Icons, room: Area, ink: Color, scale: Scale) -> Area {
    let (left, top, wide, tall) = room;
    if wide < RUNG {
        return room;
    }
    let down = top.saturating_add_unsigned(tall.saturating_sub(BELL) / 2);
    let pixels = scale.pixels(BELL.cast_signed()).unsigned_abs();
    let drawn = icons.sign(Sign::Bell, pixels, ink).into_iter();
    drawn.for_each(|image| canvas.draw_image((left, down, BELL, BELL), image));
    (left.saturating_add_unsigned(RUNG), top, wide - RUNG, tall)
}

/// What a workspace's button says: its name, or its number if it has none.
fn workspace_label(workspace: &Workspace) -> String {
    if workspace.name.is_empty() {
        workspace.number.to_string()
    } else {
        workspace.name.clone()
    }
}

/// What a window's button says: its title, or the application's name while
/// it has none, in brackets while the window is minimized.
fn window_label(window: &Window) -> String {
    let name = if window.title.is_empty() {
        &window.app_id
    } else {
        &window.title
    };
    if window.minimized {
        format!("({name})")
    } else {
        name.clone()
    }
}

#[cfg(test)]
mod tests {
    use omorfos_config::Color;

    /// The room the default theme leaves either side of a label.
    const PADDING: u32 = 12;
    /// The widest the default theme makes a window's button.
    const WIDEST_TASK: u32 = 240;

    const ACTIVE: omorfos_config::State = omorfos_config::State::Active;

    /// How thick the default theme makes the line under a lit button.
    const LINE: u32 = 2;

    use super::*;

    /// The colours of a bar, by what the built-in theme uses them for.
    struct Palette {
        accent: Color,
        /// Where nothing is.
        plain: Color,
        /// Behind what is shown or has focus.
        lit: Color,
    }

    fn palette(theme: &Theme) -> Palette {
        let active = States::NONE.with(omorfos_config::State::Active);
        Palette {
            accent: theme.style(Part::Workspace, active).border.bottom.color,
            plain: theme.style(Part::Panel, States::NONE).background,
            lit: theme.style(Part::Workspace, active).background,
        }
    }

    const WIDTH: u32 = 800;

    fn workspace(output: &str, number: u32, name: &str, active: bool) -> Workspace {
        Workspace {
            output: output.to_owned(),
            number,
            name: name.to_owned(),
            active,
            id: 0,
            kept: true,
            windows: Vec::new(),
            room: false,
        }
    }

    fn window(output: &str, workspace: u32, id: u64, title: &str) -> Window {
        Window {
            id,
            app_id: "app".to_owned(),
            title: title.to_owned(),
            output: output.to_owned(),
            workspace,
            workspace_id: 0,
            focused: false,
            shown: true,
            minimized: false,
            attention: false,
            standing: omorfos_ipc::Standing::default(),
            handle: String::new(),
        }
    }

    /// Two screens: the first shows its second workspace, which has two
    /// windows on it, the second of them focused.
    fn state() -> State {
        let mut state = State {
            workspaces: vec![
                workspace("left", 1, "web", false),
                workspace("left", 2, "code", true),
                workspace("right", 1, "web", true),
                workspace("right", 2, "code", false),
            ],
            windows: vec![
                window("left", 1, 1, "elsewhere"),
                window("left", 2, 2, "editor"),
                Window {
                    focused: true,
                    ..window("left", 2, 3, "terminal")
                },
                window("right", 1, 4, "player"),
            ],
            problems: Vec::new(),
            advice: Vec::new(),
            events: Vec::new(),
            screens: Vec::new(),
            locked: false,
            veiled: false,
            awake: None,
            radios: Vec::new(),
            capturing: Vec::new(),
            left_out: 0,
        };
        // Each workspace known by an id, and each window by its own's.
        for (id, workspace) in (1..).zip(&mut state.workspaces) {
            workspace.id = id;
        }
        for window in &mut state.windows {
            let on = |workspace: &&Workspace| {
                workspace.output == window.output && workspace.number == window.workspace
            };
            let found = state.workspaces.iter().find(on);
            window.workspace_id = found.map_or(0, |workspace| workspace.id);
        }
        state
    }

    fn bar(state: &State, output: &str) -> Bar {
        timed(state, output, "")
    }

    fn timed(state: &State, output: &str, time: &str) -> Bar {
        let theme = Theme::default();
        Bar::new(
            state,
            output,
            WIDTH,
            (time, "", ""),
            &theme,
            &mut Text::new(),
        )
    }

    fn workspace_request(number: u32) -> Request {
        Request::Perform {
            action: json!({ "workspace": number }),
        }
    }

    /// What a click `x` along `bar` asks of the compositor, if anything.
    fn asked(bar: &Bar, x: i32) -> Option<Request> {
        match bar.click(x) {
            Some(Click::Ask(request)) => Some(request),
            _ => None,
        }
    }

    /// What the tooltip `x` along `bar` says, without where it is.
    fn hinted(bar: &Bar, x: i32) -> Option<Hint> {
        bar.hint(x).map(|(_, hint)| hint)
    }

    #[test]
    fn the_clock_tells_the_date_awake_what_a_click_does_and_a_label_cut_short_all_of_it() {
        let long = "A title far too long for the room a window's button has on the bar";
        let mut state = state();
        state.windows[1].title = long.to_owned();
        let theme = Theme::default();
        let said = ("14:05", "Awake", "Wi-Fi off");
        let bar = Bar::new(&state, "left", WIDTH, said, &theme, &mut Text::new());
        let found = |wanted: &Hint| (0..800).find(|x| hinted(&bar, *x).as_ref() == Some(wanted));

        let clock = found(&Hint::Date).unwrap();
        let (left, _, width, _) = bar.clock().unwrap();
        assert!((left..left + width.cast_signed()).contains(&clock));
        assert_eq!(bar.hint(clock).map(|(area, _)| area), bar.clock());
        assert!(found(&Hint::Awake).is_some());
        let whole = found(&Hint::Whole(long.to_owned()));
        assert!(whole.is_some(), "the long title, whole");

        // What fits has none: the workspaces, the other window, the radios.
        let hints: Vec<Hint> = (0..800).filter_map(|x| hinted(&bar, x)).collect();
        assert!(!hints.contains(&Hint::Whole("terminal".to_owned())));
        assert!(!hints.contains(&Hint::Whole("Wi-Fi off".to_owned())));
        assert!(!hints.contains(&Hint::Whole("code".to_owned())));
        assert_eq!(hinted(&bar, 800), None, "past the bar");

        // A workspace's name, and what says the radios are off, cut short
        // by the theme too.
        let narrow = Theme::parse("panel > workspace, panel > clock { max-width: 20px; }").unwrap();
        let named = Bar::new(&state, "left", WIDTH, said, &narrow, &mut Text::new());
        let all: Vec<Hint> = (0..800).filter_map(|x| hinted(&named, x)).collect();
        assert!(all.contains(&Hint::Whole("code".to_owned())));
        assert!(all.contains(&Hint::Whole("Wi-Fi off".to_owned())));
    }

    #[test]
    fn the_keyboard_goes_through_what_can_be_pressed_left_to_right_and_rings_one() {
        let long = "A title far too long for the room a window's button has on the bar";
        let mut state = state();
        state.windows[1].title = long.to_owned();
        let theme = Theme::default();
        let said = ("14:05", "Awake", "Wi-Fi off");
        let bar = Bar::new(&state, "left", WIDTH, said, &theme, &mut Text::new());
        let targets = bar.targets();
        assert!(targets.contains(&Target::Radios), "read, for its tooltip");
        let lefts: Vec<i32> = targets
            .iter()
            .map(|target| bar.of(*target).unwrap().area.0)
            .collect();
        assert!(lefts.is_sorted(), "{lefts:?}");
        assert_eq!(targets.last(), Some(&Target::Clock));
        // Pressed, each does as a click on it does.
        for target in &targets {
            let (left, ..) = bar.of(*target).unwrap().area;
            assert_eq!(bar.press(*target), bar.click(left));
        }
        assert_eq!(bar.press(Target::Radios), None);
        assert_eq!(
            bar.hint_of(Target::Clock).map(|(_, hint)| hint),
            Some(Hint::Date)
        );
        // Ringed, it is drawn otherwise, and only it.
        let ringed = bar.clone().ringed(Some(Target::Clock));
        assert_ne!(ringed, bar);
        assert_eq!(bar.clone().ringed(None), bar);
    }

    #[test]
    fn a_click_on_the_clock_opens_the_month_under_it() {
        let theme = Theme::default();
        let times = ("14:05", "", "");
        let bar = Bar::new(&state(), "left", WIDTH, times, &theme, &mut Text::new());
        let clock = bar.items.last().unwrap().area;
        let x = clock.0 + 1;
        assert_eq!(bar.click(x), Some(Click::Month(clock)));
        assert_eq!(asked(&bar, x), None, "nothing is asked of the compositor");
        assert_eq!(bar.clock(), Some(clock), "which is where it hangs");
    }

    /// What a click asks for at each place along the bar from the left,
    /// with where each stretch begins. Stretches with no button are left
    /// out.
    fn stretches(bar: &Bar) -> Vec<(u32, Request)> {
        let mut stretches: Vec<(u32, Request)> = Vec::new();
        for x in 0..WIDTH {
            let Some(request) = asked(bar, x.cast_signed()) else {
                continue;
            };
            if stretches.last().map(|(_, last)| last) != Some(&request) {
                stretches.push((x, request));
            }
        }
        stretches
    }

    fn requests(bar: &Bar) -> Vec<Request> {
        let stretches = stretches(bar);
        stretches.into_iter().map(|(_, request)| request).collect()
    }

    /// A colour as a canvas holds it: each of red, green and blue as much
    /// of itself as the colour is there at all.
    fn argb(color: Color) -> u32 {
        let share = |channel: u8| {
            let shared = (u16::from(channel) * u16::from(color.alpha) + 127) / 255;
            u8::try_from(shared).unwrap()
        };
        let (red, green, blue) = (share(color.red), share(color.green), share(color.blue));
        u32::from_be_bytes([color.alpha, red, green, blue])
    }

    /// The number of pixels in some columns and rows that are `color`.
    fn count(
        canvas: &Canvas,
        columns: std::ops::Range<u32>,
        rows: std::ops::Range<u32>,
        color: Color,
    ) -> usize {
        rows.flat_map(|y| columns.clone().map(move |x| (x, y)))
            .filter(|(x, y)| canvas.at(*x, *y) == argb(color))
            .count()
    }

    #[test]
    fn a_bar_has_its_screens_workspaces_and_then_the_windows_on_the_one_shown() {
        assert_eq!(
            requests(&bar(&state(), "left")),
            [
                workspace_request(1),
                workspace_request(2),
                Request::Activate { window: 2 },
                Request::Activate { window: 3 },
            ]
        );
        assert_eq!(
            requests(&bar(&state(), "right")),
            [
                workspace_request(1),
                workspace_request(2),
                Request::Activate { window: 4 },
            ]
        );
    }

    /// The state, with the windows `wanting` wanting attention.
    fn wanting(wanting: &[u64]) -> State {
        let mut state = state();
        for window in &mut state.windows {
            window.attention = wanting.contains(&window.id);
        }
        state
    }

    fn painted(bar: &Bar) -> Canvas {
        let tools = (&mut Text::new(), &mut Icons::new(Vec::new()));
        bar.paint(tools, &Theme::default(), Scale::ONE, &mut Motion::new())
    }

    /// The pixels of `canvas` in `area`, row by row.
    fn within(canvas: &Canvas, (left, top, wide, tall): Area) -> Vec<u32> {
        let (left, top) = (left.unsigned_abs(), top.unsigned_abs());
        let place = (top..top + tall).flat_map(|y| (left..left + wide).map(move |x| (x, y)));
        place.map(|(x, y)| canvas.at(x, y)).collect()
    }

    #[test]
    fn a_window_that_wants_attention_has_a_bell_before_its_title_on_its_button() {
        // Its title has no ink, so that what is drawn where it begins is
        // the bell, in any font.
        let blank = |mut state: State| {
            state.windows[1].title = " ".to_owned();
            state
        };
        let plain = bar(&blank(state()), "left");
        let rung = bar(&blank(wanting(&[2])), "left");
        let (editor, terminal) = (Target::Window(2), Target::Window(3));
        let area = |bar: &Bar, target| bar.of(target).unwrap().area;
        assert_eq!(area(&rung, editor).2, area(&plain, editor).2, "as wide");
        let square = |bar: &Bar| {
            let (left, top, _, tall) = area(bar, editor);
            let start = (left + i32::try_from(PADDING).unwrap(), top, BELL, tall);
            within(&painted(bar), start)
        };
        let inked = |pixels: Vec<u32>| pixels.iter().any(|pixel| *pixel != pixels[0]);
        assert!(inked(square(&rung)), "a bell");
        assert!(!inked(square(&plain)), "nothing");
        // Another button, wherever it stands, is as it was.
        let button = |bar: &Bar, target| within(&painted(bar), area(bar, target));
        assert_eq!(button(&rung, terminal), button(&plain, terminal), "none");
    }

    #[test]
    fn a_workspace_with_a_window_that_wants_attention_has_a_bell_on_its_button() {
        // The window is on the workspace not shown, and not on the bar.
        // The workspace's name has no ink, so that what is drawn is the
        // bell, in any font.
        let blank = |mut state: State| {
            state.workspaces[0].name = " ".to_owned();
            state
        };
        let plain = bar(&blank(state()), "left");
        let rung = bar(&blank(wanting(&[1])), "left");
        let wide = |bar: &Bar, number| bar.of(Target::Workspace(number)).unwrap().area.2;
        assert_eq!(wide(&rung, 1), wide(&plain, 1) + BELL + BELL_APART);
        assert_eq!(wide(&rung, 2), wide(&plain, 2));
        assert_eq!(requests(&rung), requests(&plain));
        let square = |bar: &Bar| {
            let (left, top, _, tall) = bar.of(Target::Workspace(1)).unwrap().area;
            let start = (left + i32::try_from(PADDING).unwrap(), top, BELL, tall);
            within(&painted(bar), start)
        };
        let inked = |pixels: Vec<u32>| pixels.iter().any(|pixel| *pixel != pixels[0]);
        assert!(inked(square(&rung)), "a bell");
        assert!(!inked(square(&plain)), "nothing");
        // A window on another screen, on a workspace of the same number,
        // is not on this one's.
        let elsewhere = bar(&blank(wanting(&[4])), "left");
        assert_eq!(wide(&elsewhere, 1), wide(&plain, 1));
    }

    #[test]
    fn of_workspaces_made_for_windows_only_the_one_with_a_window_wanting_attention_has_a_bell() {
        // Each is numbered 0, and known by its id. A dialog over a tile is
        // on one, though not one of the windows it was made for.
        let made = |id: u64, windows: Vec<u64>| Workspace {
            id,
            windows,
            ..workspace("left", 0, "made", false)
        };
        let on = |id: u64, workspace_id: u64, title: &str| Window {
            workspace_id,
            ..window("left", 0, id, title)
        };
        let mut state = state();
        state
            .workspaces
            .extend([made(10, vec![10]), made(11, vec![11])]);
        state
            .windows
            .extend([on(10, 10, "film"), on(11, 11, "notes"), on(12, 10, "save?")]);
        let plain = bar(&state, "left");
        let widths = |bar: &Bar| -> Vec<u32> {
            let made = bar
                .items
                .iter()
                .filter(|item| item.target == Target::Workspace(0));
            made.map(|item| item.area.2).collect()
        };
        let plain = widths(&plain);
        let rung = |wanting: usize| {
            let mut state = state.clone();
            state.windows[wanting].attention = true;
            widths(&bar(&state, "left"))
        };
        let more = BELL + BELL_APART;
        assert_eq!(rung(4), [plain[0] + more, plain[1]], "the film's");
        assert_eq!(rung(5), [plain[0], plain[1] + more], "the notes'");
        assert_eq!(
            rung(6),
            [plain[0] + more, plain[1]],
            "the dialog over the film"
        );
    }

    #[test]
    fn a_button_too_narrow_for_a_bell_has_none_to_reach_beyond_it() {
        let mut canvas = Canvas::scaled(40, 20, Scale::ONE);
        let before = within(&canvas, (0, 0, 40, 20));
        let mut icons = Icons::new(Vec::new());
        let room = (0, 0, BELL + BELL_APART - 1, 20);
        let ink = Color::rgb(255, 255, 255);
        assert_eq!(rung(&mut canvas, &mut icons, room, ink, Scale::ONE), room);
        assert_eq!(within(&canvas, (0, 0, 40, 20)), before, "nothing drawn");
    }

    #[test]
    fn a_bar_for_a_screen_nothing_is_known_about_is_empty() {
        let bar = bar(&state(), "gone");
        assert_eq!(requests(&bar), []);
        // It is still a bar: as tall as the theme says and drawn all over.
        let theme = Theme::default();
        assert_eq!(bar.height(), theme.style(Part::Panel, States::NONE).height);
        let canvas = bar.paint(
            (&mut Text::new(), &mut Icons::new(Vec::new())),
            &theme,
            Scale::ONE,
            &mut Motion::new(),
        );
        let background = palette(&theme).plain;
        let all = usize::try_from(WIDTH * bar.height()).unwrap();
        assert_eq!(count(&canvas, 0..WIDTH, 0..bar.height(), background), all);
    }

    #[test]
    fn a_click_beside_the_buttons_asks_for_nothing() {
        let bar = bar(&state(), "left");
        assert_eq!(asked(&bar, -1), None);
        assert_eq!(asked(&bar, WIDTH.cast_signed() - 1), None, "past the last");
        assert_eq!(asked(&bar, i32::MAX), None);
    }

    #[test]
    fn a_workspace_with_a_longer_name_has_a_wider_button() {
        let mut state = state();
        state.workspaces[1].name = "a much longer name than that".to_owned();
        let stretches = stretches(&bar(&state, "left"));
        let first = stretches[1].0 - stretches[0].0;
        let second = stretches[2].0 - stretches[1].0;
        assert!(second > first * 2, "{second} against {first}");
    }

    #[test]
    fn a_workspace_without_a_name_goes_by_its_number_and_is_still_easy_to_hit() {
        let mut state = state();
        state.workspaces[0].name = String::new();
        let bar = bar(&state, "left");
        let stretches = stretches(&bar);
        assert_eq!(stretches[0], (0, workspace_request(1)));
        assert!(stretches[1].0 >= bar.height());
        assert_eq!(workspace_label(&state.workspaces[0]), "1");
        assert_eq!(workspace_label(&state.workspaces[1]), "code");
    }

    #[test]
    fn windows_share_the_room_the_workspaces_leave() {
        let mut state = state();
        let lone = bar(&state, "right");
        let lone = stretches(&lone);
        // One window does not spread over the whole bar.
        assert_eq!(lone.len(), 3);
        let end = (0..WIDTH)
            .rev()
            .find(|x| bar(&state, "right").click(x.cast_signed()).is_some());
        assert_eq!(end.unwrap() + 1 - lone[2].0, WIDEST_TASK);

        // Many windows each get less, and none is pushed off the end.
        for id in 10..40 {
            state.windows.push(window("right", 1, id, "another"));
        }
        let crowded = stretches(&bar(&state, "right"));
        assert_eq!(crowded.len(), 2 + 31);
        let widths: Vec<u32> = crowded[2..]
            .windows(2)
            .map(|pair| pair[1].0 - pair[0].0)
            .collect();
        assert!(
            widths
                .iter()
                .all(|width| *width == widths[0] && *width < WIDEST_TASK)
        );
    }

    #[test]
    fn a_bar_too_narrow_for_its_workspaces_has_no_room_for_windows() {
        let narrow = Bar::new(
            &state(),
            "left",
            10,
            ("", "", ""),
            &Theme::default(),
            &mut Text::new(),
        );
        assert_eq!(asked(&narrow, 0), Some(workspace_request(1)));
        let asked = (0..2000).filter_map(|x| asked(&narrow, x));
        assert!(
            asked
                .into_iter()
                .all(|request| request != Request::Activate { window: 2 })
        );
        // Drawing it stays within the bar.
        let canvas = narrow.paint(
            (&mut Text::new(), &mut Icons::new(Vec::new())),
            &Theme::default(),
            Scale::ONE,
            &mut Motion::new(),
        );
        assert_eq!(canvas.width(), 10);
    }

    #[test]
    fn what_is_shown_and_what_has_focus_are_lit_and_underlined() {
        let theme = Theme::default();
        let colors = palette(&theme);
        let bar = bar(&state(), "left");
        let canvas = bar.paint(
            (&mut Text::new(), &mut Icons::new(Vec::new())),
            &theme,
            Scale::ONE,
            &mut Motion::new(),
        );
        let stretches = stretches(&bar);
        let starts: Vec<u32> = stretches.iter().map(|(start, _)| *start).collect();
        let end = starts[3] + (starts[3] - starts[2]);
        let height = bar.height();
        let underline = height - LINE..height;

        // The second workspace and the second window.
        for lit in [starts[1]..starts[2], starts[3]..end] {
            let wide = usize::try_from(lit.end - lit.start).unwrap();
            assert_eq!(
                count(&canvas, lit.clone(), underline.clone(), colors.accent),
                wide * 2
            );
            assert!(count(&canvas, lit.clone(), 0..height - LINE, colors.lit) > 0);
            assert_eq!(count(&canvas, lit, 0..height, colors.plain), 0);
        }
        // The first workspace and the first window.
        for plain in [starts[0]..starts[1], starts[2]..starts[3]] {
            assert_eq!(count(&canvas, plain.clone(), 0..height, colors.accent), 0);
            assert_eq!(count(&canvas, plain.clone(), 0..height, colors.lit), 0);
            // Its label is there, and keeps clear of the button's edges.
            let wide = usize::try_from(plain.end - plain.start).unwrap();
            let tall = usize::try_from(height).unwrap();
            let background = count(&canvas, plain.clone(), 0..height, colors.plain);
            assert!(background < wide * tall, "nothing is written on it");
            let edge = plain.start..plain.start + PADDING;
            assert_eq!(
                count(&canvas, edge, 0..height, colors.plain),
                usize::try_from(PADDING).unwrap() * tall
            );
        }
    }

    #[test]
    fn a_bar_is_drawn_with_as_many_pixels_as_the_screen_has() {
        let bar = bar(&state(), "left");
        let canvas = bar.paint(
            (&mut Text::new(), &mut Icons::new(Vec::new())),
            &Theme::default(),
            Scale::new(2.0),
            &mut Motion::new(),
        );
        assert_eq!(
            (canvas.width(), canvas.height()),
            (WIDTH * 2, bar.height() * 2)
        );
    }

    #[test]
    fn a_window_is_called_by_its_title_or_else_its_application() {
        let titled = window("left", 1, 1, "notes");
        assert_eq!(window_label(&titled), "notes");
        let untitled = window("left", 1, 1, "");
        assert_eq!(window_label(&untitled), "app");
        let minimized = Window {
            minimized: true,
            attention: false,
            standing: omorfos_ipc::Standing::default(),
            ..titled
        };
        assert_eq!(window_label(&minimized), "(notes)");
    }

    #[test]
    fn the_time_is_at_the_right_hand_end_and_is_not_a_button() {
        let theme = Theme::default();
        let background = palette(&theme).plain;
        let bar = timed(&state(), "left", "14:05");
        let canvas = bar.paint(
            (&mut Text::new(), &mut Icons::new(Vec::new())),
            &theme,
            Scale::ONE,
            &mut Motion::new(),
        );
        let height = bar.height();
        let blank = |columns: std::ops::Range<u32>| {
            let all = usize::try_from((columns.end - columns.start) * height).unwrap();
            count(&canvas, columns, 0..height, background) == all
        };

        // Something is written towards the end, clear of the edge, and
        // nothing between it and the last window.
        assert!(!blank(WIDTH - 100..WIDTH - PADDING));
        assert!(blank(WIDTH - PADDING..WIDTH));
        let last = (0..WIDTH)
            .rev()
            .find(|x| asked(&bar, x.cast_signed()).is_some());
        assert!(blank(last.unwrap() + 1..WIDTH - 100));
        // A longer time takes more room.
        let longer = timed(&state(), "left", "14:05:09 on a Saturday");
        let canvas = longer.paint(
            (&mut Text::new(), &mut Icons::new(Vec::new())),
            &theme,
            Scale::ONE,
            &mut Motion::new(),
        );
        let all = usize::try_from(40 * height).unwrap();
        assert!(count(&canvas, WIDTH - 140..WIDTH - 100, 0..height, background) < all);

        // A bar with no time has nothing there.
        let canvas = self::bar(&state(), "left").paint(
            (&mut Text::new(), &mut Icons::new(Vec::new())),
            &theme,
            Scale::ONE,
            &mut Motion::new(),
        );
        let all = usize::try_from(100 * height).unwrap();
        assert_eq!(
            count(&canvas, WIDTH - 100..WIDTH, 0..height, background),
            all
        );
    }

    #[test]
    fn what_says_the_session_is_kept_awake_is_before_the_time_and_lets_it_go() {
        let theme = Theme::default();
        let times = ("14:05", "Awake until 15:30", "Bluetooth off");
        let bar = Bar::new(&state(), "left", WIDTH, times, &theme, &mut Text::new());
        let clock = timed(&state(), "left", "14:05");
        let ask = |bar: &Bar, x: u32| asked(bar, x.cast_signed());

        // Where the windows ended without it, it is now.
        let last = (0..WIDTH)
            .rev()
            .find(|x| ask(&clock, *x).is_some())
            .unwrap();
        let awake = Request::Perform {
            action: json!("stay_awake"),
        };
        let found = (last..WIDTH).find(|x| ask(&bar, *x) == Some(awake.clone()));
        let found = found.unwrap();
        assert!(
            ask(&bar, WIDTH - PADDING - 1).is_none(),
            "the clock is still last"
        );
        let windows = (0..found)
            .rev()
            .find(|x| ask(&bar, *x).is_some_and(|asked| asked != awake));
        assert!(
            windows.is_some_and(|x| x < found),
            "and windows keep clear of it"
        );
        // And it is written there.
        let canvas = bar.paint(
            (&mut Text::new(), &mut Icons::new(Vec::new())),
            &theme,
            Scale::ONE,
            &mut Motion::new(),
        );
        let background = palette(&theme).plain;
        let height = bar.height();
        let all = usize::try_from(20 * height).unwrap();
        assert!(count(&canvas, found..found + 20, 0..height, background) < all);
    }

    #[test]
    fn windows_keep_clear_of_the_time() {
        let mut state = state();
        for id in 10..40 {
            state.windows.push(window("right", 1, id, "another"));
        }
        let without = bar(&state, "right");
        let with = timed(&state, "right", "14:05");
        let end = |bar: &Bar| {
            (0..WIDTH)
                .rev()
                .find(|x| asked(bar, x.cast_signed()).is_some())
        };
        let (without, with) = (end(&without).unwrap(), end(&with).unwrap());
        assert!(without > WIDTH - 32, "they fill the bar: {without}");
        assert!(
            with < WIDTH - PADDING * 2,
            "but stop short of the time: {with}"
        );
        assert_eq!(requests(&timed(&state, "right", "14:05")).len(), 2 + 31);
    }

    #[test]
    fn bars_showing_different_times_are_not_equal() {
        let state = state();
        assert_eq!(
            timed(&state, "left", "14:05"),
            timed(&state, "left", "14:05")
        );
        assert_ne!(
            timed(&state, "left", "14:05"),
            timed(&state, "left", "14:06")
        );
    }

    /// The first screen's bar under the built-in theme with `stylesheet`
    /// laid over it.
    fn styled(stylesheet: &str) -> (Bar, Theme) {
        let theme = Theme::parse(stylesheet).unwrap();
        let times = ("14:05", "", "");
        let bar = Bar::new(&state(), "left", WIDTH, times, &theme, &mut Text::new());
        (bar, theme)
    }

    /// Where each stretch of the bar that asks for something begins and
    /// ends.
    fn spans(bar: &Bar) -> Vec<(u32, u32)> {
        let asked = |x: &u32| asked(bar, x.cast_signed());
        let starts = stretches(bar).into_iter().map(|(start, _)| start);
        let spans = starts.map(|start| {
            let request = asked(&start);
            let end = (start..WIDTH).find(|x| asked(x) != request);
            (start, end.unwrap_or(WIDTH))
        });
        spans.collect()
    }

    #[test]
    fn a_bar_is_as_tall_as_its_words_drawn_whole_and_no_less_than_the_theme_says() {
        // At 40pt a line is 66 units, and the time inked over more than the
        // 28 the built-in theme makes the bar: the bar is as tall as its
        // words and the ring the keyboard puts round them, 2 above and
        // below, which are drawn whole, clear of its top and its foot, and
        // keeps that much of the screen from windows (ADR 136). The clock
        // is red, to be told from them.
        let css = "panel { font-size: 40pt; }\n\
                   panel > clock { background: #ff0000; border-radius: 0; }";
        let (bar, theme) = styled(css);
        assert_eq!((Bar::thickness(&theme), bar.height()), (70, 70));
        let clock = bar.clock().unwrap();
        assert_eq!((clock.1, clock.3), (0, 70));
        let canvas = bar.paint(
            (&mut Text::new(), &mut Icons::new(Vec::new())),
            &theme,
            Scale::ONE,
            &mut Motion::new(),
        );
        let (left, top, wide, tall) = clock;
        let (left, top) = (left.unsigned_abs(), top.unsigned_abs());
        let inked: Vec<u32> = (top..top + tall)
            .filter(|y| (left..left + wide).any(|x| canvas.at(x, *y) != 0xffff_0000))
            .collect();
        assert!(!inked.is_empty(), "the time");
        let (first, last) = (inked[0], inked[inked.len() - 1]);
        assert!(
            first > top && last < top + tall - 1,
            "{first}..={last}, cut"
        );
        // Its own padding and margin, and those of what stands on it, are
        // kept round the words, with the keyboard's ring inside the clock's
        // padding.
        let css = "panel { font-size: 40pt; margin: 4px 0 8px; padding: 2px 0 3px; }\n\
                   panel > clock { padding: 5px 12px 1px; margin: 0 0 4px; }";
        let (_, theme) = styled(css);
        let clock = 2 + 5 + 66 + 1 + 2 + 4;
        assert_eq!(Bar::thickness(&theme), 4 + 2 + clock + 3 + 8);
        // Small text keeps the theme's 28.
        let (bar, _) = styled("panel { font-size: 6pt; }");
        assert_eq!(bar.height(), 28);
    }

    #[test]
    fn the_tallest_bar_a_theme_can_make_is_its_largest_text_in_all_the_room_it_can_put_round_it() {
        // At every limit a theme has, 72pt text with the most padding,
        // border and margin round it and round the bar: 696 units, taller
        // than many a screen, which ADR 136's addendum of 12 December 2026
        // leaves to the maintainer.
        let most = "padding: 64px 0; border: 16px solid #000000; margin: 64px 0;";
        let css = format!("panel {{ font-size: 72pt; {most} }}\npanel > clock {{ {most} }}");
        let (_, theme) = styled(&css);
        let round = 64 + 16 + 64;
        let clock = round + 120 + round;
        assert_eq!(Bar::thickness(&theme), round + clock + round);
        assert_eq!(Bar::thickness(&theme), 696);
    }

    #[test]
    fn a_margin_moves_the_bar_in_from_the_edges_of_the_screen() {
        let (bar, theme) = styled("panel { margin: 4px 6px 8px 10px; }");
        assert_eq!(Bar::thickness(&theme), 28 + 4 + 8);
        assert_eq!(bar.height(), 40);
        let canvas = bar.paint(
            (&mut Text::new(), &mut Icons::new(Vec::new())),
            &theme,
            Scale::ONE,
            &mut Motion::new(),
        );
        let background = argb(theme.style(Part::Panel, States::NONE).background);
        // Nothing is drawn in the margin, so the screen shows through.
        for (x, y) in [(400, 3), (400, 32), (9, 20), (WIDTH - 6, 20), (0, 0)] {
            assert_eq!(canvas.at(x, y), 0, "({x}, {y})");
        }
        assert_eq!(canvas.at(WIDTH - 7, 4), background);
        assert_eq!(canvas.at(WIDTH - 7, 31), background);
        // And the buttons begin where the bar does.
        assert_eq!(spans(&bar)[0].0, 10);
    }

    #[test]
    fn room_kept_around_a_button_is_not_part_of_it() {
        let (plain, _) = styled("");
        let (bar, theme) = styled("panel > workspace { margin: 3px 5px; }");
        let (plain, spaced) = (spans(&plain), spans(&bar));
        assert_eq!(spaced[0].0, 5);
        assert_eq!(
            spaced[1].0 - spaced[0].1,
            10,
            "a margin each side of the gap"
        );
        let width = |span: (u32, u32)| span.1 - span.0;
        assert_eq!(width(spaced[0]), width(plain[0]), "the button is as wide");
        // It is drawn shorter, with the bar showing above and below it.
        let canvas = bar.paint(
            (&mut Text::new(), &mut Icons::new(Vec::new())),
            &theme,
            Scale::ONE,
            &mut Motion::new(),
        );
        let lit = argb(
            theme
                .style(Part::Workspace, States::NONE.with(ACTIVE))
                .background,
        );
        let panel = argb(theme.style(Part::Panel, States::NONE).background);
        let middle = spaced[1].0 + 2;
        assert_eq!(canvas.at(middle, 2), panel);
        assert_eq!(canvas.at(middle, 3), lit);
        assert_eq!(canvas.at(middle, 25), panel);
    }

    #[test]
    fn padding_makes_a_button_wider_than_its_label() {
        let (plain, _) = styled("");
        let (padded, _) = styled("panel > workspace { padding: 0 30px; }");
        let width = |bar: &Bar, index: usize| {
            let span = spans(bar)[index];
            span.1 - span.0
        };
        // Eighteen a side more than the twelve the theme has.
        assert_eq!(width(&padded, 1), width(&plain, 1) + 36);
    }

    #[test]
    fn a_button_is_held_to_its_narrowest_and_its_widest() {
        let (bar, _) =
            styled("panel > workspace { min-width: 100px; } panel > task { max-width: 50px; }");
        let widths: Vec<u32> = spans(&bar).iter().map(|span| span.1 - span.0).collect();
        assert_eq!(widths, [100, 100, 50, 50]);
        // With no limit, the windows share all the room there is.
        let (bar, _) = styled("panel > task { max-width: 0; }");
        let spans = spans(&bar);
        assert!(spans[3].1 - spans[3].0 > 240, "{spans:?}");
    }

    #[test]
    fn a_bar_and_its_buttons_can_have_rounded_corners_and_borders() {
        // The bar's border and a workspace's margin leave its words, and
        // the ring round them, 2 too few of the theme's 28: it is 30.
        let (bar, theme) = styled(
            "panel { border-radius: 12px; border: 2px solid #ff0000; }\n\
             panel > workspace { border-radius: 6px; margin: 2px; }",
        );
        assert_eq!(bar.height(), 30);
        let canvas = bar.paint(
            (&mut Text::new(), &mut Icons::new(Vec::new())),
            &theme,
            Scale::ONE,
            &mut Motion::new(),
        );
        assert_eq!(canvas.at(0, 0), 0, "the corner is cut away");
        assert_eq!(canvas.at(WIDTH - 1, 29), 0);
        assert_eq!(canvas.at(400, 0), argb(Color::rgb(255, 0, 0)));
        assert_eq!(canvas.at(400, 29), argb(Color::rgb(255, 0, 0)));
        let panel = argb(theme.style(Part::Panel, States::NONE).background);
        assert_eq!(
            canvas.at(WIDTH - 150, 14),
            panel,
            "between the windows and the clock"
        );
        // The buttons are inside the bar's border.
        assert_eq!(spans(&bar)[0].0, 2 + 2);
    }

    #[test]
    fn the_clock_is_a_box_like_any_other() {
        let (bar, theme) = styled("panel > clock { background: #00ff00; margin: 0 7px 0 0; }");
        let canvas = bar.paint(
            (&mut Text::new(), &mut Icons::new(Vec::new())),
            &theme,
            Scale::ONE,
            &mut Motion::new(),
        );
        let green = argb(Color::rgb(0, 255, 0));
        assert_eq!(canvas.at(WIDTH - 8, 1), green);
        assert_ne!(canvas.at(WIDTH - 7, 1), green, "its margin is the bar's");
        // A click on it opens the month, and asks nothing of the compositor.
        let x = (WIDTH - 20).cast_signed();
        let clock = bar.items.last().unwrap().area;
        assert_eq!(bar.click(x), Some(Click::Month(clock)));
        assert_eq!(asked(&bar, x), None);
    }

    #[test]
    fn bars_that_would_look_alike_are_equal() {
        let mut state = state();
        let before = bar(&state, "left");
        // Something happens on the other screen.
        state.windows[3].title = "another film".to_owned();
        assert_eq!(bar(&state, "left"), before);
        assert_ne!(bar(&state, "right"), before);
        // Something happens on this one.
        state.windows[1].title = "another file".to_owned();
        assert_ne!(bar(&state, "left"), before);
    }
}
