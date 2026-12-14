//! What a screen reader is to be told of the window, as a plain value,
//! until it is told through AccessKit (ADR 138): the views, which is shown
//! and whether the sidebar that holds them is folded away, the same either
//! way, the View menu's rows while it is open, the head of figures in
//! words while the processes are, and what the keyboard is on, as each
//! widget says it of itself.

use omorfos_ui::{chart, sidebar, table};

use super::{Pane, Shown, Stop, View, columns, model};

/// What a screen reader is to be told of the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Told {
    /// Each view, by its entry's words in the sidebar, and whether it is
    /// the one shown: the same whether or not the sidebar is folded away.
    pub views: Vec<(String, bool)>,
    /// Whether the sidebar is folded away: as its button says, or by
    /// itself where the window is too narrow for it.
    pub folded: bool,
    /// While the View menu is open, each of its rows; nothing otherwise.
    pub menu: Vec<MenuRow>,
    /// In the view of the processes, each tile of the head of figures in
    /// words, what it is of, its figure and what goes with it, and the
    /// line under them; nothing in the other.
    pub head: Vec<String>,
    /// In the view of the processes, what its foot says: what has just
    /// happened, or what to do while nothing that can be ended is chosen;
    /// nothing in the other.
    pub foot: Option<String>,
    /// What the keyboard is on.
    pub on: On,
}

/// A row of the View menu, as a screen reader is to be told it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuRow {
    /// Its words.
    pub label: String,
    /// Whether what it says is chosen, or on.
    pub on: bool,
    /// Why it takes nothing for now, where it does, as Grid where two
    /// graphs cannot stand side by side: "needs a wider window", in the
    /// user's language.
    pub disabled: Option<String>,
}

/// What the keyboard is on, as a screen reader is to be told it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum On {
    /// The search, and what is typed in it.
    Search(String),
    /// The button that folds the sidebar: its name, which says what a press
    /// does, and whether the sidebar is folded away.
    Fold {
        /// Its name: "Hide sidebar" while the sidebar is shown, "Show
        /// sidebar" while it is folded away, in the user's language.
        name: String,
        /// Whether the sidebar is folded away.
        folded: bool,
    },
    /// The sidebar, and the entry it is on.
    Sidebar(String),
    /// Hold, and whether everything is held.
    Hold(bool),
    /// The View button, and whether its menu is open.
    View(bool),
    /// A row of the open View menu, by its words.
    Menu(String),
    /// The table of processes, and the row chosen in it, cell by cell under
    /// the headings, where one is.
    List(Option<Vec<(String, String)>>),
    /// End task.
    End,
    /// A graph: what it is called, what its newest reading says, and what
    /// is said of its reading at the moment pointed at on the graphs, where
    /// one is: its value, when it was taken, and the figures that go with
    /// it, which its head does not show.
    Chart {
        /// What it is called.
        name: String,
        /// What its newest reading says.
        newest: String,
        /// What is said of the reading pointed at, a line at a time.
        pointed: Option<Vec<String>>,
    },
    /// A graph's readings as a table: what the graph is called, and the
    /// reading chosen, cell by cell under the headings.
    Readings {
        /// What the graph is called.
        name: String,
        /// The reading chosen.
        chosen: Option<Vec<(String, String)>>,
    },
}

/// The cells of `chosen`, under their headings, as owned words.
fn cells(chosen: Option<table::Chosen<'_>>) -> Option<Vec<(String, String)>> {
    chosen.map(|chosen| {
        chosen
            .cells
            .into_iter()
            .map(|(heading, cell)| (heading.to_owned(), cell.to_owned()))
            .collect()
    })
}

impl Pane {
    /// What a screen reader is to be told of the window now.
    pub(crate) fn told(&mut self) -> Told {
        self.sync();
        let labels = self.views.each_ref().map(String::as_str);
        let keyed = self.focus == Stop::Sidebar;
        let folded = !self.open();
        let told = sidebar::told(&labels, &self.sidebar, (keyed, folded));
        let entries = told.entries.iter();
        let views = entries.map(|(label, shown)| ((*label).to_owned(), *shown));
        let views = views.collect();
        let (menu, _) = self.told_menu();
        let foot = self
            .foot()
            .filter(|_| self.view == View::Processes)
            .map(|(words, _)| words);
        let head = if self.view == View::Processes {
            let tiles = self.head.tiles.iter().map(|tile| {
                let said = [&tile.label, &tile.figure, &tile.detail];
                let said: Vec<&str> = said.into_iter().map(String::as_str).collect();
                said.into_iter()
                    .filter(|said| !said.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ")
            });
            tiles.chain(self.head.notes.iter().cloned()).collect()
        } else {
            Vec::new()
        };
        Told {
            views,
            folded,
            menu,
            head,
            foot,
            on: self.on(),
        }
    }

    /// What the keyboard is on, as a screen reader is to be told it.
    fn on(&mut self) -> On {
        match self.focus {
            Stop::Search => On::Search(self.search.text().to_owned()),
            Stop::Fold => {
                // Named as its sign is drawn: by what a press does.
                let shown = self.open();
                let name = if shown {
                    "window-fold"
                } else {
                    "window-unfold"
                };
                On::Fold {
                    name: self.words.say(name, &[]),
                    folded: !self.open(),
                }
            }
            Stop::Sidebar => {
                let entry = self.views.get(self.sidebar.keyboard);
                On::Sidebar(entry.cloned().unwrap_or_default())
            }
            Stop::Hold => On::Hold(self.watch.held.is_some()),
            // In the menu, the row the keyboard is on; the button where it
            // has lit none, the menu opened by the pointer.
            Stop::View => {
                let (_, row) = self.told_menu();
                row.map_or_else(|| On::View(self.menu.is_some()), On::Menu)
            }
            Stop::End => On::End,
            Stop::List => {
                let columns = columns(&self.headings);
                let model = model(
                    &columns,
                    &self.rows,
                    &self.watch,
                    (&self.ended, &self.nothing),
                );
                let laid = table::lay_out(&self.theme, (0, 0), &columns);
                On::List(cells(table::told((&model, &laid), &self.viewing).chosen))
            }
            Stop::Chart(place) => self.on_chart(place),
        }
    }

    /// What the graph at `place` is to be told as, or its table.
    fn on_chart(&mut self, place: usize) -> On {
        let chart = self.resources.charts.get(place);
        let name = chart.map_or_else(String::new, |chart| chart.name.clone());
        if self.shown == Shown::Tables {
            let viewing = self.chart_tables.get(place).copied().unwrap_or_default();
            let kept = chart.zip(self.chart_rows.get_mut(place));
            let chosen = kept.and_then(|(chart, kept)| {
                let shown = super::resources::kept_rows(kept, chart, &self.words, &self.taken);
                let columns = shown.columns();
                let model = shown.model(&columns);
                let laid = table::lay_out(&self.theme, (0, 0), &columns);
                cells(table::told((&model, &laid), &viewing).chosen)
            });
            return On::Readings { name, chosen };
        }
        let viewing = chart::Viewing {
            pointed: self.moment,
            focused: false,
        };
        let newest = chart.map_or_else(String::new, |chart| chart.newest.clone());
        let pointed = chart.and_then(|chart| self.told_chart(chart, &viewing));
        On::Chart {
            name,
            newest,
            pointed,
        }
    }

    /// The reading of `chart` pointed at, as `viewing` says, as a screen
    /// reader is to be told it.
    fn told_chart(
        &self,
        chart: &super::figures::Chart,
        viewing: &chart::Viewing,
    ) -> Option<Vec<String>> {
        let lines = viewing.pointed.map_or_else(Vec::new, |place| {
            super::figures::said(chart, &self.watch, &self.words, place, &self.taken)
        });
        let said: Vec<&str> = lines.iter().map(String::as_str).collect();
        let series: Vec<&[f64]> = chart.series.iter().map(Vec::as_slice).collect();
        let model = chart::Model {
            readings: chart::Readings {
                series: &series,
                ago: &self.taken,
                span: super::figures::SPAN,
                top: chart.top,
            },
            name: &chart.name,
            newest: &chart.newest,
            figures: ("", ""),
            figures_least: 0,
            times: ("", ""),
            filled: chart.filled,
            said: &said,
        };
        let told = chart::told(&model, viewing);
        told.pointed
            .map(|pointed| pointed.said.iter().map(|line| (*line).to_owned()).collect())
    }
}
