//! A depot's line taken away: the depot, or its beads of one type, is pointed
//! at no store flow any more, and the flow is removed where nothing else
//! follows it. It goes at once, by the switch's yardr as the local operator,
//! since Undo (the toast's, and ⌘Z on the depot's page) brings it back whole:
//! yardr leaves a removed flow's stage files on disk, and they are the flow's
//! again once it is there. The ways in are the ⋯ of a flow's head and of its
//! card on the depot's page, a right press on that card, and the File menu's
//! Delete Line.
//!
//! A line with beads on it goes only where they have another to follow
//! (`model::line_delete_held`): yardr refuses to take the line of a type from
//! beads whose stage the depot's own line lacks, but it takes a depot's own
//! from under them. What stops it is said in the toast.
use super::super::agents::{
    MenuEntry, dots_control, kit_hang, menu_frame, menu_on_right_press, own_press,
};
use super::*;
use crate::api::{Client, Flow, FlowDepot};
use crate::setup::Yardr;

/// What a toast says before why a line did not go.
const NOT_DELETED: &str = "Not deleted";

/// The line that is to go, and what is open as it does.
struct Asked {
    depot: String,
    kind: String,
    name: String,
    back: Selected,
}

/// Takes the line away, by what the yard says of it now: beads may have come
/// onto it since it was drawn. A flow that others follow stays theirs, and one
/// that yardr keeps, since a bead is pinned to it, stays too.
fn delete_line(client: &Client, yardr: &Yardr, asked: Asked) -> Result<model::LineGone, String> {
    let Asked {
        depot,
        kind,
        name,
        back,
    } = asked;
    if yardr.depot_pointer(&depot, &kind)?.as_ref() != Some(&name) {
        return Err(model::line_follows(&depot, &kind, false, &name) + " any more");
    }
    let yard = (client.flows()).map_err(|err| format!("The flows could not be read: {err}"))?;
    let read = (yard.depots.iter())
        .find(|at| at.name == depot)
        .and_then(|at| {
            let flow = (at.flows.iter()).find(|of| of.name == name && of.flow_type == kind)?;
            Some((at, flow))
        });
    let Some((at, flow)) = read else {
        return Err(format!("{depot} has no line {name} now"));
    };
    if let Some(why) = model::line_delete_held(at, flow) {
        return Err(why);
    }
    let beads = model::line_beads(flow);
    let onto = (at.flows.iter())
        .find(|of| of.flow_type.is_empty() && !kind.is_empty())
        .filter(|_| beads > 0)
        .map(|own| (beads, own.name.clone()));
    let shared = model::line_shared(&yard.depots, &depot, flow);
    let text = yardr.store_flow(&name)?.0;
    yardr.point_depot(&depot, &kind, None)?;
    let stays = match shared {
        true => Some(String::new()),
        false => yardr.remove_flow(&name).err(),
    };
    Ok(model::LineGone {
        depot,
        flow_type: kind,
        flow: name,
        text,
        stays,
        onto,
        back,
    })
}

/// Undo: makes the flow again where it was removed, and points the depot back
/// at it. Nothing where those beads follow another line by now, or the flow
/// that stands under the name is not the one that went.
fn bring_line_back(yardr: &Yardr, gone: &model::LineGone) -> Result<(), String> {
    let (depot, kind, flow) = (&gone.depot, &gone.flow_type, &gone.flow);
    if let Some(now) = yardr.depot_pointer(depot, kind)? {
        return Err(model::line_follows(depot, kind, true, &now) + " now");
    }
    let stands = (yardr.flows()?.iter()).any(|of| of.name == *flow && of.source == "store");
    match stands {
        true if yardr.store_flow(flow)?.0 != gone.text => {
            return Err(format!("{flow} changed since"));
        }
        true => {}
        false => yardr.set_flow(flow, &gone.text)?,
    }
    let pointed = yardr.point_depot(depot, kind, Some(flow));
    if pointed.is_err() && !stands {
        // As it was before the Undo: no flow that nothing follows.
        let _ = yardr.remove_flow(flow);
    }
    pointed
}

/// The `panel_spots` key and the name of the ⋯ menu of a depot's flow. No
/// name of the three has a space in it.
pub(crate) fn line_menu_key(depot: &str, flow: &Flow) -> String {
    format!("line {depot} {} {}", flow.name, flow.flow_type)
}

impl Footplate {
    /// The depot and the flow that a line's menu is of: none for another menu,
    /// and for a flow the yard has no more.
    fn line_of_menu(&self, key: &str) -> Option<(&FlowDepot, &Flow)> {
        let mut names = key.strip_prefix("line ")?.splitn(3, ' ');
        let (depot, name, kind) = (names.next()?, names.next()?, names.next()?);
        let model = self.model.as_ref()?;
        Some((model.depot(depot)?, model.flow(depot, name, kind)?))
    }

    /// The entries of a line's menu, where this window may change the line.
    pub(crate) fn line_menu(&self, key: &str) -> Option<Vec<MenuEntry>> {
        let (depot, flow) = self.line_of_menu(key).filter(|_| self.makes_lines())?;
        let model = self.model.as_ref()?;
        let at = Selected::Flow(
            depot.name.clone(),
            flow.name.clone(),
            flow.flow_type.clone(),
        );
        let gone = at.clone();
        let named = BuildPick::line(&depot.name, &flow.name, &flow.flow_type);
        let built = model.building() && model.selected() == Some(&at);
        // The words say what goes: the line, or this depot from it.
        let asked = self.line_asked();
        let shared = model::line_shared(model.depots(), &depot.name, flow);
        let label = match (shared, asked) {
            (true, false) => "Remove from This Depot",
            (true, true) => "Remove from This Depot…",
            (false, false) => "Delete Line",
            (false, true) => "Delete Line…",
        };
        let waits = self.line_filing || self.reconnecting();
        let mut menu = vec![
            MenuEntry {
                selector: format!("{key} menu build"),
                label: "Open in Build".into(),
                separated: false,
                danger: false,
                disabled: built,
                act: Box::new(move |this, window, cx| {
                    this.next_act();
                    this.select(at.clone(), window, cx);
                    this.set_flow_view(FlowView::Build, cx);
                }),
                more: super::super::agents::MenuMore::default(),
            },
            MenuEntry {
                selector: format!("{key} menu delete"),
                label: label.into(),
                separated: true,
                // The yardmaster is asked for it, and nothing goes yet.
                danger: !asked,
                disabled: waits,
                act: Box::new(move |this, _, cx| {
                    this.next_act();
                    this.build_delete_line(&gone, cx);
                }),
                more: super::super::agents::MenuMore::default(),
            },
        ];
        // A line of the repository's has its name there.
        if flow.source == "store" {
            menu.insert(
                1,
                MenuEntry {
                    selector: format!("{key} menu rename"),
                    label: "Rename…".into(),
                    separated: false,
                    danger: false,
                    disabled: waits,
                    act: Box::new(move |this, window, cx| {
                        this.build_rename_line_in(named.clone(), window, cx);
                    }),
                    more: super::super::agents::MenuMore::default(),
                },
            );
        }
        Some(menu)
    }

    /// The ⋯ of a depot's flow with the menu that hangs from it, where this
    /// window may change the line.
    pub(crate) fn line_dots(
        &self,
        depot: &str,
        flow: &Flow,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let key = line_menu_key(depot, flow);
        self.line_menu(&key)?;
        let open = self.menu_at_dots(&key);
        let menu = (open.then(|| self.open_menu_for(&key)).flatten())
            .map(|menu| menu_frame(format!("{key} menu"), menu, cx));
        let at = key.clone();
        let dots = dots_control(
            format!("{key} dots"),
            open,
            cx.listener(move |this, _, _, cx| {
                let open = this.menu_at_dots(&at);
                this.next_act();
                if !open {
                    this.providers_menu = Some(at.clone());
                }
                cx.notify();
            }),
        );
        Some(
            div()
                .flex_none()
                // A press on it is not the row's it stands in.
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(kit_hang(dots, key, &self.panel_spots, menu)),
        )
    }

    /// `card` of a depot's flow, whose menu a right press opens too.
    pub(crate) fn line_pressed<E: InteractiveElement>(
        &self,
        card: E,
        depot: &str,
        flow: &Flow,
        cx: &mut Context<Self>,
    ) -> E {
        match self.makes_lines() {
            true => menu_on_right_press(card, line_menu_key(depot, flow), cx),
            false => own_press(card),
        }
    }

    /// The line that the File menu's Delete Line is of: the open flow's, where
    /// this window may change it and nothing stands over it.
    pub(crate) fn line_to_delete(&self) -> Option<Selected> {
        let model = self.model.as_ref()?;
        let open = model.selected()?;
        let Selected::Flow(depot, name, kind) = open else {
            return None;
        };
        model.flow(depot, name, kind)?;
        (self.makes_lines()
            && !self.line_filing
            && !self.reconnecting()
            && self.panel.plugin.is_none()
            && !self.sheet_open()
            && self.layer_over().is_none())
        .then(|| open.clone())
    }

    /// Delete Line: at once, or the toast says what holds it. The yardmaster
    /// of a yard at an address is asked for it.
    pub(crate) fn build_delete_line(&mut self, line: &Selected, cx: &mut Context<Self>) {
        let Selected::Flow(depot, name, kind) = line else {
            return;
        };
        let is_asked = self.line_asked();
        let Some(model) = (self.model.as_mut()).filter(|_| !self.line_filing) else {
            return;
        };
        let held = (model.depot(depot))
            .zip(model.flow(depot, name, kind))
            .map(|(at, flow)| model::line_delete_held(at, flow));
        match held {
            None => return,
            Some(Some(why)) => {
                model.notice = model::Notice::fault(format!("{NOT_DELETED}: {why}."));
                return cx.notify();
            }
            Some(None) => {}
        }
        if is_asked {
            let shared = (model.flow(depot, name, kind))
                .is_some_and(|flow| model::line_shared(model.depots(), depot, flow));
            let asked = model::LineAsked::Removed {
                depot,
                kind,
                line: name,
                shared,
            };
            return self.ask_for_line(asked, cx);
        }
        let back = model.selected().cloned().unwrap_or(Selected::Arrivals);
        // The flow's own page goes with it; any other stays.
        let open = match &back {
            Selected::Flow(..) if back == *line => Selected::Line(depot.clone()),
            other => other.clone(),
        };
        let asked = Asked {
            depot: depot.clone(),
            kind: kind.clone(),
            name: name.clone(),
            back,
        };
        self.write_line(
            (NOT_DELETED, None),
            move |client, yardr| Ok(delete_line(client, yardr, asked)?.applied()),
            Some(open),
            cx,
        );
    }

    /// Undo of a line's going, which opens again what was open then.
    pub(crate) fn undo_delete_line(&mut self, gone: model::LineGone, cx: &mut Context<Self>) {
        let back = gone.back.clone();
        self.write_line(
            ("Couldn’t undo", None),
            move |_, yardr| {
                bring_line_back(yardr, &gone)?;
                Ok(gone.undone())
            },
            Some(back),
            cx,
        );
    }
}
