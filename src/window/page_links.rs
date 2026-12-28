//! A page's outside links in the Pages sheet: the addresses that show the
//! page to whoever holds one, with no account. The fold lists the links that
//! stand, each with Copy where the yard tells its address and Take back, and
//! under them the form that makes another. `pages.rs` places it: in the foot
//! of a page drawn in the window, under Versions where it is not drawn.
//!
//! The yard serves the three calls on its listener alone, so a window on the
//! yard's own machine, over the socket, has no such part. Whether the person
//! may link the page is the yard's to say: the part stands where it answered
//! `LinksOfPage` and nowhere else, and no name or role is compared here.
//!
//! An address is a way in for anyone, so it is never drawn, printed or
//! logged, and is held for one visit to the page ([`PageLinks`]): with the
//! page left, the sheet shut or another yard opened it is gone, and an answer
//! that comes after is dropped.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

use chrono::{DateTime, TimeZone};
use gpui::{
    ClipboardItem, Context, Div, FocusHandle, Focusable as _, InteractiveElement as _,
    ParentElement as _, SharedString, Styled as _, Task, Window, div, prelude::FluentBuilder as _,
    rems,
};
use gpui_kit::component::{
    Disableable as _, Selectable as _, Sizable as _,
    button::{Button, ButtonGroup},
};

use super::Footplate;
use super::pages::versions;
use super::providers::{meta_line, quiet};
use super::ui::{Choice, Picker, SEARCH_AT, select as kit_select, text_measured};
use crate::api::{self, Bead, Client, PageLink};
use crate::model;
use crate::theme::{Palette, TYPE_BODY, TYPE_META};

/// What the fold says of a page nobody outside can open.
const NONE: &str = "No link stands.";

/// What a link lets a person do, right above the button that makes one.
const WARNING: &str = "Anyone who has the address can read the page until it ends, with no account, and can keep a copy.";

/// What stands under a link made here whose address the yard's list does not
/// tell: a yard from before it kept addresses.
const ONCE: &str = "It is shown this once. Copy it now.";

/// What the form says where making a link ended with no answer: the yard may
/// have made it, and nothing is sent again by itself.
const UNANSWERED: &str = "The yard did not answer. If a new link is in the list, take it back.";

/// The days a link can be made to stand for; the yard takes 1 to 30, and
/// [`DAYS`] is picked first, as the yard's own.
const TERMS: [u64; 3] = [1, 7, 30];
const DAYS: u64 = 7;

/// How long Copy reads `Copied`.
const COPIED: Duration = Duration::from_millis(1500);

/// The room the version's list takes in the form, least and most, in rems.
const VERSIONS_LEAST: f32 = 12.;
const VERSIONS_MOST: f32 = 18.;

/// The least a row's Copy takes, in rems, so that the row stands still as it
/// comes to read `Copied`.
const COPY_LEAST: f32 = 4.5;

#[derive(Clone, PartialEq, Eq, Hash)]
enum Control {
    Copy(String),
    End(String),
    Days(u64),
    Make,
}

/// One visit to a page: its links as the yard last said them, and what the
/// person does with them. It is made anew for another page, and with it goes
/// every address it held. It has no `Debug`.
pub(crate) struct PageLinks {
    /// The page visited, by its id; empty where none is.
    page: String,
    /// This visit's token: the answer to a call of another is dropped.
    visit: Rc<()>,
    /// The fold's focus group and its keyboard-act controls.
    group_focus: Option<FocusHandle>,
    controls: HashMap<Control, FocusHandle>,
    /// The links that stand, first made first; none until the yard answered,
    /// and where it refused, and then no part is drawn.
    list: Option<Vec<PageLink>>,
    /// How many times the list was asked for: an answer to any but the
    /// newest is dropped, since it may not have what was done since.
    reads: u64,
    /// The links made on this visit, as the yard answered them, each with
    /// its address: a yard whose list tells none tells it this once.
    made: Vec<PageLink>,
    /// The version the next link shows, 0 for the current and later ones.
    version: u64,
    days: u64,
    /// A link is being made: no second call goes after it.
    making: bool,
    /// The links a Take back is out for.
    ending: HashSet<String>,
    /// The link whose Copy reads `Copied`, and the wait that ends it.
    copied: Option<(String, Task<()>)>,
    /// Why the last link was not made.
    make_said: Option<String>,
    /// Why the link named was not taken back: said while it stands.
    end_said: Option<(String, String)>,
    /// The form's list of versions, while the fold is open.
    picker: Option<Picker>,
}

impl Default for PageLinks {
    fn default() -> Self {
        Self {
            page: String::new(),
            visit: Rc::new(()),
            group_focus: None,
            controls: HashMap::new(),
            list: None,
            reads: 0,
            made: Vec::new(),
            version: 0,
            days: DAYS,
            making: false,
            ending: HashSet::new(),
            copied: None,
            make_said: None,
            end_said: None,
            picker: None,
        }
    }
}

impl PageLinks {
    /// Whether the keyboard is in the fold or one of its controls.
    pub(crate) fn controls_focused(&self, window: &Window, cx: &gpui::App) -> bool {
        self.group_focus
            .as_ref()
            .is_some_and(|focus| focus.contains_focused(window, cx))
    }

    /// Whether one of the fold's buttons has the focus for its keyboard act.
    pub(crate) fn button_focused(&self, window: &Window) -> bool {
        self.controls.values().any(|focus| focus.is_focused(window))
    }

    /// Whether Tab first reached the first link action.
    #[cfg(test)]
    pub(crate) fn first_focused(&self, window: &Window) -> bool {
        self.first_control()
            .and_then(|control| self.controls.get(&control))
            .is_some_and(|focus| focus.is_focused(window))
    }

    /// Sends Tab from outside the fold to its first link action.
    pub(crate) fn focus_first(&self, window: &mut Window, cx: &mut Context<Footplate>) -> bool {
        let focus = self
            .first_control()
            .and_then(|control| self.controls.get(&control).cloned())
            .or_else(|| {
                self.picker
                    .as_ref()
                    .map(|picker| picker.state.focus_handle(cx))
            });
        let Some(focus) = focus else {
            return false;
        };
        window.focus(&focus, cx);
        cx.notify();
        true
    }

    fn first_control(&self) -> Option<Control> {
        for link in self.list.as_ref()? {
            if self.address(&link.id).is_some() {
                return Some(Control::Copy(link.id.clone()));
            }
            if !self.ending.contains(&link.id) {
                return Some(Control::End(link.id.clone()));
            }
        }
        None
    }

    fn sync_control_focuses(&mut self, cx: &mut Context<Footplate>) {
        let mut controls = HashSet::new();
        if let Some(list) = &self.list {
            for link in list {
                if self.address(&link.id).is_some() {
                    controls.insert(Control::Copy(link.id.clone()));
                }
                if !self.ending.contains(&link.id) {
                    controls.insert(Control::End(link.id.clone()));
                }
            }
            controls.extend(TERMS.into_iter().map(Control::Days));
            if !self.making {
                controls.insert(Control::Make);
            }
        }
        self.controls
            .retain(|control, _| controls.contains(control));
        for control in controls {
            self.controls
                .entry(control)
                .or_insert_with(|| cx.focus_handle());
        }
    }

    fn focused_control(&self, window: &Window) -> Option<Control> {
        self.controls
            .iter()
            .find(|(_, focus)| focus.is_focused(window))
            .map(|(control, _)| control.clone())
    }

    /// The address of the link `id`, where the yard tells it or told it as
    /// the link was made here.
    fn address(&self, id: &str) -> Option<&str> {
        let listed = self.list.iter().flatten();
        listed
            .chain(&self.made)
            .filter(|link| link.id == id)
            .find_map(|link| link.address.as_deref())
    }

    /// Whether the yard told the address of `link`, as it stands in the
    /// list, only as it was made here.
    fn once(&self, link: &PageLink) -> bool {
        link.address.is_none() && self.address(&link.id).is_some()
    }

    /// Takes in the yard's list. A refusal takes the part and every held
    /// address away; where the yard gave no answer, what it said last stands.
    fn listed(&mut self, answer: api::Result<Vec<PageLink>>) {
        match answer {
            Ok(list) => {
                self.made
                    .retain(|made| list.iter().any(|link| link.id == made.id));
                self.list = Some(list);
            }
            Err(err) if err.passes() => {}
            Err(_) => {
                self.list = None;
                self.made.clear();
                self.controls.clear();
            }
        }
    }

    /// The link just made, which has its row at once.
    fn put(&mut self, link: PageLink) {
        let list = self.list.get_or_insert_default();
        list.retain(|have| have.id != link.id);
        list.push(link.clone());
        self.made.push(link);
    }

    /// The link `id` stands no longer, and its address goes with it.
    fn gone(&mut self, id: &str) {
        if let Some(list) = &mut self.list {
            list.retain(|link| link.id != id);
        }
        self.made.retain(|link| link.id != id);
    }
}

/// What the fold is called: `Outside links (2)`.
pub(crate) fn fold_words(count: usize) -> String {
    format!("Outside links ({count})")
}

/// Which version a link shows.
fn shows_words(version: u64) -> String {
    match version {
        0 => "Follows the current version".to_string(),
        n => format!("Version {n} alone"),
    }
}

/// `until 4 Jan · jo`: the day a link ends and who made it, each left out
/// where the yard says none.
fn until_words<Tz: TimeZone>(link: &PageLink, zone: &Tz) -> String
where
    Tz::Offset: std::fmt::Display,
{
    let until = DateTime::parse_from_rfc3339(&link.expires)
        .map(|at| format!("until {}", at.with_timezone(zone).format("%-d %b")))
        .unwrap_or_default();
    [until, link.by.clone()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

fn days_words(days: u64) -> String {
    match days {
        1 => "1 day".to_string(),
        n => format!("{n} days"),
    }
}

/// The versions a link can show alone, newest first, by the numbers the
/// versions are listed by: those with an HTML file, which is what the yard
/// serves outside.
fn alone(page: &Bead) -> Vec<u64> {
    let all = versions(page).into_iter().zip(1..);
    let mut numbers: Vec<u64> = all
        .filter(|(note, _)| {
            (note.files.iter()).any(|file| model::is_page(file) && file.not_taken.is_empty())
        })
        .map(|(_, n)| n)
        .collect();
    numbers.reverse();
    numbers
}

impl Footplate {
    /// Reads the links of the page `id`, which opens or is read again: a page
    /// other than the one visited begins a visit of its own.
    pub(crate) fn visit_page_links(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.pages.links.page != id {
            self.pages.links = PageLinks {
                page: id.to_string(),
                group_focus: Some(cx.focus_handle()),
                ..PageLinks::default()
            };
        }
        self.read_page_links(cx);
    }

    /// Asks the yard for the links of the page visited. Over the socket
    /// nothing is asked: the yard serves the calls on its listener alone, and
    /// each page opened would leave a failed call in the log.
    fn read_page_links(&mut self, cx: &mut Context<Self>) {
        if !self.client.as_ref().is_some_and(Client::is_remote) {
            return;
        }
        let links = &mut self.pages.links;
        links.reads += 1;
        let (page, visit, read) = (links.page.clone(), links.visit.clone(), links.reads);
        self.ask(
            cx,
            move |client, me| client.links_of_page(&page, me),
            move |this, answer, cx| {
                let links = &mut this.pages.links;
                if Rc::ptr_eq(&links.visit, &visit) && links.reads == read {
                    links.listed(answer);
                    cx.notify();
                }
            },
        );
    }

    /// Keeps the visit in step with the pane at the start of each frame: a
    /// sheet that is shut or shows another page ends it, and a page shown
    /// with none, as one is after the yard was away, begins one. The form's
    /// list of versions stands while the fold is open.
    pub(crate) fn sync_page_links(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shown = self.page_shown().filter(|_| self.pages_shown());
        match shown {
            Some(id) if id != self.pages.links.page => self.visit_page_links(&id, cx),
            None if !self.pages_shown() && !self.pages.links.page.is_empty() => {
                self.pages.links = PageLinks::default();
            }
            _ => {}
        }
        let numbers = (self.page_read())
            .filter(|_| self.pages.links_open && self.pages.links.list.is_some())
            .map(alone);
        let Some(numbers) = numbers else {
            self.pages.links.picker = None;
            self.pages.links.controls.clear();
            return;
        };
        let follows = Choice::new(
            "0",
            "The current version, and later ones",
            "page link version 0",
        );
        let items: Vec<Choice> = std::iter::once(follows)
            .chain(numbers.into_iter().map(|n| {
                Choice::new(
                    n.to_string(),
                    shows_words(n),
                    format!("page link version {n}"),
                )
            }))
            .collect();
        let make = |searchable: bool, window: &mut Window, cx: &mut Context<Self>| {
            let picker = Picker::new(
                searchable,
                |this, version, window, cx| {
                    this.pages.links.version = version.parse().unwrap_or_default();
                    // The page's own keys answer again.
                    window.focus(&this.focus, cx);
                    cx.notify();
                },
                window,
                cx,
            );
            picker.on_open(|_, cx| cx.notify(), cx);
            picker
        };
        let chosen = self.pages.links.version.to_string();
        let mut picker = (self.pages.links.picker.take())
            .unwrap_or_else(|| make(items.len() > SEARCH_AT, window, cx));
        picker.sync(items, &chosen, make, window, cx);
        // Its list floats over the page, which a native view would cover.
        self.pages.choosing |= picker.is_open(cx);
        self.pages.links.picker = Some(picker);
        self.pages.links.sync_control_focuses(cx);
    }

    /// How many links stand on the page shown, where the yard says; none
    /// where there is no part to draw.
    pub(crate) fn page_links_count(&self) -> Option<usize> {
        let links = &self.pages.links;
        let here = self.page_shown().as_ref() == Some(&links.page);
        links.list.as_ref().filter(|_| here).map(Vec::len)
    }

    /// Opens or shuts the fold (`l`), where the part stands.
    pub(crate) fn fold_page_links(&mut self, cx: &mut Context<Self>) {
        if self.page_links_count().is_some() {
            self.pages.links_open = !self.pages.links_open;
            cx.notify();
        }
    }

    /// Activates the focused control from the page's Enter and Space keys.
    pub(crate) fn activate_page_link(&mut self, window: &Window, cx: &mut Context<Self>) {
        let control = self.pages.links.focused_control(window);
        match control {
            Some(Control::Copy(id)) => self.copy_page_link(id, cx),
            Some(Control::End(id)) => self.end_page_link(id, cx),
            Some(Control::Days(days)) => {
                self.pages.links.days = days;
                cx.notify();
            }
            Some(Control::Make) => self.make_page_link(cx),
            None => {}
        }
    }

    /// Copy: the address the visit holds now goes to the clipboard.
    fn copy_page_link(&mut self, id: String, cx: &mut Context<Self>) {
        let Some(address) = self.pages.links.address(&id) else {
            return;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(address.to_string()));
        let over = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(COPIED).await;
            this.update(cx, |this, cx| {
                this.pages.links.copied = None;
                cx.notify();
            })
            .ok();
        });
        self.pages.links.copied = Some((id, over));
        cx.notify();
    }

    /// Make a link: one call for one press, as the form stands. The list is
    /// read again after it, since only a list asked for then says whether the
    /// yard tells the new link's address again, and, where no answer came,
    /// whether it was made.
    pub(crate) fn make_page_link(&mut self, cx: &mut Context<Self>) {
        let links = &mut self.pages.links;
        if links.making || links.list.is_none() {
            return;
        }
        links.making = true;
        links.make_said = None;
        let (page, visit) = (links.page.clone(), links.visit.clone());
        let (version, days) = (links.version, links.days);
        let asked = page.clone();
        self.ask(
            cx,
            move |client, me| client.make_page_link(&asked, version, days, me),
            move |this, answer, cx| {
                if !this.same_visit(&page, &visit, cx) {
                    return;
                }
                let links = &mut this.pages.links;
                links.making = false;
                match answer {
                    Ok(link) => links.put(link),
                    Err(err) if model::answer_lost(&err) => {
                        links.make_said = Some(UNANSWERED.to_string());
                    }
                    Err(err) => links.make_said = Some(err.to_string()),
                }
                this.read_page_links(cx);
                cx.notify();
            },
        );
        cx.notify();
    }

    /// Take back: the link ends at once, and the list is read again whatever
    /// the yard said. A page left meanwhile does not stop it.
    fn end_page_link(&mut self, id: String, cx: &mut Context<Self>) {
        let links = &mut self.pages.links;
        if !links.ending.insert(id.clone()) {
            return;
        }
        links.end_said = None;
        let (page, visit) = (links.page.clone(), links.visit.clone());
        let (asked, link) = (page.clone(), id.clone());
        self.ask(
            cx,
            move |client, me| client.end_page_link(&asked, &link, me),
            move |this, answer, cx| {
                if !this.same_visit(&page, &visit, cx) {
                    return;
                }
                let links = &mut this.pages.links;
                links.ending.remove(&id);
                match answer {
                    Ok(()) => links.gone(&id),
                    Err(err) => links.end_said = Some((id, err.to_string())),
                }
                this.read_page_links(cx);
                cx.notify();
            },
        );
        cx.notify();
    }

    /// Whether the visit `visit` to `page`, which a call was made on, still
    /// stands. Where the page was left and opened again meanwhile the answer
    /// is dropped all the same, and the list read again, since the one the
    /// new visit read may be from before the call.
    fn same_visit(&mut self, page: &str, visit: &Rc<()>, cx: &mut Context<Self>) -> bool {
        let same = Rc::ptr_eq(&self.pages.links.visit, visit);
        if !same && self.pages.links.page == page {
            self.read_page_links(cx);
        }
        same
    }

    /// What the fold opens: the links, first made first, then the form.
    pub(crate) fn page_links_body(&self, palette: Palette, cx: &mut Context<Self>) -> Div {
        let links = &self.pages.links;
        let list = links.list.as_deref().unwrap_or_default();
        let body = div().flex().flex_col().gap_2();
        let body = match list.is_empty() {
            true => body.child(quiet("page links none", NONE.to_string(), palette)),
            false => body.children(
                list.iter()
                    .map(|link| self.page_link_row(link, palette, cx)),
            ),
        };
        body.child(self.page_link_form(palette, cx))
            .when_some(links.group_focus.as_ref(), |body, focus| {
                body.track_focus(focus).tab_stop(false)
            })
    }

    /// One link: which version it shows over when it ends and who made it,
    /// then Copy, where its address is known, and Take back. The buttons go
    /// under the words where the pane is too narrow for both. What the yard
    /// said to its Take back stands under it.
    fn page_link_row(&self, link: &PageLink, palette: Palette, cx: &mut Context<Self>) -> Div {
        let links = &self.pages.links;
        let id = &link.id;
        let copied = links.copied.as_ref().is_some_and(|(at, _)| at == id);
        let button = |act: &str| {
            let name = format!("page link {act} {id}");
            Button::new(SharedString::from(name.clone()))
                .debug_selector(move || name)
                .small()
                .outline()
                .tab_stop(true)
        };
        let address = links.address(id);
        let copy = address.map(|_| {
            let id = id.clone();
            let label = match copied {
                true => "Copied",
                false => "Copy",
            };
            let button = button("copy");
            let button = match links.controls.get(&Control::Copy(id.clone())) {
                Some(focus) => button.track_focus(focus),
                None => button,
            };
            button
                .min_w(rems(COPY_LEAST))
                .child(text_measured(&format!("page link copy {id}"), label))
                .on_click(cx.listener(move |this, _, _, cx| this.copy_page_link(id.clone(), cx)))
        });
        let take_back = {
            let id = id.clone();
            let ending = links.ending.contains(&id);
            let button = button("end").tab_stop(!ending);
            let button = match links.controls.get(&Control::End(id.clone())) {
                Some(focus) => button.track_focus(focus),
                None => button,
            };
            button
                .label("Take back")
                .disabled(ending)
                .on_click(cx.listener(move |this, _, _, cx| this.end_page_link(id.clone(), cx)))
        };
        let said = links.end_said.as_ref().filter(|(at, _)| at == id);
        let name = format!("page link {id}");
        div()
            .debug_selector({
                let name = name.clone();
                move || name
            })
            .flex()
            .flex_col()
            .gap_1()
            .pb_2()
            .border_b_1()
            .border_color(palette.line)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(rems(TYPE_BODY))
                                    .child(text_measured(&name, shows_words(link.version))),
                            )
                            .child(meta_line(until_words(link, &chrono::Local), palette)),
                    )
                    .child(div().flex().gap_2().children(copy).child(take_back)),
            )
            .when(links.once(link), |el| {
                el.child(quiet("page link once", ONCE.to_string(), palette))
            })
            .children(said.map(|(_, why)| said_line("page link end said", why, palette)))
    }

    /// The form: the version, how long the link stands, what it lets a person
    /// do, and the button, which waits while a link is made.
    fn page_link_form(&self, palette: Palette, cx: &mut Context<Self>) -> Div {
        let links = &self.pages.links;
        let terms = ButtonGroup::new("page link days")
            .outline()
            .small()
            .children(TERMS.map(|days| {
                let button = Button::new(SharedString::from(format!("page link days {days}")))
                    .debug_selector(move || format!("page link days {days}"))
                    .label(days_words(days))
                    .selected(links.days == days)
                    .tab_stop(true);
                let button = match links.controls.get(&Control::Days(days)) {
                    Some(focus) => button.track_focus(focus),
                    None => button,
                };
                button.on_click(cx.listener(move |this, _, _, cx| {
                    this.pages.links.days = days;
                    cx.notify();
                }))
            }));
        let label = match links.making {
            true => "Making the link…",
            false => "Make a link",
        };
        div()
            .debug_selector(|| "page link form".to_string())
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .children(links.picker.as_ref().map(|picker| {
                        div()
                            .debug_selector(|| "page link version".to_string())
                            .flex_1()
                            .min_w(rems(VERSIONS_LEAST))
                            .max_w(rems(VERSIONS_MOST))
                            .child(kit_select(picker))
                    }))
                    .child(div().flex_none().child(terms)),
            )
            .child(quiet("page link warning", WARNING.to_string(), palette))
            .child(div().flex().child({
                let button = Button::new("page link make")
                    .debug_selector(|| "page link make".to_string())
                    .small()
                    .outline()
                    .tab_stop(!links.making)
                    .label(label)
                    .disabled(links.making);
                let button = match links.controls.get(&Control::Make) {
                    Some(focus) => button.track_focus(focus),
                    None => button,
                };
                button.on_click(cx.listener(|this, _, _, cx| this.make_page_link(cx)))
            }))
            .children(
                (links.make_said.as_ref())
                    .map(|why| said_line("page link make said", why, palette)),
            )
    }
}

/// What the yard said to an act that did not go, in its own words.
fn said_line(selector: &'static str, why: &str, palette: Palette) -> Div {
    div()
        .debug_selector(move || selector.to_string())
        .text_size(rems(TYPE_META))
        .text_color(palette.warn)
        .child(text_measured(selector, why.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(id: &str, address: Option<&str>) -> PageLink {
        PageLink {
            id: id.into(),
            address: address.map(str::to_string),
            ..PageLink::default()
        }
    }

    fn refused(code: &str) -> api::Error {
        api::Error::Refused {
            code: code.into(),
            message: "no".into(),
        }
    }

    /// What stands after each answer to the list: a refusal takes the part
    /// away, no answer leaves it, and a link made here keeps the address the
    /// yard told once until it is gone from the list.
    #[test]
    fn the_list_stands_as_the_yard_last_said_and_an_address_goes_with_its_link() {
        let mut links = PageLinks::default();
        assert!(links.first_control().is_none());
        links.listed(Ok(Vec::new()));
        assert!(links.first_control().is_none());
        links.listed(Ok(vec![link("a", Some("https://x/a")), link("b", None)]));
        assert_eq!(links.address("a"), Some("https://x/a"));
        assert_eq!(links.address("b"), None);
        for no_answer in [
            refused("away"),
            refused("no_answer"),
            api::Error::Slow {
                idempotent: true,
                sent: true,
            },
        ] {
            links.listed(Err(no_answer));
            assert_eq!(links.list.as_ref().map(Vec::len), Some(2));
        }

        // Made here: its row at once, and no word of once until a list
        // leaves the address out.
        links.put(link("c", Some("https://x/c")));
        let row = |links: &PageLinks, n: usize| links.list.as_ref().unwrap()[n].clone();
        assert_eq!(row(&links, 2).id, "c");
        assert!(!links.once(&row(&links, 2)));
        links.listed(Ok(vec![link("b", None), link("c", None)]));
        assert_eq!(links.address("a"), None);
        assert_eq!(links.address("c"), Some("https://x/c"));
        assert!(links.once(&row(&links, 1)) && !links.once(&row(&links, 0)));
        // A lost list answer keeps the one address the yard told as it made
        // the link; an explicit refusal takes the part and address away.
        links.listed(Err(api::Error::Slow {
            idempotent: true,
            sent: true,
        }));
        assert_eq!(links.address("c"), Some("https://x/c"));
        links.listed(Err(refused("error")));
        assert!(links.list.is_none());
        assert_eq!(links.address("c"), None);
        assert!(links.made.is_empty());

        links.gone("c");
        assert_eq!(links.address("c"), None);
        links.listed(Err(refused("error")));
        assert!(links.list.is_none());
    }

    #[test]
    fn a_link_says_what_it_shows_until_when_and_who_made_it() {
        assert_eq!(shows_words(0), "Follows the current version");
        assert_eq!(shows_words(3), "Version 3 alone");
        let words = |expires: &str, by: &str| {
            let link = PageLink {
                expires: expires.into(),
                by: by.into(),
                ..PageLink::default()
            };
            until_words(&link, &chrono::Utc)
        };
        assert_eq!(words("2027-01-04T09:30:00Z", "jo"), "until 4 Jan · jo");
        assert_eq!(words("", "jo"), "jo");
        assert_eq!(words("2027-01-04T09:30:00Z", ""), "until 4 Jan");
        assert_eq!(TERMS.map(days_words), ["1 day", "7 days", "30 days"]);
        assert_eq!(fold_words(2), "Outside links (2)");
    }
}
