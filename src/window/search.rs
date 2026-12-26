//! The search box over the window: words typed, and the beads, depots, lines
//! and crew members of the open yard they are found in, each opened in the
//! place it has. The box is the kit's `Command` in its `Dialog`, so the
//! field, the list and the arrows are the kit's; the yard does the finding
//! (`Search`), asked once the words stand still. The words are kept nowhere
//! and in no log: they go with the box, once it has faded.

use std::ops::Range;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, App, Context, Div, Entity, EntityId, FocusHandle, Focusable as _, FontWeight,
    HighlightStyle, MouseButton, SharedString, Stateful, StyledText, WeakEntity, Window, div,
    prelude::*, px, rems,
};
use gpui_kit::assets::IconName;
use gpui_kit::base::Root;
use gpui_kit::base::actions::{Cancel, Confirm};
use gpui_kit::component::{
    Icon, IndexPath, Sizable as _, WindowExt as _,
    command::{Command, CommandGroup, CommandItem, CommandState},
    dialog::Dialog,
};

use super::Footplate;
use super::chrome::{RAIL_AWAY, rail_tile, tile_ink};
use super::commands;
use super::layer::Layer;
use super::metrics::{RADIUS_CARD, RAIL_GLYPH, ROW_LAMP};
use super::state::Left;
use super::ui::{self, MarkShape, status_mark};
use crate::api::{self, Found, FoundBead, FoundLine};
use crate::model::{self, Model, Selected};
use crate::names;
use crate::select;
use crate::theme::{Palette, TYPE_CODE, TYPE_LABEL, TYPE_META};

/// How long the words stand still before the yard is asked.
pub(crate) const SEARCH_PAUSE: Duration = Duration::from_millis(150);

/// The box's width, and the most its list takes of the window's height.
const SEARCH_WIDE: f32 = 40.;
/// The columns after a row's name, in rems: the depot, the stage and a bead's
/// short id. The name has the rest.
const DEPOT_WIDE: f32 = 7.;
const STAGE_WIDE: f32 = 6.5;
const ID_WIDE: f32 = 3.;
const LIST_MOST: f32 = 26.;
const LIST_SHARE: f32 = 0.6;

const PLACEHOLDER: &str = "Search beads, depots, lines and crew";
const AWAY: &str = "The yard is away. It is asked again when it is back.";
const TOO_OLD: &str = "This yard's yardr is too old to search.";
const SLOW: &str = "The yard did not answer in time.";
const NO_PLACE: &str = "This window has no place for it.";
const NOTHING: &str = "Nothing found.";
const CUT: &str = "The search stopped early: other words may find more.";

/// How far the yard looks: at what a bead is called and where it stands;
/// inside the beads that are open or closed of late as well; inside every
/// one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Depth {
    Quick,
    Inside,
    Every,
}

impl Depth {
    /// What looking further asks, and the words of the row that does.
    fn further(self) -> Option<(Depth, &'static str)> {
        match self {
            Depth::Quick => Some((Depth::Inside, "Search Inside Beads")),
            Depth::Inside => Some((Depth::Every, "Search Inside Older Closed Beads Too")),
            Depth::Every => None,
        }
    }
}

/// One row of the list: what it opens, or the last one, which looks further.
#[derive(Debug, Clone, PartialEq)]
enum Row {
    Bead(FoundBead),
    Depot(String),
    Line(FoundLine),
    Crew(String),
    Further(Depth, &'static str),
}

/// The answer that is on screen, with the words and the depth it is of.
struct Shown {
    words: String,
    depth: Depth,
    found: Found,
}

/// One ask of the yard: the box it is of, since the next box counts from
/// nought again, and its count in it.
pub(super) type Ask = (EntityId, u64);

/// The box while it stands open.
pub(crate) struct Search {
    pub(crate) state: Entity<CommandState>,
    /// Where the focus was, which has it again unless a result opens.
    back: Option<FocusHandle>,
    /// The words in the field, and how far they are looked for.
    words: String,
    depth: Depth,
    /// The newest ask: an answer to an older one is dropped.
    pub(super) asked: Ask,
    /// The newest ask waits for the words to stand still.
    due: bool,
    /// The newest ask is with the yard.
    out: bool,
    /// Enter came before the answer: its first row opens when it is in.
    enter: bool,
    shown: Option<Shown>,
    /// A refusal in the yard's words, or that a row has no place here.
    said: Option<String>,
    /// The yard has no such call: it is asked no more by this box.
    too_old: bool,
}

impl Search {
    fn new(state: Entity<CommandState>, back: Option<FocusHandle>) -> Self {
        Search {
            asked: (state.entity_id(), 0),
            state,
            back,
            words: String::new(),
            depth: Depth::Quick,
            due: false,
            out: false,
            enter: false,
            shown: None,
            said: None,
            too_old: false,
        }
    }

    /// Whether the rows on screen, if any, are those of other words than the
    /// field's.
    fn stale(&self) -> bool {
        self.shown
            .as_ref()
            .is_none_or(|shown| shown.words != self.words)
    }

    /// The next ask, of what the field holds.
    fn next_ask(&mut self, depth: Depth) -> Ask {
        self.asked.1 += 1;
        self.depth = depth;
        self.due = true;
        self.out = false;
        self.enter = false;
        self.said = None;
        self.asked
    }

    fn groups(&self) -> Vec<(Option<&'static str>, Vec<Row>)> {
        self.shown
            .as_ref()
            .map(|shown| groups(&shown.found, shown.depth, &shown.words))
            .unwrap_or_default()
    }

    /// The quiet lines under the rows.
    fn lines(&self, away: bool) -> Vec<String> {
        let mut lines = Vec::new();
        if away {
            lines.push(AWAY.to_string());
        } else if self.too_old {
            lines.push(TOO_OLD.to_string());
        } else {
            lines.extend(self.said.clone());
        }
        if let Some(shown) = &self.shown {
            lines.extend(found_lines(&shown.found));
        }
        lines
    }
}

/// The rows of an answer to `words` under their heads, best first, with no
/// head for a kind nothing was found of, and the row that looks further last.
/// Open beads stand before done ones, but for a bead found by its id: its
/// group stands first, so that Enter opens the bead that was named.
fn groups(found: &Found, depth: Depth, words: &str) -> Vec<(Option<&'static str>, Vec<Row>)> {
    let names = |names: &[api::FoundName], row: fn(String) -> Row| {
        names.iter().map(|n| row(n.name.clone())).collect()
    };
    let beads = |is_done: bool| {
        let beads = found.beads.iter().filter(|bead| done(bead) == is_done);
        beads.cloned().map(Row::Bead).collect()
    };
    let lines = found.lines.iter().cloned().map(Row::Line).collect();
    let mut groups: Vec<(Option<&'static str>, Vec<Row>)> = vec![
        (Some("Open Beads"), beads(false)),
        (Some("Done Beads"), beads(true)),
        (Some("Depots"), names(&found.depots, Row::Depot)),
        (Some("Lines"), lines),
        (Some("Crew"), names(&found.crew, Row::Crew)),
    ];
    if (found.beads.first()).is_some_and(|bead| done(bead) && found_by_id(bead, words)) {
        groups.swap(0, 1);
    }
    if let Some((depth, words)) = depth.further() {
        groups.push((None, vec![Row::Further(depth, words)]));
    }
    groups.retain(|(_, rows)| !rows.is_empty());
    groups
}

fn done(bead: &FoundBead) -> bool {
    bead.status == "closed"
}

/// Whether the words are the bead's id or its end, by the yard's own rule,
/// which answers such a bead first.
fn found_by_id(bead: &FoundBead, words: &str) -> bool {
    let words: Vec<_> = words.split_whitespace().collect();
    let end = words.join(" ").to_lowercase();
    end.chars().count() >= 3 && bead.id.to_lowercase().ends_with(&end)
}

/// Where the words stand in `text`, each everywhere and in any case, as
/// ranges of its bytes, in order and apart. A character is compared by the
/// first of its lower case, as the yard compares it, so that each stands for
/// one: `İ` has two in lower case, and more bytes.
fn marks(text: &str, words: &str) -> Vec<Range<usize>> {
    let fold = |text: &str| -> Vec<char> {
        let first = |c: char| c.to_lowercase().next().unwrap_or(c);
        text.chars().map(first).collect()
    };
    let chars = fold(text);
    let mut marked = vec![false; chars.len()];
    for word in words.split_whitespace().map(fold) {
        for at in 0..chars.len() {
            if chars[at..].starts_with(&word) {
                marked[at..at + word.len()].fill(true);
            }
        }
    }
    let mut ranges: Vec<Range<usize>> = Vec::new();
    for ((at, c), _) in text
        .char_indices()
        .zip(marked)
        .filter(|(_, marked)| *marked)
    {
        let end = at + c.len_utf8();
        match ranges.last_mut() {
            Some(last) if last.end == at => last.end = end,
            _ => ranges.push(at..end),
        }
    }
    ranges
}

/// What is said of an answer beside its rows: that it has none, how many
/// more beads match, and that the yard stopped before it had read them all.
fn found_lines(found: &Found) -> Vec<String> {
    let mut lines = Vec::new();
    if found.beads.is_empty()
        && found.depots.is_empty()
        && found.lines.is_empty()
        && found.crew.is_empty()
    {
        lines.push(NOTHING.to_string());
    }
    match found.more {
        0 => {}
        1 => lines.push("1 more bead matches.".to_string()),
        more => lines.push(format!("{more} more beads match.")),
    }
    if found.cut {
        lines.push(CUT.to_string());
    }
    lines
}

/// Where a word stands that only a look inside the bead found.
fn inside(bead: &FoundBead) -> Option<&'static str> {
    match bead.inside.as_str() {
        "text" => Some("in the text"),
        "note" => Some("in a note"),
        _ => None,
    }
}

/// The row a found line opens: the depot's flow of that name, or the depot
/// where it has none of the name, or several of different bead types.
fn line_row(model: &Model, line: &FoundLine) -> Selected {
    let mut named = model
        .depot(&line.depot)
        .into_iter()
        .flat_map(|depot| depot.flows.iter().filter(|flow| flow.name == line.name));
    match (named.next(), named.next()) {
        (Some(flow), None) => Selected::Flow(
            line.depot.clone(),
            flow.name.clone(),
            flow.flow_type.clone(),
        ),
        _ => Selected::Line(line.depot.clone()),
    }
}

/// Shuts the kit's dialog now, not at the next frame: closing it hands the
/// focus back, which must come before the focus of what opens. A window
/// with no kit `Root` has none.
pub(super) fn close_dialog(window: &mut Window, cx: &mut App) {
    if window.root::<Root>().flatten().is_some() && window.has_active_dialog(cx) {
        window.close_dialog(cx);
    }
}

impl Footplate {
    /// The magnifier and its key: opens the box, or shuts it. Not over
    /// another dialog, since one stands at a time and a form may hold words,
    /// and not with no yard to ask ([`Footplate::searches`]).
    pub(crate) fn toggle_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.search.is_some() {
            return self.shut_search(window, cx);
        }
        if !self.searches() {
            return;
        }
        // One thing floats over the window at a time, and each gives the keys
        // back first: they are not to go to it again once the box is shut.
        self.show_keys = false;
        self.usage_open = false;
        self.shut_go_to(window, cx);
        self.shut_menu();
        self.drop_menu(window, cx);
        self.shut_app_menu(window, cx);
        self.page_keys_back();
        self.switching = None;
        let back = window.focused(cx);
        let state = cx.new(|cx| CommandState::new(window, cx));
        self.search = Some(Search::new(state, back));
        cx.notify();
    }

    /// Shuts the box, and the focus goes back where it was. Nothing else
    /// changes. Shutting none shuts nothing.
    pub(crate) fn shut_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(search) = &self.search else {
            return;
        };
        let back = search.back.clone().unwrap_or_else(|| self.focus.clone());
        self.leave_search();
        close_dialog(window, cx);
        window.focus(&back, cx);
        cx.notify();
    }

    /// The box is open no more, and what it held is its dialog's, to fade
    /// with.
    pub(super) fn leave_search(&mut self) {
        if let Some(search) = self.search.take() {
            self.leave_dialog(Left::Search(search));
        }
    }

    fn search_away(&self) -> bool {
        self.down.is_some()
    }

    /// The words in the field changed: the quick search is asked once they
    /// stand still, and the rows on screen stay until it answers. No words
    /// ask nothing and have no rows.
    pub(super) fn search_typed(&mut self, typed: &str, cx: &mut Context<Self>) {
        let Some(search) = self.search.as_mut() else {
            return;
        };
        // A key typed takes an Enter ahead of the answer back.
        search.enter = false;
        let words = typed.trim();
        if words == search.words {
            return;
        }
        search.words = words.to_string();
        let asked = search.next_ask(Depth::Quick);
        cx.notify();
        if search.words.is_empty() {
            search.due = false;
            search.shown = None;
            return;
        }
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SEARCH_PAUSE).await;
            this.update(cx, |this, cx| this.send_search(asked, cx)).ok();
        })
        .detach();
    }

    /// Asks the yard what the ask `asked` stands for, if it is the newest
    /// and did not go yet. A yard that is away is asked when it is back.
    fn send_search(&mut self, asked: Ask, cx: &mut Context<Self>) {
        let away = self.search_away();
        let Some(search) = (self.search.as_mut()).filter(|s| s.asked == asked && s.due) else {
            return;
        };
        search.due = false;
        cx.notify();
        if away || search.too_old {
            search.enter = false;
            return;
        }
        search.out = true;
        let (words, depth) = (search.words.clone(), search.depth);
        self.ask(
            cx,
            move |client, me| {
                client.search(&words, depth != Depth::Quick, depth == Depth::Every, me)
            },
            move |this, answered, cx| this.search_answered(asked, answered, cx),
        );
    }

    pub(super) fn search_answered(
        &mut self,
        asked: Ask,
        answered: api::Result<Found>,
        cx: &mut Context<Self>,
    ) {
        let Some(search) = self.search.as_mut().filter(|s| s.asked == asked) else {
            return;
        };
        search.out = false;
        let enter = std::mem::take(&mut search.enter);
        cx.notify();
        match answered {
            Ok(found) => {
                search.shown = Some(Shown {
                    words: search.words.clone(),
                    depth: search.depth,
                    found,
                })
            }
            Err(err) if model::search_too_old(&err) => {
                search.too_old = true;
                search.shown = None;
            }
            // Its own words say that it is tried again, which this is not.
            Err(api::Error::Slow { .. }) => search.said = Some(SLOW.to_string()),
            Err(err) => search.said = Some(err.to_string()),
        }
        let first = search
            .groups()
            .into_iter()
            .flat_map(|(_, rows)| rows)
            .next();
        if enter
            && !search.stale()
            && let Some(row) = first
        {
            // Enter opens what was found: it was not pressed on the row that
            // looks further, which the person had not seen.
            if matches!(row, Row::Further(..)) {
                return;
            }
            let (this, handle) = (cx.weak_entity(), self.handle);
            cx.defer(move |cx| {
                let _ = handle.update(cx, |_, window, cx| {
                    this.update(cx, |this, cx| this.open_searched(row, window, cx))
                });
            });
        }
    }

    /// The yard answers again: what the box holds is asked once more.
    pub(crate) fn search_again(&mut self, cx: &mut Context<Self>) {
        let Some(search) = self.search.as_mut().filter(|s| !s.words.is_empty()) else {
            return;
        };
        let asked = search.next_ask(search.depth);
        self.send_search(asked, cx);
    }

    /// Enter, ahead of the kit's list: whether it is taken here. Rows of
    /// other words than the field's are not to open, so the yard is asked at
    /// once and the first row of its answer opens.
    pub(super) fn search_enter(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(search) = self.search.as_mut().filter(|s| s.stale()) else {
            return false;
        };
        if search.words.is_empty() || search.too_old {
            return true;
        }
        let asked = match search.due || search.out {
            true => search.asked,
            false => search.next_ask(search.depth),
        };
        search.enter = true;
        self.send_search(asked, cx);
        true
    }

    /// A row was picked, by Enter or a press.
    fn search_picked(&mut self, at: IndexPath, window: &mut Window, cx: &mut Context<Self>) {
        let Some(search) = self.search.as_mut() else {
            return;
        };
        let row = (search.groups().get(at.section)).and_then(|(_, rows)| rows.get(at.row).cloned());
        match row {
            Some(Row::Further(depth, _)) => {
                // Pressed again while the first press is with the yard.
                if search.out && search.depth == depth {
                    return;
                }
                let asked = search.next_ask(depth);
                // The answer's first row is the one chosen, not whatever
                // comes to stand where this row did.
                search.state.clone().update(cx, |state, cx| {
                    state.set_selected_index(Some(IndexPath::default()), window, cx)
                });
                self.send_search(asked, cx);
            }
            Some(row) => self.open_searched(row, window, cx),
            None => {}
        }
    }

    /// Shuts the box and opens what was found in the place it has, from
    /// under whatever stands over that place. One this window has no place
    /// for leaves the box open and says so.
    fn open_searched(&mut self, row: Row, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(model), Some(search)) = (self.model.as_ref(), self.search.as_mut()) else {
            return;
        };
        let place = match &row {
            Row::Bead(_) => None,
            Row::Depot(name) => Some(Selected::Line(name.clone())),
            Row::Line(line) => Some(line_row(model, line)),
            Row::Crew(name) => Some(Selected::Conversation(name.clone())),
            Row::Further(..) => return,
        };
        if place.as_ref().is_some_and(|sel| !model.has_place(sel)) {
            search.said = Some(NO_PLACE.to_string());
            cx.notify();
            return;
        }
        self.leave_search();
        close_dialog(window, cx);
        // What opens takes the focus where it has a use for it, and the
        // window has it else: not what had it before the box.
        window.focus(&self.focus, cx);
        // A bead found from Work opens beside it.
        let work = self.home_open && matches!(row, Row::Bead(_));
        self.shut_sheets();
        self.home_open = work;
        self.image_open = None;
        match (row, place) {
            (Row::Bead(bead), _) => self.open_bead(bead.id, window, cx),
            (_, Some(sel)) => self.show_row(sel, window, cx),
            _ => {}
        }
        cx.notify();
    }

    /// Whether the box can open: there is a yard to ask, and nothing stands
    /// that asks for an answer first or has a field that may hold words. Over
    /// what is only looked at it opens.
    pub(crate) fn searches(&self) -> bool {
        self.model.is_some()
            && self.picture_menu.is_none()
            && !self.form_over()
            && !self.stands(&[
                Layer::About,
                Layer::PluginRemoval,
                Layer::YardRemoval,
                Layer::StopQuestion,
                Layer::FirstRun,
                Layer::Away,
            ])
    }

    /// The magnifier on the rail, over Work: dim and inert where the views
    /// are.
    pub(crate) fn search_tile(&self, palette: Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let live = self.model.is_some();
        let tip = commands::tip(commands::Id::SearchYard);
        let glyph = Icon::new(IconName::Search)
            .size(px(RAIL_GLYPH))
            .text_color(tile_ink(live, palette));
        rail_tile(
            "search tile",
            glyph.into_any_element(),
            "Search",
            false,
            live,
            None,
            match live {
                true => tip,
                false => tip.help(RAIL_AWAY),
            },
            palette,
        )
        .when(live, |tile| {
            tile.on_click(cx.listener(|this, _, window, cx| this.toggle_search(window, cx)))
        })
    }

    /// The box as the kit's Dialog, near the window's top.
    pub(crate) fn search_dialog(
        &self,
        dialog: Dialog,
        search: &Search,
        weak: WeakEntity<Self>,
        palette: Palette,
        window: &Window,
        cx: &App,
    ) -> Dialog {
        let rem = window.rem_size();
        let most = (rem * LIST_MOST).min(window.viewport_size().height * LIST_SHARE);
        let (state, mono) = (search.state.clone(), select::mono(cx));
        let field = state.read(cx).focus_handle(cx);
        let corner = px(RADIUS_CARD);
        let groups = search.groups();
        let words: SharedString = (search.shown.as_ref())
            .map(|shown| shown.words.clone())
            .unwrap_or_default()
            .into();
        // Read here, since a row is drawn while the kit draws the state. Rows
        // that are new have none picked yet: the kit picks the first of them
        // as it draws them.
        let chosen = (state.read(cx).selected_index())
            .filter(|at| (groups.get(at.section)).is_some_and(|(_, rows)| at.row < rows.len()))
            .unwrap_or_default();
        // The field's own rule is the one over them where no row stands.
        let ruled = !groups.is_empty();
        let lines: Rc<[String]> = search.lines(self.search_away()).into();
        let close = weak.clone();
        dialog
            .w(rem * SEARCH_WIDE)
            // As high as what it holds: the kit's least height is more than
            // the field alone, and its own ground would show under it.
            .min_h_0()
            .p_0()
            .close_button(false)
            .overlay_closable(true)
            .keyboard(true)
            .on_ok(|_, _, _| false)
            .on_close(move |_, window, cx| {
                let _ = close.update(cx, |this, cx| this.shut_search(window, cx));
            })
            .content(move |content, _, _| {
                let (typed, picked) = (weak.clone(), weak.clone());
                let (cancel, enter) = (weak.clone(), weak.clone());
                let (lines, field) = (lines.clone(), field.clone());
                let command = groups.iter().enumerate().fold(
                    Command::new(&state)
                        .filterable(false)
                        .bordered(false)
                        // Its ground is square else, and shows at the
                        // dialog's round corners.
                        .rounded(corner)
                        .large()
                        .placeholder(PLACEHOLDER)
                        .max_h(most)
                        .empty(|_, _, _| div())
                        .on_query(move |words, _, cx| {
                            let _ = typed.update(cx, |this, cx| this.search_typed(words, cx));
                        })
                        .on_confirm(move |at, window, cx| {
                            let _ =
                                picked.update(cx, |this, cx| this.search_picked(at, window, cx));
                        })
                        .footer(move |_, _, _| said(&lines, ruled, palette)),
                    |command, (section, (head, rows))| {
                        let group = match head {
                            Some(head) => CommandGroup::new().label(*head),
                            None => CommandGroup::new(),
                        };
                        command.group(group.items(rows.iter().cloned().enumerate().map(
                            |(at, row)| {
                                let (words, mono) = (words.clone(), mono.clone());
                                let picked = chosen == IndexPath::new(at).section(section);
                                CommandItem::new().label(label(&row)).child(move |_, _| {
                                    drawn_row(&row, &words, picked, mono.clone(), palette)
                                })
                            },
                        )))
                    },
                );
                content.child(
                    div()
                        .debug_selector(|| "search box".to_string())
                        // A press on a row or a head gives the kit's frame
                        // the keys: the field has them back, to type on.
                        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                            window.focus(&field, cx)
                        })
                        // Ahead of the kit's list, whose first Esc clears the
                        // words. Its actions and not the keys: a binding runs
                        // before a key listener does.
                        .capture_action(move |_: &Cancel, window, cx| {
                            cx.stop_propagation();
                            let _ = cancel.update(cx, |this, cx| this.shut_search(window, cx));
                        })
                        .capture_action(move |_: &Confirm, _, cx| {
                            if enter
                                .update(cx, |this, cx| this.search_enter(cx))
                                .unwrap_or_default()
                            {
                                cx.stop_propagation();
                            }
                        })
                        .child(command),
                )
            })
    }

    /// At the start of each frame: the field's spinner turns while an ask is
    /// with the yard.
    pub(crate) fn sync_search(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(search) = &self.search
            && search.state.read(cx).is_loading() != search.out
        {
            let out = search.out;
            search
                .state
                .update(cx, |state, cx| state.set_loading(out, window, cx));
        }
    }

    /// The debug build's search shots: the box open with words typed.
    #[cfg(all(debug_assertions, unix))]
    pub(crate) fn shot_search(&mut self, words: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.toggle_search(window, cx);
        if let Some(state) = self.search.as_ref().map(|search| search.state.clone()) {
            state.update(cx, |state, cx| {
                state.set_query(words.to_string(), window, cx)
            });
            self.search_typed(words, cx);
        }
    }

    /// The debug build's shot of a done row picked: the third of them, once
    /// the kit has the rows of the answer.
    #[cfg(all(debug_assertions, unix))]
    pub(crate) fn shot_search_done(&self, cx: &mut Context<Self>) {
        let Some(state) = self.search.as_ref().map(|search| search.state.clone()) else {
            return;
        };
        let handle = self.handle;
        cx.spawn(async move |_, cx| {
            let at = IndexPath::new(2).section(1);
            while state.read_with(cx, |state, _| state.selected_index()) != Some(at) {
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
                let _ = handle.update(cx, |_, window, cx| {
                    state.update(cx, |state, cx| {
                        if state.matched_count() > 0 {
                            state.set_selected_index(Some(at), window, cx)
                        }
                    })
                });
            }
        })
        .detach();
    }
}

/// What a row is called to a screen reader.
fn label(row: &Row) -> String {
    match row {
        Row::Bead(bead) => format!("{} {}", bead.id, bead.title),
        Row::Line(line) => format!("{} {}", line.name, line.depot),
        Row::Depot(name) | Row::Crew(name) => name.clone(),
        Row::Further(_, words) => words.to_string(),
    }
}

/// A row's own: its name from one left edge in every row, cut at its end and
/// with the words that found it marked, then what tells it from another of
/// the name, quiet and in columns. A bead has a lamp before its title, filled
/// where it is open and hollow where it is done, and its short id last.
fn drawn_row(
    row: &Row,
    words: &str,
    picked: bool,
    mono: Option<SharedString>,
    palette: Palette,
) -> AnyElement {
    let quiet = |words: String| {
        div()
            .flex_none()
            .whitespace_nowrap()
            .text_size(rems(TYPE_META))
            .text_color(palette.faint)
            .child(words)
    };
    let column = |selector: String, wide: f32, words: String| {
        quiet(words)
            .debug_selector(move || selector.clone())
            .w(rems(wide))
            .truncate()
    };
    let name = |text: &str, words: &str, color| {
        let mark = HighlightStyle {
            color: Some(palette.text.into()),
            font_weight: Some(FontWeight::SEMIBOLD),
            ..Default::default()
        };
        let marks = marks(text, words).into_iter().map(|at| (at, mark));
        let selector = format!("search name {text}");
        div()
            .debug_selector(move || selector.clone())
            .flex_1()
            .min_w_0()
            .truncate()
            .text_size(rems(TYPE_LABEL))
            .text_color(color)
            .child(StyledText::new(text.to_string()).with_highlights(marks))
    };
    // Every row has the lamp's room, and a bead alone the lamp.
    let lamp = |mark: Option<MarkShape>| {
        div()
            .flex_none()
            .size(px(ROW_LAMP))
            .children(mark.map(|shape| status_mark(shape, palette.text, palette)))
            .when(picked, |el| {
                el.debug_selector(|| "search picked".to_string())
            })
    };
    let line = |selector: String| {
        div()
            .debug_selector(move || selector.clone())
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap_2()
    };
    match row {
        Row::Bead(bead) => {
            let (shape, color) = match done(bead) {
                true => (MarkShape::Ring, palette.faint),
                false => (MarkShape::Dot, palette.text),
            };
            let at = |column: &str| format!("search {column} {}", bead.id);
            let id = match picked {
                true => palette.faint,
                false => palette.disabled,
            };
            line(at("bead"))
                .child(lamp(Some(shape)))
                .child(name(&bead.title, words, color))
                .children(inside(bead).map(|words| quiet(words.to_string())))
                .child(column(at("depot of"), DEPOT_WIDE, bead.depot.clone()))
                .child({
                    let stage = names::alone(&bead.stage);
                    let column = column(at("stage of"), STAGE_WIDE, stage.to_string());
                    ui::named(column, at("stage name of"), stage, &bead.stage)
                })
                .child(
                    column(at("id of"), ID_WIDE, model::short_bead(&bead.id))
                        .text_right()
                        .text_size(rems(TYPE_CODE))
                        .text_color(id)
                        .when_some(mono, |el, mono| el.font_family(mono)),
                )
        }
        Row::Depot(depot) => line(format!("search depot {depot}"))
            .child(lamp(None))
            .child(name(depot, words, palette.text)),
        Row::Line(found) => line(format!("search line {} {}", found.depot, found.name))
            .child(lamp(None))
            .child(name(names::flow(&found.name), words, palette.text))
            .child(column(
                format!("search depot of {}", found.name),
                DEPOT_WIDE,
                found.depot.clone(),
            ))
            .child(div().flex_none().w(rems(STAGE_WIDE)))
            .child(div().flex_none().w(rems(ID_WIDE))),
        Row::Crew(crew) => line(format!("search crew {crew}"))
            .child(lamp(None))
            .child(name(crew, words, palette.text)),
        // Its words are the window's own: none of them is what was found.
        Row::Further(_, own) => line("search further".to_string())
            .child(lamp(None))
            .child(name(own, "", palette.text)),
    }
    .into_any_element()
}

/// The quiet lines at the box's foot, or nothing where there are none.
fn said(lines: &[String], ruled: bool, palette: Palette) -> AnyElement {
    if lines.is_empty() {
        return div().into_any_element();
    }
    div()
        .debug_selector(|| "search said".to_string())
        .px_3()
        .py_2()
        .flex()
        .flex_col()
        .gap_1()
        .when(ruled, |el| el.border_t_1().border_color(palette.line))
        .text_size(rems(TYPE_META))
        .text_color(palette.faint)
        .children(lines.iter().cloned())
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rows stand by kind, best first, with no head for a kind nothing
    /// was found of; the row that looks further is last, until every bead
    /// was looked inside.
    #[test]
    fn the_rows_stand_by_kind_and_the_last_looks_further() {
        let name = |name: &str| api::FoundName { name: name.into() };
        let found = Found {
            beads: vec![FoundBead {
                id: "yd-1".into(),
                ..Default::default()
            }],
            crew: vec![name("assembly")],
            ..Default::default()
        };
        let heads = |found: &Found, depth| {
            groups(found, depth, "")
                .iter()
                .map(|(head, rows)| (*head, rows.iter().map(label).collect::<Vec<_>>().join("|")))
                .collect::<Vec<_>>()
        };
        let further = |words: &str| (None, words.to_string());
        let kinds = [
            (Some("Open Beads"), "yd-1 ".to_string()),
            (Some("Crew"), "assembly".to_string()),
        ];
        for (depth, last) in [
            (Depth::Quick, Some("Search Inside Beads")),
            (Depth::Inside, Some("Search Inside Older Closed Beads Too")),
            (Depth::Every, None),
        ] {
            let last: Vec<_> = last.map(further).into_iter().collect();
            assert_eq!(
                heads(&found, depth),
                [kinds.to_vec(), last.clone()].concat()
            );
            assert_eq!(heads(&Found::default(), depth), last);
        }
    }

    /// Open beads stand before done ones, each in the yard's order. A done
    /// bead leads where the words are its id or an end of it, long enough
    /// for the yard to have answered it first for that.
    #[test]
    fn open_beads_stand_before_done_ones_but_for_one_found_by_its_id() {
        let heads = |beads: &[(&str, &str)], words| {
            let beads = beads.iter().map(|(id, status)| FoundBead {
                id: id.to_string(),
                status: status.to_string(),
                ..Default::default()
            });
            let found = Found {
                beads: beads.collect(),
                ..Default::default()
            };
            groups(&found, Depth::Every, words)
                .iter()
                .map(|(head, rows)| {
                    let ids: Vec<_> = rows.iter().map(|row| label(row).trim().into()).collect();
                    (head.unwrap(), ids)
                })
                .collect::<Vec<(_, Vec<String>)>>()
        };
        let of = |head, ids: &[&str]| (head, ids.iter().map(|id| id.to_string()).collect());
        let open = of("Open Beads", &["yd-b2k7", "yd-d4m9"]);
        let done = of("Done Beads", &["Yd-a1x3", "yd-c3f8"]);
        let mixed = [
            ("Yd-a1x3", "closed"),
            ("yd-b2k7", "open"),
            ("yd-c3f8", "closed"),
            ("yd-d4m9", "open"),
        ];
        for (words, done_leads) in [
            ("yd-a1x3", true),
            (" YD-A1X3 ", true),
            ("1x3", true),
            ("x3", false),
            ("a1x", false),
            ("yd a1x3", false),
            // Another bead's than the yard's first.
            ("yd-c3f8", false),
            ("", false),
        ] {
            let want = match done_leads {
                true => [done.clone(), open.clone()],
                false => [open.clone(), done.clone()],
            };
            assert_eq!(heads(&mixed, words), want, "{words:?}");
        }
        assert_eq!(heads(&mixed[..1], "x"), [of("Done Beads", &["Yd-a1x3"])]);
        assert_eq!(heads(&mixed[1..2], "x"), [of("Open Beads", &["yd-b2k7"])]);
    }

    #[test]
    fn the_words_are_marked_wherever_they_stand() {
        for (text, words, want) in [
            ("Proof the notes", "notes proof", &["Proof", "notes"][..]),
            ("Notes on notes", "notes", &["Notes", "notes"]),
            // One in the other, one over the other's end, and side by side.
            ("The timetable", "timetable table", &["timetable"]),
            ("The timetable", "timet metab", &["timetab"]),
            ("The timetable", "time table", &["timetable"]),
            ("ANANAS", "ana", &["ANANA"]),
            ("Über die Brücke", "über CKE", &["Über", "cke"]),
            // Its lower case is two characters and a byte more.
            ("İstanbul line", "istanbul", &["İstanbul"]),
            ("Aİ line", "line", &["line"]),
            ("駅の案内", "案", &["案"]),
            ("Proof the notes", "funicular", &[]),
            ("no", "notes", &[]),
            ("Proof the notes", " ", &[]),
            ("", "notes", &[]),
        ] {
            let ranges = marks(text, words);
            let marked: Vec<_> = ranges.iter().map(|at| &text[at.clone()]).collect();
            assert_eq!(marked, want, "{words:?} in {text:?}");
        }
        assert_eq!(marks("Aİ line", "line").first(), Some(&(4..8)));
    }

    #[test]
    fn the_quiet_lines_say_what_the_rows_do_not() {
        let said = |beads: usize, more, cut| {
            found_lines(&Found {
                beads: vec![FoundBead::default(); beads],
                more,
                cut,
                ..Default::default()
            })
        };
        assert_eq!(said(0, 0, false), [NOTHING]);
        assert_eq!(said(0, 0, true), [NOTHING, CUT]);
        assert!(said(3, 0, false).is_empty());
        assert_eq!(said(3, 1, false), ["1 more bead matches."]);
        assert_eq!(said(3, 12, true), ["12 more beads match.", CUT]);
    }

    #[test]
    fn a_bead_says_where_its_word_stands() {
        for (place, words) in [
            ("text", Some("in the text")),
            ("note", Some("in a note")),
            ("", None),
        ] {
            let bead: FoundBead =
                serde_json::from_value(serde_json::json!({"id": "yd-1", "in": place})).unwrap();
            assert_eq!(inside(&bead), words);
        }
    }
}
