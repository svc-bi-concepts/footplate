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
    pub(super) fn next_view(&self, by: isize) -> View {
        let rail = self.plugin_rail();
        let current = self.rail_view();
        let at = rail.iter().position(|v| v == &current).unwrap_or(0);
        rail[(at as isize + by).rem_euclid(rail.len() as isize) as usize].clone()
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
