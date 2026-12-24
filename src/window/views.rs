//! Rail navigation follows the currently enabled plugins after Lines.
use super::Footplate;
use crate::{model::Mode, plugins::Plugin, settings::Over};
use gpui::{Context, Window};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum View {
    Mode(Mode),
    Plugin(Arc<Plugin>),
}
/// Where a step along the rail goes: a view, or Work and the Pages, which
/// stand first and last in the rail's top group and are no view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Stop {
    Work,
    View(View),
    Pages,
}
impl View {
    pub(super) fn name(&self) -> &str {
        match self {
            Self::Mode(m) => m.name(),
            Self::Plugin(p) => &p.id,
        }
    }
    pub(super) fn label(&self) -> &str {
        match self {
            Self::Mode(m) => m.label(),
            Self::Plugin(p) => &p.label,
        }
    }
}
impl Footplate {
    pub(super) fn plugin_rail(&self) -> Vec<View> {
        Mode::ALL
            .into_iter()
            .map(View::Mode)
            .chain(
                self.installed
                    .iter()
                    .filter(|p| p.enabled)
                    .cloned()
                    .map(View::Plugin),
            )
            .collect()
    }
    /// The stop `by` on from the one that shows, around the ends: the views
    /// in the rail's order, Work before them, then the Pages where they can be opened. The
    /// Yard and the settings are not in the round, and a step from one of
    /// them is from the view under it.
    pub(super) fn next_stop(&self, by: isize) -> Stop {
        let pages = (self.pages_open_here() || self.pages_shown()).then_some(Stop::Pages);
        let work = self.model.is_some().then_some(Stop::Work);
        let round: Vec<Stop> = (work.into_iter())
            .chain(self.plugin_rail().into_iter().map(Stop::View))
            .chain(pages)
            .collect();
        let current = match self.pages_shown() {
            true => Stop::Pages,
            false if self.work_shown() => Stop::Work,
            false => Stop::View(self.rail_view()),
        };
        let at = round.iter().position(|v| v == &current).unwrap_or(0);
        round[(at as isize + by).rem_euclid(round.len() as isize) as usize].clone()
    }
    /// Whether Work stands over the open row: it was opened, and there is a
    /// yard's work to show, as the yard has it or as it was last seen.
    pub(super) fn work_shown(&self) -> bool {
        self.home_open && self.has_rows()
    }
    /// Whether there is a yard's own to show: it answers, or it reconnects
    /// and stands as it was last seen.
    pub(super) fn has_rows(&self) -> bool {
        self.model.is_some() && self.first_run.is_none() && self.answers_or_tries()
    }
    /// Opens what the settings kept over the rail's mode, as the window
    /// starts. A view that is not installed any more, or is off, is Lines.
    pub(super) fn open_kept_rail(&mut self) {
        match &self.settings.rail.over {
            Some(Over::Work) => self.home_open = true,
            Some(Over::Pages) => self.pages.open = true,
            Some(Over::Yard) => self.agents_open = true,
            Some(Over::View(id)) => {
                let mut installed = self.installed.iter();
                self.panel.plugin = installed.find(|p| p.enabled && p.id == *id).cloned();
            }
            None => {}
        }
    }
    /// Keeps what the rail has open for the next start, however it came to
    /// be open. Called as each frame starts.
    pub(super) fn sync_rail(&mut self, cx: &mut Context<Self>) {
        let over = match &self.panel.plugin {
            _ if self.agents_open => Some(Over::Yard),
            _ if self.pages.open => Some(Over::Pages),
            _ if self.home_open => Some(Over::Work),
            Some(plugin) if self.mode() == Mode::Timetable => Some(Over::View(plugin.id.clone())),
            _ => None,
        };
        if over != self.settings.rail.over {
            self.set(self.settings.clone().with_over(over), cx);
        }
    }
    pub(super) fn rail_view(&self) -> View {
        if let Some(p) = &self.panel.plugin
            && self.mode() == Mode::Timetable
        {
            return View::Plugin(p.clone());
        }
        View::Mode(self.mode())
    }
    pub(super) fn show_view(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        match view {
            View::Mode(m) => self.set_mode(m, window, cx),
            View::Plugin(p) if self.installed.contains(&p) && p.enabled => {
                self.open_panel(p, window, cx)
            }
            _ => {}
        }
    }
}
