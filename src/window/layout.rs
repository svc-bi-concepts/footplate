//! What stands in the window, a function for each place: the settings,
//! the Yard view, the Pages, the screen of a yard that is away, the first
//! run, the question before stopping, and the list with what is open beside
//! it. A place gives the elements it adds to the window, from the left to
//! the right, and each of them is drawn by the file its view is in. The first
//! is the rail, on the window's far left in every place but the first run,
//! which has no yard yet: the modes answer where a yard's rows are there,
//! and Yard and Settings at its foot while the yard is away too. Which place
//! shows is picked by `Footplate`'s `Render` (`src/window.rs`), which asks
//! here too for the context the window's keys answer in and for the layers
//! over the place.

use gpui::{AnyElement, App, Context, Focusable, Window, div, prelude::*, px, rems};

use super::keys::{self, AGENTS_CONTEXT, CONTEXT, DECIDE_HISTORY_CONTEXT, NO_LINE_CONTEXT};
use super::keys::{MAC, PAGE_WEB_CONTEXT, PAGES_CONTEXT, spell};
use super::metrics::{CONTROL_H, HEAD_INSET, HEAD_TRAIL, RADIUS_CONTROL, RAIL};
use super::ui::{button_plain, tip_of, tipped};
use super::yard::YardEntry;
use super::{Footplate, line_view, pages};
use crate::model::{Model, Selected};
use crate::theme::Palette;

impl Footplate {
    /// The context the window's keys answer in: what is open and where the
    /// focus is say it. A layer says its own (`layer.rs`), and the arms here
    /// tell apart the places whose keys go by the focus.
    pub(crate) fn key_context(&self, window: &Window, cx: &App) -> &'static str {
        // What stands over the panes has the keys, and says where they answer.
        // A card in the conversation beside a group's prompt has its own.
        if self.group_prompt_talks()
            && self.layer_over() == Some(super::layer::Layer::GroupPrompt)
            && (self.inline_cards.values()).any(|card| card.focus.is_focused(window))
        {
            return keys::INLINE_CONTEXT;
        }
        if let Some(context) = self.layer_context() {
            return context;
        }
        // On a card the window holds the keys to pick with, and the line to
        // type words in: with the focus in the line those keys are text.
        match self.model.as_ref().and_then(|m| m.selected().cloned()) {
            // Before the view's own keys: with the focus in Pair a Phone's field
            // its keys are text, a space, a `g` or a dot among them.
            _ if self.device_name.focus_handle(cx).is_focused(window) => CONTEXT,
            // The Agents view stands where the card or the notices do, and
            // holds no field: the keys that pick and mark read are not for
            // what is not in view, and its own (space, `r`) are its pages'.
            // But for the Edit panel's Effort, a route panel's fields, or an
            // open kit Select (whose search input or list takes keys): with
            // one focused or open, single-letter page bindings stand aside.
            _ if self.agents_shown()
                && ((self.agents_editing.is_some()
                    && (self.agents_fields.as_ref()).is_some_and(|fields| {
                        fields.effort.focus_handle(cx).is_focused(window)
                    }))
                    || self.group_list_open(cx).is_some()
                    || self.route_list_open(cx).is_some()
                    || self.route_field_focused(window, cx)) =>
            {
                CONTEXT
            }
            // Connection's page holds the address fields, and Agents & you
            // the line about the operator: what is typed there is text, as
            // in the settings. Telemetry's payload is selected and copied as
            // it was there.
            _ if self.agents_shown()
                && matches!(
                    self.yard_entry(),
                    YardEntry::Connection | YardEntry::AgentsYou | YardEntry::Telemetry
                ) =>
            {
                CONTEXT
            }
            _ if self.agents_shown() => AGENTS_CONTEXT,
            // A painted page holds the keys after a press in it: only what
            // is bound everywhere answers before the page.
            _ if self.pages_shown()
                && !self.pages.stopped
                && (self.pages.web.borrow().as_ref())
                    .is_some_and(|live| live.view.as_ref().is_ok_and(|view| view.painted()))
                && (self.pages.focus.as_ref()).is_some_and(|focus| focus.is_focused(window)) =>
            {
                PAGE_WEB_CONTEXT
            }
            // The open "Comment on" list and its search take the letters.
            _ if self.pages_shown() && self.pages.choosing => CONTEXT,
            // The Pages sheet's web view has its own keys, but for its note
            // box. Elsewhere its pane keeps the keys it had before the view.
            _ if self.pages_shown()
                && matches!((self.means.web)(), pages::Engine::Proved(_))
                && !(self.pages.comment.as_ref())
                    .is_some_and(|field| field.focus_handle(cx).is_focused(window)) =>
            {
                PAGES_CONTEXT
            }
            _ if self.pages_shown() => CONTEXT,
            // Work's list of depots takes the letters while it stands open:
            // with many depots it has a search.
            _ if self.work_shown()
                && (self.home_picker.as_ref()).is_some_and(|picker| picker.is_open(cx)) =>
            {
                CONTEXT
            }
            // Work has no other field: its keys are the window's, and those of
            // the card under it rest (`layer.rs`).
            _ if self.work_shown() => NO_LINE_CONTEXT,
            // The keys that pick are not for the window with Build's list of
            // depots or flows open, whose search input takes letters when
            // there are many.
            _ if self.build_depot_open(cx) || self.build_flow_open(cx) => CONTEXT,
            // Nor with the focus in the editor's field, a stage file's or a
            // prompt's, or the name it takes back, which take any letter a
            // card's keys are, nor in Build's command field, whose words
            // have such letters.
            _ if self.stage_field_focused(window, cx) || self.build_field_focused(window, cx) => {
                CONTEXT
            }
            // Put aside and Answered show read-only lists while the last
            // waiting card may still be selected underneath them.
            _ if self.decide_history_list() => DECIDE_HISTORY_CONTEXT,
            // A card's own focus takes numbers. In either field they are text.
            _ if self
                .inline_cards
                .values()
                .any(|card| card.focus.is_focused(window)) =>
            {
                keys::INLINE_CONTEXT
            }
            // A field of a card on its bead's page takes the letters that are
            // the page's keys.
            _ if self.inline_focused(window, cx).is_some() => CONTEXT,
            // The yardmaster's conversation beside Build's line is one like
            // any: with the focus in its line the keys are text.
            _ if self.model.as_ref().is_some_and(Model::beside)
                && self.line.focus_handle(cx).is_focused(window) =>
            {
                CONTEXT
            }
            Some(Selected::Conversation(_)) => CONTEXT,
            // With the focus in the history's filter its keys are text,
            // whatever is open: a `d` or `/` typed there is no card's.
            _ if self.filter.focus_handle(cx).is_focused(window) => CONTEXT,
            Some(Selected::Decision(_))
            | Some(Selected::Waiting(_))
            | Some(Selected::Decided(_, _))
                if self.line.focus_handle(cx).is_focused(window)
                    || self.secret.focus_handle(cx).is_focused(window)
                    || self.typeback.focus_handle(cx).is_focused(window) =>
            {
                CONTEXT
            }
            // The Lines details of a parked bead end with the card's line,
            // where it is drawn: no other bead's details have a line to
            // type in, and their keys are not the line's text.
            Some(Selected::Bead(_))
                if self.waiting_card().is_some()
                    && self.line.focus_handle(cx).is_focused(window) =>
            {
                CONTEXT
            }
            _ if self.panel.plugin.is_some() && self.drawer.is_none() => line_view::CONTEXT,
            _ => NO_LINE_CONTEXT,
        }
    }

    /// Whether what stands in the window is on its way: a yard has not
    /// answered yet or is tried again, or the bead of the open row or the
    /// line under an editor is read, as each is again once a yard answers
    /// after it was away. A field in it is not drawn until then.
    fn coming_back(&self, window: &Window, cx: &App) -> bool {
        self.model.is_none()
            || self.reconnecting()
            || (self.model.as_ref()).is_some_and(|model| {
                model.row_reading()
                    || model.line_reading()
                        && (self.stage_field_focused(window, cx)
                            || self.build_field_focused(window, cx))
            })
    }

    /// What stands for the field that has the keys while it is not drawn and
    /// comes back, so that they are its own again then: what is typed until
    /// then is no card's key. So it stands for a card in a conversation that
    /// is scrolled out of view, which its list does not draw. The window has
    /// the keys of what is gone for good. It is drawn before the place, so
    /// that a field drawn there is the one that has them.
    pub(crate) fn keys_held(&self, window: &Window, cx: &App) -> Option<AnyElement> {
        let focused = (window.focused(cx)).filter(|focused| *focused != self.focus)?;
        let held = div().absolute().size_0();
        let card = (self.inline_cards.values()).find(|card| card.holds(&focused, cx));
        match card {
            // Its fields stand in it, and answer to its keys. The key for the
            // next card brings it back into view.
            Some(card) => {
                let field = (card.focus != focused).then(|| div().track_focus(&focused));
                let held = held.key_context(keys::THREAD_CONTEXT);
                Some(held.track_focus(&card.focus).children(field))
            }
            None => (self.coming_back(window, cx)).then(|| held.track_focus(&focused)),
        }
        .map(IntoElement::into_any_element)
    }

    /// What stands over the place, the later over the earlier.
    pub(crate) fn layers(
        &mut self,
        palette: Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut layers = Vec::new();
        layers.extend(
            self.notice_toast(palette, window, cx)
                .map(IntoElement::into_any_element),
        );
        // The switcher's list stands over whatever shows, to the right of
        // the rail's head.
        if let Some(at) = self.switching {
            layers.push(self.switcher(at, palette, window, cx).into_any_element());
        }
        // The image open over the window, where one is, over that: over
        // whatever shows, the settings and the first run with it.
        if let Some(open) = &self.image_open {
            layers.push(self.image_layer(open, window, cx).into_any_element());
        }
        // The menu at the pointer, a picture's among them, over that: Esc
        // shuts it before the image.
        layers.extend(
            self.menu_at_layer(window, cx)
                .map(IntoElement::into_any_element),
        );
        // The cheatsheet stands over the window (About and Feedback stand in
        // the kit's Dialog layer, synced at the start of the frame).
        if self.show_keys {
            layers.push(self.keys_layer(palette, window, cx));
        }
        layers.extend(self.go_to_layer(palette, window, cx));
        layers
    }

    /// The settings stand where the list and the conversation do: their
    /// sections in the list column, and the chosen one's pane beside it.
    pub(crate) fn settings_place(
        &self,
        palette: Palette,
        top: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let rail = self.rail(palette, top, cx).into_any_element();
        let settings = self.talk_settings(palette, top, window, cx);
        [rail].into_iter().chain(settings).collect()
    }

    /// The Yard view stands where the list and the conversation do: its own
    /// list column, with the entries the window lists, and the chosen
    /// entry's pane beside it. A yard that is away may have no `model`.
    pub(crate) fn yard_place(
        &self,
        model: Option<&Model>,
        palette: Palette,
        top: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let rail = self.rail(palette, top, cx).into_any_element();
        let view = self.yard_view(model, palette, top, window, cx);
        [rail].into_iter().chain(view).collect()
    }

    /// The Pages sheet stands where the list and the conversation do: its
    /// list column and the page shown.
    pub(crate) fn pages_place(
        &self,
        palette: Palette,
        top: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let rail = self.rail(palette, top, cx).into_any_element();
        let view = self.pages_view(palette, top, window, cx);
        // A page that had the keys keeps them while another of its versions is
        // read, or once it stopped, and is not drawn then: something has to
        // stand for it, as for the line below. The page itself comes after
        // it, and where it is drawn the keys are its own.
        let page = (self.pages.focus.as_ref()).filter(|focus| focus.is_focused(window));
        let held = page.map(|page| {
            let held = div().absolute().size_0().track_focus(page);
            held.into_any_element()
        });
        held.into_iter().chain([rail]).chain(view).collect()
    }

    /// The screen of a yard that is away, which says `why`, under the yard's
    /// head and what starts it: there is no list beside it, since what its
    /// rows would open is not there.
    pub(crate) fn away_place(
        &self,
        why: &str,
        palette: Palette,
        top: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let rail = self.rail(palette, top, cx).into_any_element();
        let screen = div()
            .flex_1()
            .min_h_0()
            .flex()
            .child(self.away(why, palette, cx));
        let screen = self.under_yard_head("list band", screen, top, palette, cx);
        // The line keeps the focus it had, or starts with, and is not drawn
        // here: something has to stand for it, or nothing in the window hears
        // a key or a menu's command, Start Yard among them.
        let line = self.line.focus_handle(cx);
        let held = (line.is_focused(window)).then(|| {
            let held = div().absolute().size_0().track_focus(&line);
            held.into_any_element()
        });
        [rail, screen].into_iter().chain(held).collect()
    }

    /// The first run fills the window: there is no yard yet whose rows a
    /// rail or a list would show, and one that answers before it is over
    /// waits under it. On the window's top line stand the two ways to
    /// somewhere else: another yard, where the settings list one, and the
    /// settings.
    pub(crate) fn first_run_place(
        &self,
        palette: Palette,
        top: f32,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let several = self.several_yards();
        let settings = button_plain("settings", "Settings")
            .on_click(cx.listener(|this, _, window, cx| this.toggle_settings(window, cx)));
        let head = div()
            .debug_selector(|| "setup top".to_string())
            .h(px(top))
            .w_full()
            .flex_none()
            .flex()
            .items_center()
            .child(
                div()
                    // The chip's own room makes up the rest, so that its name
                    // stands where a list's head has it.
                    .w(px(RAIL + HEAD_INSET - 8.))
                    .flex_none()
                    .child(div().w(px(RAIL)).child(self.rail_top_part(cx))),
            )
            .children(several.then(|| {
                self.yard_button(palette, cx)
                    .px_2()
                    .h(rems(CONTROL_H / 16.))
                    .rounded(px(RADIUS_CONTROL))
            }))
            .child(div().flex_1())
            .child(div().flex_none().pr(px(HEAD_TRAIL)).child(tipped(
                settings,
                "settings",
                tip_of("Settings", Some(spell("secondary-,", MAC))),
            )));
        let place = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(head)
            .children(self.blocked_rows(palette, cx))
            .children(
                self.first_run
                    .clone()
                    .map(|first_run| div().flex_1().min_h_0().flex().child(first_run)),
            );
        vec![place.into_any_element()]
    }

    /// The question before stopping hangs from the Yard view's Stop, over the
    /// view as it is, and what was there is back once it is answered.
    pub(crate) fn stop_place(
        &self,
        model: &Model,
        palette: Palette,
        top: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        self.yard_place(Some(model), palette, top, window, cx)
    }

    /// A session's screen where the pane of what is open would be, whatever
    /// that is, beside the list that stood there with it, or the yardmaster's
    /// column beside Build. The settings' list goes with them, since each of
    /// its rows is a page of theirs.
    pub(crate) fn screen_place(
        &self,
        model: &Model,
        open: &super::screen::ScreenOpen,
        palette: Palette,
        top: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let rail = self.rail(palette, top, cx).into_any_element();
        let list = self.list_stands().then(|| {
            if self.agents_shown() {
                self.yard_list(Some(model), palette, top, window, cx)
            } else if self.pages_shown() {
                self.pages_column(palette, top, window, cx)
            } else {
                self.list(model, palette, top, window, cx)
            }
        });
        let pane = self.screen_pane(open, window, cx).into_any_element();
        [rail].into_iter().chain(list).chain([pane]).collect()
    }

    /// Whether the open pane's own head names the yard where no list does: a
    /// conversation's, and Lines' places, but where one is gone and has no
    /// head.
    fn pane_names_yard(&self, model: &Model) -> bool {
        if matches!(self.rail_view(), super::views::View::Plugin(_)) {
            return true;
        }
        match model.selected() {
            Some(
                Selected::Conversation(_)
                | Selected::AllYards
                | Selected::Arrivals
                | Selected::NoLine
                | Selected::Bead(_),
            ) => true,
            Some(Selected::Line(depot)) => model.depot(depot).is_some(),
            Some(Selected::Flow(depot, name, kind)) => model.flow(depot, name, kind).is_some(),
            _ => false,
        }
    }

    /// The window as it usually stands: the list, what is open in it, and at
    /// its right the bead drawer or the context drawer where one is open. The
    /// context drawer is never drawn over the pane: where the window has no
    /// room for the three the list gives way, and under that the pane too
    /// ([`super::metrics::context_room`]).
    pub(crate) fn main_place(
        &self,
        model: &Model,
        palette: Palette,
        top: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let rail = self.rail(palette, top, cx).into_any_element();
        // A bead over the whole pane, opened from Lines or from the sidebar
        // of Work.
        if self.bead_full
            && let Some(id) = self.inspected_bead()
        {
            let page = div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .h_full()
                .child(self.inspector_toolbar(id, palette, cx))
                .child(self.expanded_bead(model, id, palette, window, cx));
            if !self.home_open {
                self.recheck_page(window, cx);
            }
            return vec![rail, page.into_any_element()];
        }
        if self.home_open {
            let page = self.home_page(palette, window, cx);
            let panel = self.talk_drawer(model, palette, window, cx);
            let beside = self.home_beside(window);
            let work = div()
                .relative()
                .flex()
                .flex_1()
                .min_w_0()
                .h_full()
                .child(page)
                .children(panel.map(|panel| {
                    match beside {
                        true => panel.into_any_element(),
                        // Without the room beside it the sidebar stands over it.
                        false => div()
                            .absolute()
                            .top_0()
                            .right_0()
                            .h_full()
                            .occlude()
                            .child(panel)
                            .into_any_element(),
                    }
                }));
            return vec![rail, work.into_any_element()];
        }
        // Where no list stands, the pane names the yard itself: Build's too,
        // in a window too narrow for the column beside it, so that what is
        // saved there is never saved in a yard nothing names.
        let stands = self.list_stands();
        let list = stands.then(|| self.list(model, palette, top, window, cx));
        // The picture of the shared pieces stands them where the pane is.
        #[cfg(debug_assertions)]
        if std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("pieces") {
            let pieces = super::ui::gallery(palette).into_any_element();
            return list.into_iter().chain([pieces]).collect();
        }
        // A context drawer with no room beside the pane is a page of its own.
        let context = self
            .context_drawer(model, palette, cx)
            .map(IntoElement::into_any_element);
        if self.context_paged() && context.is_some() {
            return [rail].into_iter().chain(context).collect();
        }
        let talk = self.talk(model, palette, window, cx).into_any_element();
        let talk = match stands || self.pane_names_yard(model) {
            true => talk,
            false => {
                let body = div().flex_1().min_h_0().flex().child(talk);
                self.under_yard_head("list band", body, top, palette, cx)
            }
        };
        let bead = self
            .talk_drawer(model, palette, window, cx)
            .map(IntoElement::into_any_element);
        [rail]
            .into_iter()
            .chain(list)
            .chain([talk])
            .chain(bead)
            .chain(context)
            .collect()
    }
}
