//! What stands at the rail's right, a function for each place: the settings,
//! the Yard view, the Pages, the screen of a yard that is away, the first
//! run, the question before stopping, and the list with what is open beside
//! it. A place gives the elements it adds to the window, from the left to
//! the right, and each of them is drawn by the file its view is in. Which
//! place shows is picked by `Footplate`'s `Render` (`src/window.rs`), which
//! draws the rail before it and stacks the layers over it.

use gpui::{AnyElement, Context, Window, div, prelude::*};

use super::Footplate;
use super::state::SwitchFor;
use crate::model::Model;
use crate::theme::Palette;

impl Footplate {
    /// The settings stand as their sheet, with their own sections, over
    /// whatever stood open: no rows beside them.
    pub(crate) fn settings_place(
        &self,
        palette: Palette,
        top: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let column = self.away_column(palette, top, window, cx);
        let sheet = self.talk_settings(palette, top, cx);
        column.into_iter().chain([sheet]).collect()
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
        self.yard_view(model, palette, top, window, cx)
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
        self.pages_view(palette, top, window, cx)
    }

    /// The screen of a yard that is away, which says `why`.
    pub(crate) fn away_place(
        &self,
        why: &str,
        palette: Palette,
        top: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let column = self.away_column(palette, top, window, cx);
        let screen = self.away(why, palette, cx).into_any_element();
        column.into_iter().chain([screen]).collect()
    }

    /// The first run stands where a conversation will be: beside the rows
    /// of a yard that answered before it was over (`model`), or alone.
    pub(crate) fn first_run_place(
        &self,
        model: Option<&Model>,
        palette: Palette,
        top: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let list = model.map(|model| self.list(model, palette, top, window, cx));
        let first_run = self.first_run.clone().map(IntoElement::into_any_element);
        list.into_iter().chain(first_run).collect()
    }

    /// The question before stopping stands where the conversation is, and
    /// what was there is back once it is answered.
    pub(crate) fn stop_place(
        &self,
        model: &Model,
        palette: Palette,
        top: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let list = self.list(model, palette, top, window, cx);
        let question = self.stop_question(
            self.switch_question
                .as_ref()
                .expect("the question is asked"),
            palette,
            cx,
        );
        vec![list, question.into_any_element()]
    }

    /// The window as it usually stands: the list, what is open in it, and at
    /// its right the bead drawer or the context drawer where one is open.
    pub(crate) fn main_place(
        &self,
        model: &Model,
        palette: Palette,
        top: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let list = self.list(model, palette, top, window, cx);
        let talk = self.talk(model, palette, window, cx).into_any_element();
        let bead = self
            .talk_drawer(model, palette, cx)
            .map(IntoElement::into_any_element);
        let context = self
            .context_drawer(model, palette, window, cx)
            .map(IntoElement::into_any_element);
        [list, talk]
            .into_iter()
            .chain(bead)
            .chain(context)
            .collect()
    }

    /// The column beside the screen of a yard that is away, and beside the
    /// settings while it is: its status row, with none of its rows, since
    /// what they open is not there. Only a yard of this machine has one; one
    /// at an address, the one yard the environment names, and one being set
    /// up here have none. One that is reconnecting keeps its rows with it.
    fn away_column(
        &self,
        palette: Palette,
        top: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        match (&self.down, &self.model) {
            (Some(_), _) if self.reconnecting() => None,
            // The Yard view has a column of its own, with the status row.
            (Some(_), _) if self.agents_shown() => None,
            (Some(_), _)
                if !matches!(self.switch_for(), SwitchFor::Far) && self.first_run.is_none() =>
            {
                let column = self.column(div().flex_1(), palette, top, window, cx);
                Some(column.into_any_element())
            }
            _ => None,
        }
    }
}
