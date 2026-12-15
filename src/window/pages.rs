//! The Pages sheet: the pages agents published for the window's own user
//! (`yardr page publish`), a list newest first in the list column and the
//! chosen page beside it. A page is a bead of the yard: its notes with files
//! are its versions, oldest first, and its notes with none its comments,
//! which the note box under it adds to by `AddNote`, with no files.
//!
//! A version's page opens in the browser on the yard's web view, and only
//! where the view acts as the window's own user (`view.as` of its
//! `/health`): the view serves a page to that user alone, and footplate
//! never opens one for another, mints no token and signs no URL. Anywhere
//! else Open stands disabled with the line that says how to make it open.
//! A version's images draw as a note's do, and its other files open for
//! download as a note's do. A window that reaches its yard through the edge
//! lists and reads pages as one on the yard's machine does: the yard serves
//! a paired device the pages its user may read, with their versions and
//! files.

use gpui::{
    AnyElement, AppContext as _, Context, Div, Entity, Focusable as _, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px,
    rems,
};
use gpui_kit::component::{
    Disableable as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    input::{Enter, InputEvent, TextareaState},
    tooltip::Tooltip,
};

use super::Footplate;
use super::chrome::row_shell;
use super::metrics::{RAIL_LABEL, RAIL_TILE};
use super::providers::{PANE_HEAD, meta_line, quiet};
use super::ui::{kit_link, set_textarea_value, textarea as kit_textarea};
use crate::api::{Address, Bead, BeadNote, BlobRef, PageRow};
use crate::model::{self, Model};
use crate::theme::{Palette, TYPE_BODY, TYPE_LABEL, TYPE_META, TYPE_TITLE};

/// What an empty list says.
pub(crate) const EMPTY: &str = "No pages yet. An agent publishes one with yardr page publish.";

/// The help line under Open: a browser that never had the view's cookie is
/// answered a missing page by the yard, and the address the view printed
/// as it started gives it one.
pub(crate) const FIRST_TIME: &str = "The first time, open the address yardr web serve printed.";

/// What a page the yard does not answer for the window's user says: one
/// private to another is missing to them, as one that is not there.
pub(crate) const MISSING: &str = "This page is missing.";

/// Whether a page opens in the browser from the view that acts as
/// `view_as` (`view.as` of its `/health`; None where there is no view or
/// nothing answered), for the window's user `me`, and else the line that
/// says how it would. Only the view's own user is served the page there,
/// so the window opens none for another: an empty `as` is a view of
/// logins, or one started without `--as`, and it opens nothing.
pub(crate) fn open_gate(view_as: Option<&str>, me: &str) -> Result<(), String> {
    match view_as.unwrap_or_default() {
        "" => Err(format!(
            "Start the view with yardr web serve --as {me} to open pages"
        )),
        who if who == me => Ok(()),
        who => Err(format!("Open this as {who} in the yard's view")),
    }
}

/// The rows newest publication first, whatever order they came in; rows
/// published at the same time keep the order the yard gave them.
pub(crate) fn newest_first(mut rows: Vec<PageRow>) -> Vec<PageRow> {
    let at = |row: &PageRow| chrono::DateTime::parse_from_rfc3339(&row.published_at).ok();
    rows.sort_by_key(|row| std::cmp::Reverse(at(row)));
    rows
}

/// A page's versions: its notes that carry files, oldest first. The last is
/// the current one.
pub(crate) fn versions(page: &Bead) -> Vec<&BeadNote> {
    page.notes.iter().filter(|n| !n.files.is_empty()).collect()
}

/// A page's comments: its notes that carry no files, oldest first.
pub(crate) fn comments(page: &Bead) -> Vec<&BeadNote> {
    page.notes
        .iter()
        .filter(|n| n.files.is_empty() && !n.text.trim().is_empty())
        .collect()
}

/// Who a page is for, as its head says it: an empty originator reads as the
/// yard's operator.
pub(crate) fn for_words(originator: &str) -> String {
    match originator {
        "" => "for the yard's operator".to_string(),
        who => format!("for {who}"),
    }
}

/// A version's line in the list of versions and under a row: its number,
/// who published it and when.
pub(crate) fn version_words(number: usize, author: &str, at: &str) -> String {
    let when = model::clock(at, &chrono::Local);
    [format!("v{number}"), author.to_string(), when]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

/// The list as the yard last answered it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum Listed {
    #[default]
    Asking,
    Rows(Vec<PageRow>),
    /// The yard refused, or did not answer: its words.
    Failed(String),
}

/// The page shown, as the yard last answered for it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Read {
    Asking,
    Here(Box<Bead>),
    /// The yard has none of that id for the window's user.
    Missing,
    Failed(String),
}

/// Who the web view acts as, as its `/health` was last asked.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum ViewAs {
    #[default]
    Unasked,
    /// Asked at this base address, with no answer yet.
    Asking(String),
    /// Answered at this base address: `view.as`, or None where nothing
    /// answered as a view.
    Read(String, Option<String>),
}

/// What the Pages sheet keeps beside the model, for the run of the window.
#[derive(Default)]
pub(crate) struct Pages {
    /// The sheet stands where the conversation is.
    pub(crate) open: bool,
    pub(crate) list: Listed,
    /// The page picked in the list; none is the first listed.
    pub(crate) picked: Option<String>,
    /// The page shown, by its id, as it was read.
    pub(crate) page: Option<(String, Read)>,
    /// The version picked among the shown page's, by its number from 1;
    /// none is the current one.
    pub(crate) version: Option<usize>,
    pub(crate) view_as: ViewAs,
    /// The note box under the page.
    pub(crate) comment: Option<Entity<TextareaState>>,
    /// A comment is with the yard: no second goes after it.
    pub(crate) sending: bool,
    /// Why the last comment did not go, with its words still in the box.
    pub(crate) said: Option<String>,
}

impl Footplate {
    /// Whether the Pages sheet stands where the conversation is: it was
    /// opened, and a yard answers.
    pub(crate) fn pages_shown(&self) -> bool {
        self.pages.open && self.model.is_some() && self.down.is_none() && self.first_run.is_none()
    }

    /// Shows the Pages sheet where the conversation is, or what was open
    /// again. Opening it reads the list and asks the web view who it acts
    /// as; one sheet stands at a time, so the settings and the Yard view
    /// shut.
    pub(crate) fn toggle_pages(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.shut_menu();
        let opening = !self.pages_shown();
        if opening && (self.model.is_none() || self.down.is_some()) {
            return;
        }
        self.pages.open = opening;
        self.settings_open = false;
        self.agents_open = false;
        self.sheet_changed(cx);
        if opening {
            self.pages_box(window, cx);
            self.read_pages(cx);
            self.pages.view_as = ViewAs::Unasked;
            self.ask_view_as(cx);
        }
        let focus = match self.model.as_ref().and_then(|m| m.selected_conversation()) {
            Some(_) if !self.sheet_open() => self.line.focus_handle(cx),
            _ => self.focus.clone(),
        };
        window.focus(&focus, cx);
        cx.notify();
    }

    /// Makes the note box under the page, where the sheet stands and has
    /// none yet: as the sheet opens, and as a frame is drawn, since a shot
    /// opens the sheet with no window at hand.
    pub(crate) fn pages_box(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.pages.open || self.pages.comment.is_some() {
            return;
        }
        let comment = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 6)
                .submit_on_enter(true)
                .placeholder("Comment on this page…")
        });
        cx.subscribe_in(
            &comment,
            window,
            |this, _, event: &InputEvent, _, cx| match event {
                InputEvent::PressEnter {
                    secondary: false,
                    shift: false,
                } => this.send_comment(cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            },
        )
        .detach();
        self.pages.comment = Some(comment);
    }

    /// Reads the list again, and the page shown with it.
    pub(crate) fn read_pages(&mut self, cx: &mut Context<Self>) {
        if matches!(self.pages.list, Listed::Failed(_)) {
            self.pages.list = Listed::Asking;
        }
        self.ask(
            cx,
            |client, me| client.pages(me),
            |this, answer, cx| {
                this.pages.list = match answer {
                    Ok(rows) => Listed::Rows(newest_first(rows)),
                    Err(err) => Listed::Failed(err.to_string()),
                };
                if let Some(id) = this.page_shown() {
                    let stale = this.pages.page.as_ref().is_none_or(|(at, _)| at != &id);
                    if stale {
                        this.read_page(id, cx);
                    }
                }
                cx.notify();
            },
        );
        if let Some((id, _)) = self.pages.page.clone() {
            self.read_page(id, cx);
        }
    }

    /// The id of the page the sheet shows: the one picked, else the first
    /// listed.
    pub(crate) fn page_shown(&self) -> Option<String> {
        if let Some(picked) = &self.pages.picked {
            return Some(picked.clone());
        }
        match &self.pages.list {
            Listed::Rows(rows) => rows.first().map(|row| row.id.clone()),
            _ => None,
        }
    }

    /// Shows the page `id` beside the list, whether or not the list holds
    /// it, and reads it: one the yard does not answer for the window's user
    /// shows as missing.
    pub(crate) fn open_page(&mut self, id: String, cx: &mut Context<Self>) {
        if self.pages.picked.as_ref() != Some(&id) {
            self.pages.version = None;
            self.pages.said = None;
        }
        self.pages.picked = Some(id.clone());
        self.read_page(id, cx);
        cx.notify();
    }

    /// Reads the page `id` as the window's user may: the yard answers one
    /// they may not read as missing.
    fn read_page(&mut self, id: String, cx: &mut Context<Self>) {
        let here = matches!(&self.pages.page, Some((at, Read::Here(_))) if at == &id);
        if !here {
            self.pages.page = Some((id.clone(), Read::Asking));
        }
        let asked = id.clone();
        self.ask(
            cx,
            move |client, me| client.page(&asked, me),
            move |this, answer, cx| {
                if this.page_shown().as_ref() != Some(&id) {
                    return;
                }
                let read = match answer {
                    Ok(bead) => Read::Here(Box::new(bead)),
                    Err(err) if err.not_found() => Read::Missing,
                    Err(err) => Read::Failed(err.to_string()),
                };
                this.pages.page = Some((id, read));
                this.page_pictures(cx);
                cx.notify();
            },
        );
    }

    /// The page shown, where it was read.
    fn page_read(&self) -> Option<&Bead> {
        let id = self.page_shown()?;
        match &self.pages.page {
            Some((at, Read::Here(bead))) if at == &id => Some(bead),
            _ => None,
        }
    }

    /// The version shown of the page `page`: the one picked, else the
    /// current, with its number from 1.
    fn version_shown<'a>(&self, page: &'a Bead) -> Option<(usize, &'a BeadNote)> {
        let all = versions(page);
        let n = self
            .pages
            .version
            .filter(|n| (1..=all.len()).contains(n))
            .unwrap_or(all.len());
        all.get(n.checked_sub(1)?).map(|note| (n, *note))
    }

    /// Shows the version `n` of the shown page.
    pub(crate) fn pick_version(&mut self, n: usize, cx: &mut Context<Self>) {
        self.pages.version = Some(n);
        self.page_pictures(cx);
        cx.notify();
    }

    /// Asks the yard for the images of the version shown it was not asked
    /// for yet, as a note's are, and the web view whether it answers, which
    /// a file's Open goes by.
    fn page_pictures(&mut self, cx: &mut Context<Self>) {
        let hashes: Vec<String> = self
            .page_read()
            .and_then(|page| self.version_shown(page))
            .map(|(_, note)| {
                note.files
                    .iter()
                    .filter(|file| model::is_image(file) && file.not_taken.is_empty())
                    .map(|file| file.hash.clone())
                    .filter(|hash| !self.images.contains_key(hash))
                    .collect()
            })
            .unwrap_or_default();
        for hash in hashes {
            self.images.insert(hash.clone(), super::Picture::Asked);
            self.ask(
                cx,
                {
                    let hash = hash.clone();
                    move |client, _| client.blob(&hash)
                },
                move |this, answer, cx| {
                    let picture = super::Picture::of(&hash, answer);
                    this.images.insert(hash, picture);
                    cx.notify();
                },
            );
        }
        self.view_probe(cx);
    }

    /// Asks the web view at the shown yard's base address who it acts as,
    /// once for each address. Off the window's thread, as a call; where the
    /// yard has no view nothing is asked.
    pub(crate) fn ask_view_as(&mut self, cx: &mut Context<Self>) {
        let Some(base) = self.view_base() else {
            return;
        };
        match &self.pages.view_as {
            ViewAs::Asking(at) | ViewAs::Read(at, _) if at == &base => return,
            _ => {}
        }
        // The shots pose a view that acts as the window's own user, or as
        // the user the shot names, with no view to ask. A debug build's alone.
        #[cfg(debug_assertions)]
        if let Some(acts_as) = shot_view_as() {
            self.pages.view_as = ViewAs::Read(base, Some(acts_as));
            return;
        }
        self.pages.view_as = ViewAs::Asking(base.clone());
        cx.spawn(async move |this, cx| {
            let asked = base.clone();
            let acts_as = cx
                .background_executor()
                .spawn(async move { super::rail::acts_as(&Address::parse_view(&asked).ok()?) })
                .await;
            this.update(cx, |this, cx| {
                if matches!(&this.pages.view_as, ViewAs::Asking(at) if at == &base) {
                    this.pages.view_as = ViewAs::Read(base, acts_as);
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// Whether a page opens now, and else the line that says how it would:
    /// none while the view is asked.
    pub(crate) fn page_gate(&self) -> Option<Result<(), String>> {
        let me = self.model.as_ref().map(Model::me).unwrap_or_default();
        let Some(base) = self.view_base() else {
            return Some(open_gate(None, me));
        };
        match &self.pages.view_as {
            ViewAs::Read(at, acts_as) if at == &base => Some(open_gate(acts_as.as_deref(), me)),
            _ => None,
        }
    }

    /// The browser's URL for the page file `hash` on the web view: the
    /// inert page at `/blobs/<hash>`, never the run base's. None where the
    /// gate holds it, and for a hash that is no hex.
    pub(crate) fn page_open_url(&self, hash: &str) -> Option<String> {
        self.page_gate()?.ok()?;
        Address::parse_view(&self.view_base()?).ok()?.page_url(hash)
    }

    /// Sends what the note box holds as a comment on the page shown: one
    /// note with no files. The yard takes it to whoever published the page.
    /// What it refuses stays in the box, with its words under it.
    pub(crate) fn send_comment(&mut self, cx: &mut Context<Self>) {
        let Some(field) = self.pages.comment.clone() else {
            return;
        };
        let words = field.read(cx).value().trim().to_string();
        let Some(id) = self.page_read().map(|page| page.id.clone()) else {
            return;
        };
        if words.is_empty() || self.pages.sending {
            return;
        }
        self.pages.sending = true;
        self.pages.said = None;
        let (bead, text) = (id.clone(), words.clone());
        self.ask(
            cx,
            move |client, me| client.add_note(&bead, &text, me, &[]),
            move |this, answer, cx| {
                this.pages.sending = false;
                match answer {
                    Ok(()) => {
                        if let Some(field) = this.pages.comment.clone() {
                            set_textarea_value(this.handle, &field, String::new(), cx);
                        }
                        if this.page_shown().as_ref() == Some(&id) {
                            this.read_page(id, cx);
                        }
                    }
                    Err(err) => this.pages.said = Some(format!("not sent: {err}")),
                }
                cx.notify();
            },
        );
        cx.notify();
    }

    /// The rail's Pages, over the Yard: its word alone, as the Yard's is,
    /// for a window whose yard answers.
    pub(crate) fn pages_tile(&self, palette: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("pages")
            .debug_selector(|| "pages tile".to_string())
            .w(px(RAIL_TILE))
            .rounded_md()
            .flex()
            .items_center()
            .justify_center()
            .py_1()
            .mt_1()
            .when(self.pages_shown(), |el| el.bg(palette.open))
            .cursor_pointer()
            .hover(|style| style.bg(palette.hover))
            .on_click(cx.listener(|this, _, window, cx| this.toggle_pages(window, cx)))
            .tooltip(|window, cx| {
                Tooltip::new(format!("Pages ({}+shift+p)", super::keys::SECONDARY))
                    .build(window, cx)
            })
            .child(
                div()
                    .debug_selector(|| "pages tile label".to_string())
                    .flex_none()
                    .text_size(px(RAIL_LABEL))
                    .text_color(palette.faint)
                    .child("Pages"),
            )
    }

    /// The sheet: the list column, and the page shown beside it.
    pub(crate) fn pages_view(
        &self,
        palette: Palette,
        top: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let list = self.pages_list(palette, cx);
        vec![
            self.column(list, palette, top, window, cx)
                .into_any_element(),
            self.page_pane(palette, cx).into_any_element(),
        ]
    }

    /// The list column's body: a row for each page, newest first, its title
    /// over its version's line, `shared` at its right where it is; the page
    /// shown filled.
    fn pages_list(&self, palette: Palette, cx: &mut Context<Self>) -> Div {
        let shown = self.page_shown();
        let body = div()
            .id("pages rows")
            .debug_selector(|| "pages rows".to_string())
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .py_1();
        let body = match &self.pages.list {
            Listed::Asking => body.child(div().px_3().py_2().child(quiet(
                "pages asking",
                "reading…".to_string(),
                palette,
            ))),
            Listed::Failed(why) => body.child(div().px_3().py_2().child(quiet(
                "pages failed",
                why.clone(),
                palette,
            ))),
            Listed::Rows(rows) if rows.is_empty() => body.child(div().px_3().py_2().child(quiet(
                "pages empty",
                EMPTY.to_string(),
                palette,
            ))),
            Listed::Rows(rows) => body.children(rows.iter().map(|row| {
                let id = row.id.clone();
                let line = version_words(row.version as usize, &row.author, &row.published_at);
                row_shell(
                    format!("page row {}", row.id),
                    shown.as_ref() == Some(&row.id),
                    palette,
                )
                .on_click(cx.listener(move |this, _, _, cx| this.open_page(id.clone(), cx)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(rems(TYPE_LABEL))
                                .font_weight(FontWeight::MEDIUM)
                                .min_w_0()
                                .overflow_hidden()
                                .truncate()
                                .child(row.title.clone()),
                        )
                        .child(meta_line(line, palette).truncate()),
                )
                .when(row.shared, |el| {
                    let id = row.id.clone();
                    el.child(
                        meta_line("shared".to_string(), palette)
                            .debug_selector(move || format!("page shared {id}"))
                            .flex_none(),
                    )
                })
            })),
        };
        div().flex_1().min_h_0().flex().flex_col().child(body)
    }

    /// The page shown: its head (title, who it is for, where it came from),
    /// the version shown's files, the list of versions, the comments and the
    /// note box.
    fn page_pane(&self, palette: Palette, cx: &mut Context<Self>) -> Div {
        let frame = div()
            .debug_selector(|| "pages content".to_string())
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col();
        let head = |title: String| {
            div()
                .h(px(PANE_HEAD))
                .flex_none()
                .flex()
                .items_center()
                .gap_2()
                .px_6()
                .border_b_1()
                .border_color(palette.line)
                .child(
                    div()
                        .debug_selector(|| "page title".to_string())
                        .min_w_0()
                        .truncate()
                        .text_size(rems(TYPE_TITLE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
        };
        let body = div()
            .id("page body")
            .debug_selector(|| "page body".to_string())
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px_6()
            .py_5()
            .flex()
            .flex_col()
            .gap_5();
        let Some(id) = self.page_shown() else {
            return frame.child(head("Pages".to_string()));
        };
        let read = match &self.pages.page {
            Some((at, read)) if at == &id => Some(read),
            _ => None,
        };
        let page = match read {
            Some(Read::Here(page)) => page,
            Some(Read::Missing) => {
                return frame.child(head(id.clone())).child(body.child(quiet(
                    "page missing",
                    MISSING.to_string(),
                    palette,
                )));
            }
            Some(Read::Failed(why)) => {
                return frame.child(head(id.clone())).child(body.child(quiet(
                    "page failed",
                    why.clone(),
                    palette,
                )));
            }
            Some(Read::Asking) | None => {
                return frame.child(head(id.clone())).child(body.child(quiet(
                    "page asking",
                    "reading…".to_string(),
                    palette,
                )));
            }
        };
        let row = match &self.pages.list {
            Listed::Rows(rows) => rows.iter().find(|row| row.id == page.id),
            _ => None,
        };
        let originator = row.map(|row| row.originator.as_str()).unwrap_or_default();
        let title = match page.title.is_empty() {
            true => page.id.clone(),
            false => page.title.clone(),
        };
        let mut about = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .text_size(rems(TYPE_META))
            .text_color(palette.faint)
            .child(
                div()
                    .debug_selector(|| "page for".to_string())
                    .child(for_words(originator)),
            );
        if row.is_some_and(|row| row.shared) {
            about = about.child("·").child("shared");
        }
        if !page.page_from.is_empty() {
            about = about.child("·").child("from");
            let url = self
                .view_base()
                .and_then(|base| Address::parse_view(&base).ok())
                .and_then(|view| view.bead_url(&page.page_from));
            about = match url {
                Some(url) => {
                    let open = self.means.open.clone();
                    about.child(
                        kit_link("page from".to_string(), page.page_from.clone())
                            .on_click(move |_, _, cx| (open)(&url, cx)),
                    )
                }
                None => about.child(
                    div()
                        .debug_selector(|| "page from".to_string())
                        .child(page.page_from.clone()),
                ),
            };
        }
        let all = versions(page);
        let shown = self.version_shown(page);
        let mut body = body.child(about);
        // The version shown: its words, then its files: the page with Open,
        // its images drawn, its other files with theirs.
        if let Some((n, note)) = shown {
            let mut files = div()
                .debug_selector(move || format!("page version {n}"))
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .text_size(rems(TYPE_LABEL))
                        .font_weight(FontWeight::MEDIUM)
                        .child(match n == all.len() {
                            true => format!("Version {n}, current"),
                            false => format!("Version {n}"),
                        }),
                );
            if !note.text.trim().is_empty() {
                files = files.child(
                    div()
                        .text_size(rems(TYPE_BODY))
                        .child(note.text.trim().to_string()),
                );
            }
            for file in &note.files {
                files = files.child(match model::is_page(file) && file.not_taken.is_empty() {
                    true => self.page_open_row(file, palette).into_any_element(),
                    false => self
                        .picture(file, false, false, palette, cx)
                        .into_any_element(),
                });
            }
            body = body.child(files);
        } else {
            body = body.child(quiet(
                "page no version",
                "no version is published yet".to_string(),
                palette,
            ));
        }
        // Every version, newest first, any of them shown on a press.
        if all.len() > 1 {
            let picked = shown.map(|(n, _)| n);
            let mut list = div().flex().flex_col().gap_0p5().child(
                div()
                    .text_size(rems(TYPE_LABEL))
                    .font_weight(FontWeight::MEDIUM)
                    .mb_1()
                    .child("Versions"),
            );
            for (i, note) in all.iter().enumerate().rev() {
                let n = i + 1;
                list = list.child(
                    row_shell(format!("page pick {n}"), picked == Some(n), palette)
                        .mx_0()
                        // The hand says a version can be picked: the row is
                        // quiet text otherwise.
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| this.pick_version(n, cx)))
                        .child(meta_line(version_words(n, &note.author, &note.at), palette)),
                );
            }
            body = body.child(list);
        }
        // The comments, oldest first, then the note box.
        let said = comments(page);
        let mut talk = div().flex().flex_col().gap_3().child(
            div()
                .text_size(rems(TYPE_LABEL))
                .font_weight(FontWeight::MEDIUM)
                .child("Comments"),
        );
        for note in said {
            let seq = note.seq;
            let who = [note.author.clone(), model::clock(&note.at, &chrono::Local)]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" · ");
            talk = talk.child(
                div()
                    .debug_selector(move || format!("page comment {seq}"))
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(meta_line(who, palette))
                    .child(
                        div()
                            .text_size(rems(TYPE_BODY))
                            .child(note.text.trim().to_string()),
                    ),
            );
        }
        if let Some(field) = &self.pages.comment {
            let typed = !field.read(cx).value().trim().is_empty();
            talk = talk.child(
                div()
                    .flex()
                    .items_end()
                    .gap_2()
                    .child(
                        div()
                            .debug_selector(|| "page comment box".to_string())
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            // `TextareaState::submit_on_enter` propagates
                            // `Enter` after `PressEnter`: eaten here, so no
                            // line break is typed.
                            .on_action(|_: &Enter, _, _| {})
                            .child(kit_textarea(field)),
                    )
                    .child(
                        Button::new("page comment send")
                            .debug_selector(|| "page comment send".to_string())
                            .small()
                            .tab_stop(false)
                            .primary()
                            .label("Comment")
                            .disabled(!typed || self.pages.sending)
                            .on_click(cx.listener(|this, _, _, cx| this.send_comment(cx))),
                    ),
            );
            if let Some(why) = &self.pages.said {
                talk = talk.child(quiet("page comment said", why.clone(), palette));
            }
        }
        frame.child(head(title)).child(body.child(talk))
    }

    /// The version's page: its size, and Open, which hands the browser the
    /// inert page on the web view where the view acts as the window's own
    /// user. Anywhere else Open stands disabled, with the line that says
    /// how it would open; where it opens, the help line under it says what
    /// a browser without the view's cookie needs. While the view is asked
    /// Open stands disabled with no line.
    fn page_open_row(&self, file: &BlobRef, palette: Palette) -> Div {
        let hash = file.hash.clone();
        let gate = self.page_gate();
        let url = self.page_open_url(&hash);
        let open = self.means.open.clone();
        let line = match &gate {
            Some(Ok(())) => Some(FIRST_TIME.to_string()),
            Some(Err(why)) => Some(why.clone()),
            None => None,
        };
        let size = match file.name.is_empty() {
            true => format!("page, {}", model::size(file.bytes)),
            false => format!("{}, {}", file.name, model::size(file.bytes)),
        };
        div()
            .debug_selector({
                let hash = hash.clone();
                move || format!("page file {hash}")
            })
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_size(rems(TYPE_BODY))
                            .text_color(palette.faint)
                            .child(size),
                    )
                    .child(
                        Button::new(SharedString::from(format!("page open {hash}")))
                            .debug_selector({
                                let hash = hash.clone();
                                move || format!("page open {hash}")
                            })
                            .small()
                            .tab_stop(false)
                            .outline()
                            .label("Open")
                            .disabled(url.is_none())
                            .on_click(move |_, _, cx| {
                                if let Some(url) = &url {
                                    (open)(url, cx)
                                }
                            }),
                    ),
            )
            .children(line.map(|line| {
                let held = gate.as_ref().is_some_and(Result::is_err);
                meta_line(line, palette).debug_selector(move || match held {
                    true => format!("page held {hash}"),
                    false => format!("page first time {hash}"),
                })
            }))
    }
}

/// The user the Pages shots pose the web view as acting as: the shot's
/// window user, or another where the shot is of Open held. None for any
/// other shot, and where no shot runs.
#[cfg(debug_assertions)]
fn shot_view_as() -> Option<String> {
    match std::env::var("FOOTPLATE_SHOT").as_deref() {
        Ok("pages") => Some("jo".to_string()),
        Ok("pages-held") => Some("mckean".to_string()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: &str, at: &str) -> PageRow {
        PageRow {
            id: id.into(),
            published_at: at.into(),
            ..PageRow::default()
        }
    }

    #[test]
    fn a_page_opens_only_for_the_view_s_own_user() {
        assert_eq!(open_gate(Some("jo"), "jo"), Ok(()));
        assert_eq!(
            open_gate(Some("mckean"), "jo"),
            Err("Open this as mckean in the yard's view".to_string())
        );
        let start = Err("Start the view with yardr web serve --as jo to open pages".to_string());
        // A view of logins says no `as`, and no view says nothing.
        assert_eq!(open_gate(Some(""), "jo"), start);
        assert_eq!(open_gate(None, "jo"), start);
        // A window that knows no user of its own opens nothing.
        assert!(open_gate(Some("jo"), "").is_err());
    }

    #[test]
    fn the_list_stands_newest_first() {
        let rows = vec![
            row("old", "2026-10-08T09:30:00Z"),
            row("new", "2026-12-01T09:30:00Z"),
            row("mid", "2026-11-08T09:30:00+01:00"),
        ];
        let ids: Vec<String> = newest_first(rows).into_iter().map(|r| r.id).collect();
        assert_eq!(ids, ["new", "mid", "old"]);
    }

    #[test]
    fn versions_carry_files_and_comments_carry_none() {
        let file = BlobRef {
            hash: "ab".repeat(32),
            kind: "text/html; charset=utf-8".into(),
            ..BlobRef::default()
        };
        let note = |seq: u64, text: &str, files: Vec<BlobRef>| BeadNote {
            seq,
            kind: "note".into(),
            text: text.into(),
            files,
            ..BeadNote::default()
        };
        let page = Bead {
            notes: vec![
                note(1, "first", vec![file.clone()]),
                note(2, "looks right", vec![]),
                note(3, "second", vec![file]),
                note(4, " ", vec![]),
            ],
            ..Bead::default()
        };
        let seqs = |notes: Vec<&BeadNote>| notes.iter().map(|n| n.seq).collect::<Vec<_>>();
        assert_eq!(seqs(versions(&page)), [1, 3]);
        assert_eq!(seqs(comments(&page)), [2]);
    }

    #[test]
    fn a_page_s_head_says_whom_it_is_for() {
        assert_eq!(for_words("jo"), "for jo");
        assert_eq!(for_words(""), "for the yard's operator");
        assert_eq!(version_words(2, "yardmaster", ""), "v2 · yardmaster");
    }
}
