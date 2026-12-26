//! People & Access, the group of the Yard view that says who may reach the
//! yard and what its agents may call: the panes of the Teammates, the Grants
//! and Pair a Phone (`edge.rs` draws that one while the yard is not connected
//! to its edge). They stand over the open row and are none of their own
//! ([`Footplate::show_people`] is the door to them). This file draws them; what their
//! buttons do is `asks.rs`'s (`remove_teammate`, `open_phone_pairing`,
//! `close_phone_pairing`) and the Invite form is `invite.rs`'s.
//!
//! Each pane is a head and one group of rows under column heads said once.
//! What a grant allows, to whom, and the command that takes it back stand in
//! every row: they are what a person reads before they leave it standing. The
//! columns give way to lines under one another where the pane has no room
//! for them, and no word of them is cut.

use gpui::{
    AnyElement, Context, Div, Focusable, Length, Rgba, SharedString, Stateful, Window, div, img,
    prelude::*, px, rems,
};
use gpui_kit::component::{Disableable as _, IconName};

use super::Footplate;
use super::agents::{self, page_group, page_row, share_out};
use super::ask::teammate_role;
use super::asks::{consequence_line, qr_png};
use super::chrome::fault_line;
use super::expanded_text_key;
use super::mend::Mend;
use super::metrics::{FORM_WIDTH, PANE_SIDE, RADIUS_CARD, TABLE_MAX};
use super::providers::counted;
use super::ui::{self, input as kit_input, tip_of, tipped};
use super::words::capital;
use super::yard::YardEntry;
use crate::api;
use crate::model::{self, Model, Selected};
use crate::select;
use crate::theme::{
    LINE_QUESTION, Palette, TYPE_BODY, TYPE_CODE, TYPE_LABEL, TYPE_META, TYPE_QUESTION,
};

/// The room between two cells of a row, in rems.
const CELL_GAP: f32 = 0.75;

/// The columns of the Grants, each its head, its least width in rems and its
/// share of what is over them.
const GRANT_COLUMNS: [(&str, f32, f32); 3] = [
    ("Grant", 8., 1.),
    ("Given To", 10., 1.),
    ("Granted", 13., 1.5),
];

/// The columns of the Teammates.
const TEAMMATE_COLUMNS: [(&str, f32, f32); 4] = [
    ("Name", 10.5, 1.2),
    ("Role", 9.5, 1.),
    ("Status", 9.5, 1.2),
    ("Invited", 9.5, 1.),
];

/// The room a Teammates row keeps for its Remove, in rems.
const REMOVE_ROOM: f32 = 6.;

/// The room of a column's head where it stands beside its cell, in rems.
const HEAD_ROOM: f32 = 5.25;

/// The QR code's side, and the room round it on its white ground, in pixels.
const QR_SIDE: f32 = 240.;
pub(super) const QR_PAD: f32 = 12.;

/// How much of the picture's edge is cut off on each side, in pixels.
const QR_CUT: f32 = 1.;

/// The ground a QR code is read on, white in both looks: a scanner reads
/// dark on light.
pub(super) const QR_GROUND: Rgba = Rgba {
    r: 1.,
    g: 1.,
    b: 1.,
    a: 1.,
};

/// The room inside a group's row in a pane `pane` pixels wide at the text
/// size `rem`, in rems.
pub(super) fn row_room(pane: f32, rem: f32) -> f32 {
    ((pane - 2. * PANE_SIDE) / rem).min(TABLE_MAX / 16.) - (2. + 2. * ui::GROUP_SIDE) / rem
}

/// The widths of `columns` in a row with `room` rems for them and `kept` for
/// what ends it, or none where they have no room side by side.
pub(super) fn columns<const N: usize>(
    room: f32,
    kept: f32,
    columns: [(&'static str, f32, f32); N],
) -> Option<[f32; N]> {
    let gaps = CELL_GAP * (N as f32 - if kept > 0. { 0. } else { 1. });
    share_out(
        room - kept - gaps,
        columns.map(|(_, least, share)| (least, share)),
    )
}

/// The first letter a capital, for the window's own words where they begin a
/// line.
fn sentence(words: &str) -> String {
    let words = capital(words);
    match words.ends_with(['.', '…']) || words.is_empty() {
        true => words,
        false => format!("{words}."),
    }
}

/// Who holds a grant, in two parts: their name, and what they are, with the
/// user the call is made as where it is made as one.
fn holder(grant: &api::SourceGrant) -> (String, String) {
    let (name, kind) = match grant.crew.is_empty() {
        false => (&grant.crew, "Crew member"),
        true => (&grant.group, "Group"),
    };
    let kind = match grant.as_user.is_empty() {
        true => kind.to_string(),
        false => format!("{kind}, as {}", model::plain(&grant.as_user)),
    };
    (model::plain(name), kind)
}

/// When a call was granted and by whom, in two parts. One the yard kept no
/// history of says so, and has no second: the line under the group says what
/// is known of it.
fn given(at: Option<&api::GrantGiven>) -> (String, Option<String>) {
    match at {
        None => ("Not kept".to_string(), None),
        Some(_) => {
            let (at, by) = model::grant_given(at);
            (at, Some(format!("by {by}")))
        }
    }
}

/// A role in two parts, as an invite's card words it: what it is called, and
/// what it lets them do where that is more than a member's.
fn role(role: &str) -> (String, Option<String>) {
    let words = teammate_role(role);
    let words = words.strip_prefix("Role: ").unwrap_or(&words);
    match words.split_once(" \u{2014} ") {
        Some((name, may)) => (capital(name), Some(capital(may))),
        None => (capital(words), None),
    }
}

/// What the Teammates' head counts: the people, and how many of them are
/// paired where any is.
fn people(rows: &[model::RosterRow]) -> String {
    let paired = rows
        .iter()
        .filter(|row| row.teammate.is_some_and(|t| !t.devices.is_empty()))
        .count();
    let all = counted(rows.len(), "person", "people");
    match paired {
        0 => all,
        n => format!("{all}, {n} paired"),
    }
}

/// A cell of a row: its first line at the label's size and what is under it
/// quiet, at the width its column has, or as wide as the row.
pub(super) fn cell(
    width: Option<f32>,
    first: AnyElement,
    under: Vec<AnyElement>,
    palette: Palette,
) -> Div {
    div()
        .min_w_0()
        .map(|el| match width {
            Some(width) => el.flex_none().w(rems(width)),
            None => el.w_full(),
        })
        .flex()
        .flex_col()
        .gap_0p5()
        .text_size(rems(TYPE_LABEL))
        .child(first)
        .when(!under.is_empty(), |el| {
            el.child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .children(under),
            )
        })
}

/// A row's cells side by side where `widths` has room for its columns, else
/// one under another: the first as the row's title, and each of the others
/// beside its column's head, since none stands over it.
pub(super) fn laid<const N: usize>(
    cells: Vec<Div>,
    columns: [(&'static str, f32, f32); N],
    widths: Option<[f32; N]>,
    palette: Palette,
) -> Div {
    let row = div().w_full().min_w_0().flex();
    if widths.is_some() {
        return row.items_start().gap(rems(CELL_GAP)).children(cells);
    }
    let heads = columns.map(|(head, _, _)| head);
    row.flex_col()
        .gap_1p5()
        .children(
            (cells.into_iter().zip(heads))
                .enumerate()
                .map(|(at, (cell, head))| match at {
                    0 => cell,
                    _ => div()
                        .w_full()
                        .flex()
                        .items_start()
                        .child(
                            div()
                                .flex_none()
                                .w(rems(HEAD_ROOM))
                                .text_size(rems(TYPE_LABEL))
                                .text_color(palette.faint)
                                .child(head),
                        )
                        .child(cell.flex_1()),
                }),
        )
}

/// Words under a selector of their own.
pub(super) fn said(selector: String, words: impl Into<SharedString>) -> Div {
    let words = super::ui::text_measured(&selector, words);
    div()
        .debug_selector(move || selector)
        .w_full()
        .min_w_0()
        .child(words)
}

/// The heads of a group's columns, over its rows.
pub(super) fn heads<const N: usize>(
    columns: [(&'static str, f32, f32); N],
    widths: [f32; N],
    palette: Palette,
) -> Div {
    let cells = (columns.iter().zip(widths))
        .map(|((head, _, _), width)| (SharedString::from(*head), Length::from(rems(width))))
        .collect();
    ui::group_heads(cells, palette)
}

/// What a pane says in a page's place: that the yard is too old for it, that
/// it is read elsewhere, or why it could not be read.
fn in_its_place(selector: &'static str, words: &str, palette: Palette) -> Div {
    ui::measure(
        FORM_WIDTH,
        false,
        ui::setting_note(selector, sentence(words), palette),
    )
}

impl Footplate {
    /// A pane: its head, and what stands under it in a scroll.
    pub(super) fn access_pane(&self, head: ui::PaneHead, body: Stateful<Div>) -> Div {
        div()
            .debug_selector(|| "agents content".to_string())
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(head)
            .child(body)
    }

    /// Shows `pane` of the Yard view's People & Access, whatever stood: the
    /// one door to them, for the Yard menu's rows, a notification, a card's
    /// link and what filed a card there. Nothing where the window is not
    /// offered it. The row under the view stays the open one, so leaving is
    /// a return to it.
    pub(crate) fn show_people(
        &mut self,
        pane: &Selected,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let entry = YardEntry::of_people(pane);
        if let Some(entry) = entry.filter(|entry| self.yard_entries().contains(entry)) {
            self.open_entry(entry, window, cx);
        }
    }

    /// The pane of People & Access that shows, if one does.
    pub(crate) fn people_shown(&self) -> Option<Selected> {
        match self.agents_shown() && !self.settings_open {
            true => self.yard_entry().people(),
            false => None,
        }
    }

    /// Tells the model which pane of People & Access shows, which reads it
    /// again as it comes to, whatever brought it there. The Invite form goes
    /// with its page and its yard, and so does the focus of a field that is
    /// not drawn any more; both stay while the yard reconnects under the
    /// page. Called as each frame starts.
    pub(crate) fn sync_people(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shown = self.people_shown();
        let invites = shown == Some(Selected::Teammates)
            && (self.invite.as_ref()).is_none_or(|draft| draft.session == self.session);
        let pairs = shown == Some(Selected::Pairing);
        let gone = [
            (&self.invite_name, invites),
            (&self.invite_email, invites),
            (&self.device_name, pairs),
        ]
        .iter()
        .any(|(field, drawn)| !drawn && field.focus_handle(cx).is_focused(window));
        if gone {
            window.focus(&self.focus, cx);
        }
        if !invites {
            self.shut_invite(None, cx);
        }
        if self
            .model
            .as_ref()
            .is_none_or(|m| m.people_pane() == shown.as_ref())
        {
            return;
        }
        self.people_scroll.set_offset(gpui::point(px(0.), px(0.)));
        self.change(cx, |model| model.show_people(shown));
    }

    /// The device of the pairing that is open, where this window shows it: as
    /// last seen while the yard reconnects.
    pub(crate) fn phone_pairing(&self) -> Option<String> {
        let model = self.model.as_ref().filter(|_| self.answers_or_tries())?;
        let open = model
            .pairing()
            .filter(|_| model.pair_offered() && !model.pairing_too_old());
        open.map(|pairing| model::plain(&pairing.device))
    }

    /// The line under an entry of People & Access: how many there are, the
    /// phone a pairing is open for, or in few words why there is no count.
    pub(crate) fn people_words(&self, entry: YardEntry, model: &Model) -> Option<String> {
        const TOO_OLD: &str = "yard too old";
        match entry {
            YardEntry::Teammates if model.teammates_too_old() => Some(TOO_OLD.to_string()),
            YardEntry::Teammates => {
                let rows = model.roster();
                (!rows.is_empty()).then(|| people(&rows))
            }
            YardEntry::Grants if model.grants_too_old() => Some(TOO_OLD.to_string()),
            YardEntry::Grants if model.grants_on_the_yard() => {
                Some("on the yard's machine".to_string())
            }
            YardEntry::Grants => {
                let calls: usize = model.grant_records().iter().map(|g| g.calls.len()).sum();
                (calls > 0).then(|| counted(calls, "call", "calls"))
            }
            YardEntry::PairPhone if model.pairing_too_old() => Some(TOO_OLD.to_string()),
            YardEntry::PairPhone => self
                .phone_pairing()
                .map(|device| format!("open for {device}"))
                .or_else(|| self.phone_summary().map(str::to_string)),
            _ => None,
        }
    }

    /// The pane of People & Access `shown`.
    pub(crate) fn talk_people(
        &self,
        model: &Model,
        shown: &Selected,
        room: (f32, f32),
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        match shown {
            Selected::Grants => self.talk_grants(model, room, palette, cx),
            Selected::Teammates => self.talk_teammates(model, room, palette, cx),
            Selected::Pairing if model.phone_steps() => self.talk_phone(model, room.0, palette, cx),
            _ => self.talk_pairing(model, room, palette, cx),
        }
    }

    pub(super) fn access_body(&self, id: &'static str) -> Stateful<Div> {
        div()
            .id(id)
            .flex_1()
            .min_h_0()
            .min_w_0()
            .overflow_y_scroll()
            .track_scroll(&self.people_scroll)
            .px(px(PANE_SIDE))
            .py_5()
            .flex()
            .flex_col()
            .gap_4()
    }

    /// The Grants: a row for each call of a source that the yard's crew and
    /// groups may make, by source, with who holds it, when it was granted and
    /// by whom, the weighty words of an update and of one made as a user, and
    /// the command that takes it back, to copy, beside the button that does
    /// (`mend.rs`). A
    /// yard too old for the call says so, and so does one that serves it on
    /// its own machine alone, with the command that reads it there.
    pub(crate) fn talk_grants(
        &self,
        model: &Model,
        (pane, rem): (f32, f32),
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let head = ui::pane_head("grants", "Grants", palette);
        let body = self.access_body("grants");
        if model.grants_too_old() {
            return self.access_pane(
                head,
                body.child(in_its_place(
                    "grants too old",
                    model::GRANTS_TOO_OLD,
                    palette,
                )),
            );
        }
        if model.grants_on_the_yard() {
            let (words, command) = model::GRANTS_ON_THE_YARD
                .split_once(": ")
                .unwrap_or((model::GRANTS_ON_THE_YARD, ""));
            return self.access_pane(
                head,
                body.child(in_its_place("grants on the yard", words, palette))
                    .when(!command.is_empty(), |el| {
                        el.child(ui::measure(
                            FORM_WIDTH,
                            false,
                            ui::code_block("grants command", command, true, palette),
                        ))
                    }),
            );
        }
        let grants = model.grant_records();
        let calls: Vec<(&api::SourceGrant, &String)> = model::ordered_grants(grants)
            .into_iter()
            .flat_map(|grant| grant.calls.iter().map(move |call| (grant, call)))
            .collect();
        // An unread list is no empty one: that no agent may call a source is
        // said only where the yard said so.
        if calls.is_empty()
            && let Some(why) = model.grants_unread()
        {
            return self.access_pane(
                head,
                body.child(in_its_place("grants unread", why, palette)),
            );
        }
        if calls.is_empty() {
            return self.access_pane(
                head,
                body.child(ui::empty_state(
                    "grants empty",
                    ui::person_glyph(32., palette.faint).into_any_element(),
                    "No Grants",
                    "No agent of this yard may call an outside source.",
                    None,
                    palette,
                )),
            );
        }
        let head = head
            .quiet(counted(calls.len(), "call", "calls"))
            .tip(tip_of("Grants", None).help(model::grant_summary(grants)));
        let widths = columns(row_room(pane, rem), 0., GRANT_COLUMNS);
        let last = calls.len() - 1;
        let group = page_group("grants group", palette)
            .children(widths.map(|widths| heads(GRANT_COLUMNS, widths, palette)))
            .children(calls.iter().enumerate().map(|(at, (grant, call))| {
                self.grant_row(grant, call, (at == 0, at == last), widths, palette, cx)
            }));
        let unkept = model::grant_unkept(grants);
        let body = body.child(group).children((!unkept.is_empty()).then(|| {
            div()
                .max_w(rems(TABLE_MAX / 16.))
                .flex()
                .flex_col()
                .gap_1()
                .children(
                    unkept
                        .into_iter()
                        .map(|line| ui::setting_note("grants unkept", line, palette)),
                )
        }));
        self.access_pane(head, body)
    }

    fn grant_row(
        &self,
        grant: &api::SourceGrant,
        call: &str,
        ends: (bool, bool),
        widths: Option<[f32; 3]>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let source = &grant.source;
        let named = |what: &str| format!("grants {what} {source} {call}");
        let key = select::key((source, &grant.group, &grant.crew, &grant.as_user, call));
        let width = |at: usize| widths.map(|widths| widths[at]);
        let (who, kind) = holder(grant);
        let (at, by) = given(grant.given.get(call));
        let cells = vec![
            cell(
                width(0),
                div().child(model::plain(call)).into_any_element(),
                vec![
                    said(format!("grants source {source}"), model::plain(source))
                        .into_any_element(),
                ],
                palette,
            ),
            cell(
                width(1),
                said(named("holder"), who).into_any_element(),
                vec![kind.into_any_element()],
                palette,
            ),
            cell(
                width(2),
                said(named("given"), at).into_any_element(),
                by.into_iter().map(IntoElement::into_any_element).collect(),
                palette,
            ),
        ];
        let weights = model::grant_weight_lines(source, call, grant)
            .into_iter()
            .enumerate()
            .map(|(n, line)| {
                consequence_line(format!("{} {n}", named("weight"))).child(select::text(
                    expanded_text_key(key, "weight", n, &line),
                    line,
                    &self.selection,
                ))
            })
            .collect::<Vec<_>>();
        let revoke = model::grant_revoke(source, call, grant);
        let what = Mend::Grant {
            source: source.clone(),
            call: call.to_string(),
            crew: grant.crew.clone(),
            group: match grant.crew.is_empty() {
                true => grant.group.clone(),
                false => String::new(),
            },
            as_user: grant.as_user.clone(),
        };
        let take = self.grant_controls(
            &format!("grants {source} {call} {}{}", grant.crew, grant.group),
            what,
            palette,
            cx,
        );
        let copy = named("copy");
        let command = revoke.clone();
        let copy = ui::in_row(ui::button_symbol(
            copy,
            IconName::Copy,
            tip_of("Copy Revoke Command", None),
        ))
        .on_click(move |_, _, cx| {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(command.clone()))
        });
        let take_back = div()
            .debug_selector({
                let selector = named("revoke");
                move || selector
            })
            .w_full()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .min_w_0()
                    .text_size(rems(TYPE_CODE))
                    .text_color(palette.faint)
                    .when_some(select::mono(cx), |el, mono| el.font_family(mono))
                    .child(select::verbatim(
                        expanded_text_key(key, "revoke", 0, &revoke),
                        revoke,
                        &self.selection,
                    )),
            )
            .child(div().flex_none().child(copy))
            .children(take.map(|take| div().flex_1().flex().justify_end().child(take)));
        page_row(named("row"), ends, agents::RowState::Rest, false, palette).child(
            div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_1p5()
                .child(laid(cells, GRANT_COLUMNS, widths, palette))
                .children(weights)
                .child(take_back),
        )
    }

    /// The Teammates: a row for each user of the yard, with their role and,
    /// where an address is mapped to them, that address, where the yard says
    /// they stand at the edge with their devices, who invited them and when,
    /// and Remove…, which files a card. The operator's own row has none: the
    /// yard refuses it. The head's Invite… floats the form (`invite.rs`). A
    /// yard too old for the call says so.
    pub(crate) fn talk_teammates(
        &self,
        model: &Model,
        (pane, rem): (f32, f32),
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let head = ui::pane_head("teammates", "Teammates", palette);
        let body = self.access_body("teammates");
        if model.teammates_too_old() {
            return self.access_pane(
                head,
                body.child(in_its_place(
                    "teammates too old",
                    model::TEAMMATES_TOO_OLD,
                    palette,
                )),
            );
        }
        let rows = model.roster();
        let head = head
            .quiet(people(&rows))
            .tip(tip_of("Teammates", None).help(model::teammates_summary(&rows)))
            .trail(self.invite_control(palette, cx));
        let widths = columns(row_room(pane, rem), REMOVE_ROOM, TEAMMATE_COLUMNS);
        let last = rows.len().saturating_sub(1);
        let body = body.children((!rows.is_empty()).then(|| {
            page_group("teammates group", palette)
                .children(widths.map(|widths| heads(TEAMMATE_COLUMNS, widths, palette)))
                .children(rows.iter().enumerate().map(|(at, row)| {
                    let own = row.name == model.me();
                    self.teammate_row(row, own, (at == 0, at == last), widths, palette, cx)
                }))
        }));
        self.access_pane(head, body)
    }

    fn teammate_row(
        &self,
        row: &model::RosterRow,
        own: bool,
        ends: (bool, bool),
        widths: Option<[f32; 4]>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let name = row.name.clone();
        let named = |what: &str| format!("teammates {what} {name}");
        let width = |at: usize| widths.map(|widths| widths[at]);
        let (called, may) = role(&row.role);
        let address = match row.teammate {
            Some(teammate) => model::plain(&teammate.email),
            None => capital(model::NO_ADDRESS),
        };
        let mut cells = vec![
            cell(
                width(0),
                said(named("name"), model::plain(&row.name)).into_any_element(),
                vec![said(named("email"), address).into_any_element()],
                palette,
            ),
            cell(
                width(1),
                said(named("role"), called).into_any_element(),
                may.into_iter().map(IntoElement::into_any_element).collect(),
                palette,
            ),
        ];
        if let Some(teammate) = row.teammate {
            // The state is the yard's own words, as it sent them.
            cells.push(cell(
                width(2),
                said(named("state"), model::teammate_state(teammate)).into_any_element(),
                model::teammate_devices(teammate)
                    .map(|devices| said(named("devices"), capital(&devices)).into_any_element())
                    .into_iter()
                    .collect(),
                palette,
            ));
            let invited = capital(&model::teammate_invited(teammate));
            // Its head says the word already.
            let invited = capital(invited.strip_prefix("Invited ").unwrap_or(&invited));
            cells.push(cell(
                width(3),
                said(named("invited"), invited).into_any_element(),
                model::teammate_mailed(teammate)
                    .map(|mailed| said(named("mailed"), capital(&mailed)).into_any_element())
                    .into_iter()
                    .collect(),
                palette,
            ));
        }
        let removing = self.removing.contains(&(self.session, name.clone()));
        let end = (!own && row.teammate.is_some()).then(|| match removing {
            true => said(named("removing"), "Removing\u{2026}")
                .text_size(rems(TYPE_LABEL))
                .text_color(palette.faint)
                .into_any_element(),
            false => {
                let id = named("remove");
                tipped(
                    ui::in_row(ui::button_bezel(id.clone(), "Remove\u{2026}")),
                    &id,
                    tip_of("Remove Teammate", None)
                        .help("Files a card in Decide. They stay until you approve it."),
                )
                .on_click({
                    let name = name.clone();
                    cx.listener(move |this, _, _, cx| this.remove_teammate(name.clone(), cx))
                })
                .into_any_element()
            }
        });
        let end = end.map(|end| div().flex_none().child(end));
        // Of cells under one another, Remove stands beside the name alone, so
        // that the others have the row's whole width for their words.
        let (cells, end) = match widths {
            Some(_) => (cells, end),
            None => {
                let mut cells = cells.into_iter();
                let first = cells.next().map(|name| {
                    div()
                        .w_full()
                        .flex()
                        .items_start()
                        .gap_2()
                        .child(name.flex_1())
                        .children(end)
                });
                (first.into_iter().chain(cells).collect(), None)
            }
        };
        page_row(named("row"), ends, agents::RowState::Rest, false, palette)
            .items_start()
            .child(laid(cells, TEAMMATE_COLUMNS, widths, palette).flex_1())
            .children(end)
    }

    /// Pair a Phone: the phone's name with Show Code where no pairing is
    /// open, and where one is its QR code, its code and the minutes left,
    /// with End Pairing. What the yard said of an opening or an ending that
    /// did not go stands under either. A yard too old for the calls says so.
    pub(crate) fn talk_pairing(
        &self,
        model: &Model,
        (pane, _): (f32, f32),
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let head = ui::pane_head("pairing", "Pair a Phone", palette);
        let body = self.access_body("pairing");
        if model.pairing_too_old() {
            return self.access_pane(
                head,
                body.child(in_its_place(
                    "pairing too old",
                    model::PAIRING_TOO_OLD,
                    palette,
                )),
            );
        }
        let head = match model.pairing() {
            Some(pairing) => head.quiet(format!("Open for {}", model::plain(&pairing.device))),
            None => head,
        };
        // Where a phone reaches the yard through, or why that is not known.
        let edge = model.edge_line().map(|line| match line {
            Ok(words) => ui::setting_note("pairing edge", words, palette),
            Err(why) => fault_line("pairing edge", capital(why), palette),
        });
        let page = self.pairing_body(model, pane, palette, cx).children(edge);
        self.access_pane(head, body.child(ui::measure(FORM_WIDTH, false, page)))
    }

    /// The open pairing, or the form that opens one, with what the yard
    /// refused under it.
    pub(super) fn pairing_body(
        &self,
        model: &Model,
        pane: f32,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let page = match model.pairing() {
            Some(pairing) => self.pairing_open(pairing, pane, palette, cx),
            None => self.pairing_form(palette, cx),
        };
        let line = (!model.pairing_line().is_empty()).then(|| {
            div()
                .debug_selector(|| "pairing line".to_string())
                .flex()
                .items_start()
                .gap_2()
                .text_size(rems(TYPE_BODY))
                .child(
                    div()
                        .h(select::line_of(TYPE_BODY))
                        .flex()
                        .items_center()
                        .child(ui::status_mark(
                            ui::MarkShape::Triangle,
                            palette.warn,
                            palette,
                        )),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_color(palette.warn)
                        .child(capital(model.pairing_line())),
                )
        });
        div().flex().flex_col().gap_4().child(page).children(line)
    }

    /// The open pairing in its steps: the QR code to scan, or the code to
    /// type, each beside the other where the pane has the room, then the
    /// minutes left with End Pairing. A yard that names no address has no QR
    /// code, and while the state is not read yet it is still away.
    fn pairing_open(
        &self,
        pairing: &api::DevicePairing,
        pane: f32,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let device = model::plain(&pairing.device);
        let quiet = |selector: &'static str, words: &str| {
            ui::setting_note(selector, words.to_string(), palette)
        };
        const NO_QR: &str = "The QR code would not draw. Type the code instead.";
        // The picture, or the one line that says why there is none.
        let (picture, line) = match pairing.qr.as_deref() {
            Some(qr) if !qr.is_empty() => match qr_png(qr) {
                Some(png) => {
                    let image =
                        std::sync::Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Png, png));
                    let picture = div()
                        .debug_selector(|| "pairing qr frame".to_string())
                        .flex_none()
                        .p(px(QR_PAD))
                        .bg(QR_GROUND)
                        .border_1()
                        .border_color(palette.line)
                        .rounded(px(RADIUS_CARD))
                        .child(
                            div()
                                .size(px(QR_SIDE - 2. * QR_CUT))
                                .overflow_hidden()
                                .child(
                                    img(image)
                                        .flex_none()
                                        .w(px(QR_SIDE))
                                        .h(px(QR_SIDE))
                                        // The picture's last pixels mix with what is
                                        // past them and draw a hairline: they are of
                                        // the code's quiet edge, and stay out of view.
                                        .m(px(-QR_CUT))
                                        .debug_selector(|| "pairing qr".to_string())
                                        .with_fallback(|| {
                                            // On the white ground, whatever the look.
                                            div()
                                                .text_size(rems(TYPE_BODY))
                                                .text_color(gpui::black())
                                                .child(NO_QR)
                                                .into_any_element()
                                        }),
                                ),
                        );
                    (Some(picture), None)
                }
                None => (None, Some(quiet("pairing qr unreadable", NO_QR))),
            },
            Some(_) => (
                None,
                Some(quiet(
                    "pairing no address",
                    "This yard names no address, so it has no QR code.",
                )),
            ),
            None => (
                None,
                Some(quiet("pairing qr waiting", "Reading the QR code\u{2026}")),
            ),
        };
        let step = |words: String| div().text_size(rems(TYPE_BODY)).child(words);
        let code = pairing.code.clone();
        let copied = code.clone();
        let code = div()
            .debug_selector(|| "pairing code".to_string())
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .min_w_0()
                    .text_size(rems(TYPE_QUESTION))
                    .line_height(rems(TYPE_QUESTION * LINE_QUESTION))
                    .when_some(select::mono(cx), |el, mono| el.font_family(mono))
                    .child(select::verbatim(
                        select::key(("pairing", "code", code.as_str())),
                        code,
                        &self.selection,
                    )),
            )
            .child(
                ui::button_symbol(
                    "pairing code copy",
                    IconName::Copy,
                    tip_of("Copy Code", None),
                )
                .on_click(move |_, _, cx| {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(copied.clone()))
                }),
            );
        let left = sentence(&model::pairing_left(&pairing.expires, &chrono::Utc::now()));
        let end = match self.pairing_ending {
            true => said("pairing ending".to_string(), "Ending\u{2026}")
                .text_size(rems(TYPE_BODY))
                .text_color(palette.faint)
                .into_any_element(),
            false => ui::button_bezel("pairing end", "End Pairing")
                .on_click(cx.listener(|this, _, _, cx| this.close_phone_pairing(cx)))
                .into_any_element(),
        };
        let drawn = picture.is_some();
        let steps = div()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_4()
            .children(drawn.then(|| step(format!("Scan the QR code with {device}."))))
            .children(line)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(step(match drawn {
                        true => "Or type this code on it:".to_string(),
                        false => format!("Type this code on {device}:"),
                    }))
                    .child(code),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap_3()
                    .child(quiet("pairing left", &left))
                    .child(end),
            );
        // Side by side where the steps keep a line's length beside the QR
        // code, else under it.
        let beside = pane - 2. * PANE_SIDE >= QR_SIDE + 2. * QR_PAD + 200.;
        div()
            .flex()
            .map(|el| match beside {
                true => el.items_start().gap_6(),
                false => el.flex_col().items_start().gap_4(),
            })
            .children(picture)
            .child(steps.when(beside, |el| el.flex_1()))
    }

    /// The form where no pairing is open: the phone's name, and Show Code,
    /// which is off with no name typed and while an opening is with the yard.
    fn pairing_form(&self, palette: Palette, cx: &mut Context<Self>) -> Div {
        let empty = self.device_name.read(cx).value().trim().is_empty();
        let open = match self.pairing_opening {
            true => ui::button_filled("pairing opening", "Show Code")
                .disabled(true)
                .loading(true),
            false => ui::button_filled("pairing open", "Show Code")
                .disabled(empty)
                .on_click(cx.listener(|this, _, _, cx| this.open_phone_pairing(cx))),
        };
        agents::form(div())
            .flex()
            .flex_col()
            .gap_2()
            .child(div().text_size(rems(TYPE_LABEL)).child("Name of the Phone"))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .id("pairing name")
                            .debug_selector(|| "pairing name".to_string())
                            .flex_1()
                            .min_w_0()
                            .child(kit_input(&self.device_name)),
                    )
                    .child(ui::focus_ring(open, palette)),
            )
            .child(ui::setting_note(
                "pairing help",
                "Shows a QR code to scan and a code to type, good for 10 minutes.",
                palette,
            ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The columns stand side by side while each has its least, and what is
    /// over goes round among them; a room under that has none.
    #[test]
    fn the_columns_stand_while_each_has_its_least() {
        // The pane of the window's usual size, and of 960, at the usual text.
        for pane in [972., 652.] {
            let widths = columns(row_room(pane, 16.), 0., GRANT_COLUMNS).unwrap();
            for (width, (head, least, _)) in widths.iter().zip(GRANT_COLUMNS) {
                assert!(*width >= least, "{head} at {pane}");
            }
        }
        assert!(columns(row_room(972., 16.), REMOVE_ROOM, TEAMMATE_COLUMNS).is_some());
        assert!(columns(row_room(652., 16.), REMOVE_ROOM, TEAMMATE_COLUMNS).is_none());
        // The window's least, and the usual window at the largest text.
        assert!(columns(row_room(336., 16.), 0., GRANT_COLUMNS).is_none());
        assert!(columns(row_room(972., 32.), 0., GRANT_COLUMNS).is_none());
    }

    #[test]
    fn a_holder_is_named_with_what_they_are_and_whom_they_call_as() {
        let mut grant = api::SourceGrant {
            crew: "yardmaster".into(),
            ..Default::default()
        };
        assert_eq!(holder(&grant), ("yardmaster".into(), "Crew member".into()));
        grant.as_user = "ada".into();
        assert_eq!(
            holder(&grant),
            ("yardmaster".into(), "Crew member, as ada".into())
        );
        grant.crew = String::new();
        grant.group = "builders".into();
        assert_eq!(holder(&grant), ("builders".into(), "Group, as ada".into()));
        // A name another yard sent is letters and no control character.
        grant.group = "build\u{1b}[31mers".into();
        assert_eq!(holder(&grant).0, "build[31mers");
    }

    /// A role is what a card calls it, and an operator's says what it may do.
    #[test]
    fn a_role_says_what_an_operator_may_do() {
        assert_eq!(role("member"), ("Member".into(), None));
        assert_eq!(
            role("operator"),
            (
                "Operator".into(),
                Some("Can approve and administer this yard".into())
            )
        );
    }

    #[test]
    fn a_grant_with_no_history_says_so_and_no_more() {
        assert_eq!(given(None), ("Not kept".into(), None));
        let known = api::GrantGiven {
            at: "2026-10-17T19:02:00Z".into(),
            by: "jo".into(),
            ..Default::default()
        };
        assert_eq!(given(Some(&known)).1.as_deref(), Some("by jo"));
    }

    #[test]
    fn the_window_s_own_words_begin_and_end_as_a_sentence() {
        assert_eq!(sentence("9 minutes left"), "9 minutes left.");
        assert_eq!(sentence("the code ran out"), "The code ran out.");
        assert_eq!(sentence("reading\u{2026}"), "Reading\u{2026}");
        assert_eq!(sentence("older (from 21 Oct)"), "Older (from 21 Oct).");
        assert_eq!(sentence(""), "");
    }
}
