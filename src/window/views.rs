//! Rail navigation follows the currently enabled plugins after Lines.
use super::Footplate;
use crate::{model::Mode, plugins::Plugin};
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
        let pages = self.pages_open_here().then_some(Stop::Pages);
        let work = self.model.is_some().then_some(Stop::Work);
        let round: Vec<Stop> = (work.into_iter())
            .chain(self.plugin_rail().into_iter().map(Stop::View))
            .chain(pages)
            .collect();
        let current = match self.pages_shown() {
            true => Stop::Pages,
            false if self.home_open => Stop::Work,
            false => Stop::View(self.rail_view()),
        };
        let at = round.iter().position(|v| v == &current).unwrap_or(0);
        round[(at as isize + by).rem_euclid(round.len() as isize) as usize].clone()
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
