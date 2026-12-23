//! A group's prompt edited from the Yard view's Agent Groups page: the ⋯
//! menu's Edit Prompt…, or the one in the group's Edit panel, opens the
//! editor of `stagefile.rs` in a sheet over the pane, with the yardmaster's
//! conversation in the list's place, as it stands beside Build, to ask about
//! the text. The prompt is read through a
//! depot's `Line`, as Build reads it, so the window first finds a depot
//! whose line names the group (`prompt_depots`, one read after another)
//! and the model keeps that line while the editor stands
//! (`Model::open_assist`). The editor, its review, its gate and its save
//! are `stagefile.rs`'s, unchanged. Nothing typed goes with a press that did
//! not ask for it: what was changed in the Edit panel is kept while the
//! prompt is edited and stands again after it, and a prompt with text typed
//! stands again where the person left the view and came back.

use gpui::{
    AnyElement, Context, Div, Focusable as _, InteractiveElement, IntoElement, ParentElement,
    Styled, Window, div, px, rems,
};

use super::Footplate;
use super::agents::GroupDraft;
use super::bead::Thread;
use super::build::{sheet_from, sheet_head};
use super::metrics::{BUILD_COLUMN, PANE_HEAD, grown};
use super::stagefile::EditAt;
use super::ui;
use super::yard::YardEntry;
use crate::api::Route;
use crate::model::{self, Model, PromptOwner};
use crate::select;
use crate::theme::{Palette, TYPE_META};

/// The editor of a group's prompt while it stands in the Yard view: the
/// group, the depots whose line may name its prompt and the one being
/// tried, and whether the editor has opened over what that line read.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct GroupPrompt {
    pub group: String,
    pub depots: Vec<String>,
    pub at: usize,
    pub opened: bool,
    /// The group's Edit panel as it stood when its Edit Prompt… was pressed,
    /// which stands again once the prompt's editor has shut.
    pub panel: Option<GroupDraft>,
}

impl GroupPrompt {
    /// The depot whose line is read, or was.
    pub(crate) fn depot(&self) -> &str {
        self.depots.get(self.at).map_or("", String::as_str)
    }

    fn owner(&self) -> PromptOwner {
        PromptOwner::Group(self.group.clone())
    }
}

/// What the sheet says while a depot's line is being read.
const READING: &str = "Reading the prompt\u{2026}";

/// The depots whose line may name `group`'s prompt, in the order they are
/// tried: those with a route of their own that names the group, as the yard
/// serves them, then, where a yard default names it, every other depot.
/// None where no route names the group: no line reads its prompt then.
pub(crate) fn prompt_depots(group: &str, routes: &[Route], depots: &[String]) -> Vec<String> {
    let names = |route: &&Route| route.links().any(|(name, _)| name == group);
    let own: Vec<&str> = routes
        .iter()
        .filter(names)
        .filter_map(|route| route.depot.as_deref())
        .filter(|depot| !depot.is_empty())
        .collect();
    let default = routes
        .iter()
        .filter(names)
        .any(|route| route.depot.as_deref().unwrap_or("").is_empty());
    let (first, rest): (Vec<&String>, Vec<&String>) = depots
        .iter()
        .partition(|depot| own.contains(&depot.as_str()));
    let rest = match default {
        true => rest,
        false => Vec::new(),
    };
    first.into_iter().chain(rest).cloned().collect()
}

/// What Discuss puts in the yardmaster's line: one line naming the prompt
/// that is talked about, which the mail's `on` line names too.
pub(crate) fn prompt_discuss_words(group: &str, depot: &str, path: Option<&str>) -> String {
    match path {
        Some(path) => format!(
            "About the prompt of the group {group} ({}), as {depot} reads it: ",
            model::build_path_words(path, 3)
        ),
        None => format!("About the prompt of the group {group}, as {depot} reads it: "),
    }
}

/// Whether an editor over `at` is the one of `depot`'s prompt of `owner`.
fn editor_is(at: &EditAt, depot: &str, owner: &PromptOwner) -> bool {
    match at {
        EditAt::Prompt {
            depot: of,
            owner: whose,
        }
        | EditAt::RoleFile {
            depot: of,
            owner: whose,
            ..
        } => of == depot && whose == owner,
        EditAt::StageFile(_) | EditAt::FlowFile { .. } => false,
    }
}

impl Footplate {
    /// Edit Prompt… on a group's row: the editor is asked for, and opens
    /// once a depot's line has told the prompt (`sync_group_prompt`).
    pub(crate) fn edit_group_prompt(&mut self, name: &str, cx: &mut Context<Self>) {
        self.next_act();
        let Some(model) = self.model.as_ref().filter(|model| model.is_operator()) else {
            return;
        };
        let served: Vec<String> = (model.depots().iter())
            .map(|depot| depot.name.clone())
            .collect();
        let depots = prompt_depots(name, model.routes().unwrap_or_default(), &served);
        if depots.is_empty() {
            return self.notice(
                format!("no route names {name}, so no line reads its prompt"),
                cx,
            );
        }
        self.agents_prompt = Some(GroupPrompt {
            group: name.to_string(),
            depots,
            at: 0,
            opened: false,
            panel: None,
        });
        cx.notify();
    }

    /// Edit Prompt… in the group's Edit panel: the panel makes room for the
    /// prompt's editor and keeps what was changed in it, the effort typed in
    /// its field too, over the settings it was opened over. Nothing while its
    /// save is with the yard, whose answer the panel waits for.
    pub(crate) fn edit_panel_prompt(
        &mut self,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if (self.agents_editing.as_ref()).is_some_and(|draft| draft.sending) {
            return;
        }
        let now = self.draft_now(cx);
        let panel = self.agents_editing.take().map(|draft| GroupDraft {
            now: now.unwrap_or_else(|| draft.now.clone()),
            ..draft
        });
        window.focus(&self.focus.clone(), cx);
        self.edit_group_prompt(name, cx);
        match self.agents_prompt.as_mut() {
            Some(open) => open.panel = panel,
            // No line reads the prompt, which a notice says: the panel stays.
            None => self.agents_editing = panel,
        }
    }

    /// Whether the editor of a group's prompt stands in the Yard view.
    pub(crate) fn group_prompt_shown(&self) -> bool {
        self.agents_prompt.is_some()
            && self.agents_shown()
            && self.yard_entry() == YardEntry::Groups
    }

    /// Whether the yardmaster's conversation stands beside that editor
    /// ([`Footplate::group_prompt_column`]).
    pub(crate) fn group_prompt_talks(&self) -> bool {
        self.group_prompt_shown()
            && !self.settings_open
            && (self.model.as_ref()).is_some_and(|model| model.assisting() && model.room())
    }

    /// Whether `at` is the prompt whose editor has opened in the Yard view,
    /// whatever page is open now.
    pub(crate) fn group_prompt_opened(&self, at: &EditAt) -> bool {
        (self.agents_prompt.as_ref())
            .is_some_and(|open| open.opened && editor_is(at, open.depot(), &open.owner()))
    }

    /// The editor is gone, with what was typed in it: the line is Build's
    /// or the drawer's again, the list has its column back, and the Edit
    /// panel it was opened from stands as it was left.
    pub(crate) fn shut_group_prompt(&mut self, cx: &mut Context<Self>) {
        let Some(open) = self.agents_prompt.take() else {
            return;
        };
        let owner = open.owner();
        if (self.stage_edit.as_ref())
            .is_some_and(|edit| !edit.sending && editor_is(&edit.at, open.depot(), &owner))
        {
            self.stage_edit = None;
        }
        // With a change in it the panel waits for its page to be back.
        if self.agents_editing.is_none() {
            let shows = self.agent_groups_shown();
            (self.agents_editing) = (open.panel).filter(|panel| shows || panel.now != panel.read);
        }
        self.change(cx, Model::close_assist);
        cx.notify();
    }

    /// At the start of each frame where a group's prompt is asked for: the
    /// model told which depot's line the editor stands on, the editor
    /// opened once that line has told the prompt, the next depot tried
    /// where it names none, and the whole let go once the editor has shut
    /// (Cancel, a save) or the Yard view shows another page. With text typed
    /// it waits there instead, out of the way, for the page to be back.
    pub(crate) fn sync_group_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.agents_prompt.clone() else {
            return;
        };
        let (depot, owner) = (open.depot().to_string(), open.owner());
        // Cancel and a save both leave no editor, the save perhaps once the
        // page was left. What it did the toast says, since no panel stands
        // under the sheet to say it.
        if open.opened
            && !(self.stage_edit.as_ref()).is_some_and(|edit| editor_is(&edit.at, &depot, &owner))
        {
            let saved = (self.stage_saved.as_ref())
                .filter(|saved| editor_is(&saved.at, &depot, &owner))
                .map(|saved| saved.words.clone());
            self.shut_group_prompt(cx);
            if let Some(words) = saved {
                self.done(format!("{}: {words}", open.group), cx);
            }
            return;
        }
        if !self.group_prompt_shown() || self.model.is_none() {
            let typed = (self.stage_edit.as_ref())
                .filter(|edit| editor_is(&edit.at, &depot, &owner))
                .is_some_and(|edit| edit.sending || edit.changed(cx));
            return match typed {
                true if (self.model.as_ref()).is_some_and(|model| model.assist().is_some()) => {
                    self.change(cx, Model::close_assist)
                }
                true => {}
                false => self.shut_group_prompt(cx),
            };
        }
        if self.model.as_ref().and_then(Model::assist) != Some(depot.as_str()) {
            let on = depot.clone();
            return self.change(cx, move |model| model.open_assist(&on));
        }
        if open.opened {
            return;
        }
        let Some(model) = self.model.as_ref() else {
            return;
        };
        if !model.line_offered() {
            self.shut_group_prompt(cx);
            return self.notice(
                "this yard does not serve its lines to this window".to_string(),
                cx,
            );
        }
        let read = model
            .line_now(&depot)
            .map(|line| model::line_prompt_of(line, &owner).cloned());
        let failed = model.line_notice().is_some();
        match read {
            Some(Some(prompt)) if model::prompt_editable(&prompt) => {
                self.edit_prompt(&depot, &owner, &prompt, window, cx);
                let stands = (self.stage_edit.as_ref())
                    .is_some_and(|edit| editor_is(&edit.at, &depot, &owner));
                match (stands, self.agents_prompt.as_mut()) {
                    (true, Some(open)) => open.opened = true,
                    // Another editor stands with text of its own: it said so.
                    _ => self.shut_group_prompt(cx),
                }
            }
            Some(Some(prompt)) => {
                let why = [&prompt.why, &prompt.error]
                    .into_iter()
                    .find(|words| !words.is_empty())
                    .cloned()
                    .unwrap_or_else(|| "it cannot be edited here".to_string());
                self.shut_group_prompt(cx);
                self.notice(format!("the prompt of {}: {why}", open.group), cx);
            }
            // This depot's line names no prompt of the group, or could not
            // be read: the next is tried.
            Some(None) | None if read.is_some() || failed => {
                match open.at + 1 < open.depots.len() {
                    true => {
                        if let Some(open) = self.agents_prompt.as_mut() {
                            open.at += 1;
                        }
                        cx.notify();
                    }
                    false => {
                        self.shut_group_prompt(cx);
                        self.notice(
                            format!("no depot's line reads a prompt of {}", open.group),
                            cx,
                        );
                    }
                }
            }
            // Still being read.
            _ => {}
        }
    }

    /// The `agents-prompt` shot: builders' prompt open in its editor, as Edit
    /// Prompt… on its ⋯ menu leaves it, once the groups and the routes that
    /// say which depot reads it are both read.
    #[cfg(debug_assertions)]
    pub(crate) fn shot_group_prompt(&mut self, cx: &mut Context<Self>) {
        let read = (self.model.as_ref())
            .is_some_and(|model| model.groups().is_some() && model.routes().is_some());
        if read
            && self.agents_prompt.is_none()
            && std::env::var("FOOTPLATE_SHOT").as_deref() == Ok("agents-prompt")
        {
            self.edit_group_prompt("builders", cx);
        }
    }

    /// The `on` line of a mail written beside the editor: the view and the
    /// depot the prompt was read for.
    pub(crate) fn group_prompt_on(&self) -> String {
        let depot = (self.agents_prompt.as_ref()).map_or("", GroupPrompt::depot);
        model::on_line(&[YardEntry::Groups.title(), depot])
    }

    /// Discuss: what the person will talk about goes in the yardmaster's
    /// line beside the editor, with the focus.
    fn discuss_group_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.agents_prompt.clone() else {
            return;
        };
        let Some(model) = self.model.as_ref().filter(|model| model.assisting()) else {
            return;
        };
        let path = model
            .line_read_for(open.depot())
            .and_then(|line| model::line_prompt_of(line, &open.owner()))
            .map(|prompt| prompt.path.clone());
        let words = prompt_discuss_words(&open.group, open.depot(), path.as_deref());
        let typed = self.line.read(cx).value().to_string();
        self.set_line_in_window(model::build_discuss_line(&typed, &words), Some(window), cx);
        window.focus(&self.line.focus_handle(cx), cx);
    }

    /// The yardmaster's conversation in the list's place while the editor
    /// stands, where the window has the room for it and the yard has a
    /// yardmaster: the column Build has beside its line.
    pub(crate) fn group_prompt_column(
        &self,
        model: &Model,
        palette: Palette,
        top: f32,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        if !self.group_prompt_talks() {
            return None;
        }
        let thread = self
            .talk_conversation(model, model::YARDMASTER, Thread::Column, palette, cx)
            .into_any_element();
        Some(
            self.column_of(grown(BUILD_COLUMN), thread, palette, top, cx)
                .debug_selector(|| "agents prompt column".to_string()),
        )
    }

    /// The sheet the prompt's editor stands in, over the Agent Groups pane
    /// under its head: its head names the prompt, its group and the depot
    /// it was read for, with Discuss where the yardmaster stands beside it;
    /// under it the prompt's file, and the editor whole. While the line is
    /// being read it says so.
    pub(crate) fn group_prompt_sheet(
        &self,
        pane: f32,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let open = self
            .agents_prompt
            .as_ref()
            .filter(|_| self.group_prompt_shown())?;
        let model = self.model.as_ref()?;
        let (depot, owner) = (open.depot(), open.owner());
        let mono = select::mono(cx);
        let discuss = (model.assisting() && model.room() && open.opened).then(|| {
            ui::button_bezel("agents prompt discuss", "Discuss")
                .on_click(cx.listener(|this, _, window, cx| this.discuss_group_prompt(window, cx)))
        });
        let head = div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(
                sheet_head(
                    "Prompt",
                    &open.group,
                    format!("as {depot} reads it"),
                    mono.clone(),
                    palette,
                )
                .flex_1()
                .min_w_0(),
            )
            .children(discuss);
        let path = model
            .line_read_for(depot)
            .and_then(|line| model::line_prompt_of(line, &owner))
            .map(|prompt| model::build_path_words(&prompt.path, 4));
        let from = sheet_from(
            path,
            Some("read when each of its sessions starts".to_string()),
            mono,
            palette,
        );
        let mut parts = vec![head.into_any_element(), from.into_any_element()];
        match self.prompt_sheet(depot, &owner, "agents prompt", palette, cx) {
            Some(editor) => parts.push(editor.into_any_element()),
            None => parts.push(
                div()
                    .debug_selector(|| "agents prompt reading".to_string())
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(READING)
                    .into_any_element(),
            ),
        }
        let layer = self.build_layer("agents prompt sheet", parts, false, pane, palette, cx);
        Some(
            div()
                .absolute()
                .top(px(PANE_HEAD))
                .left_0()
                .right_0()
                .bottom_0()
                .child(layer)
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_group_s_prompt_is_read_for_the_depots_whose_routes_name_it() {
        let route = |depot: Option<&str>, group: &str, other: &[&str]| Route {
            depot: depot.map(String::from),
            group: group.to_string(),
            otherwise: (other.iter())
                .map(|name| crate::api::RouteLink {
                    name: name.to_string(),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        };
        let depots = ["web", "api", "docs"].map(String::from);
        let routes = [
            route(Some("api"), "builders", &[]),
            route(Some("docs"), "checkers", &["reviewers"]),
            route(None, "workers", &["builders"]),
        ];
        // Its own depot first, then every other, since a yard default names
        // it after another group.
        assert_eq!(
            prompt_depots("builders", &routes, &depots),
            ["api", "web", "docs"]
        );
        // Named in one depot's chain alone.
        assert_eq!(prompt_depots("reviewers", &routes, &depots), ["docs"]);
        assert_eq!(
            prompt_depots("workers", &routes, &depots),
            ["web", "api", "docs"]
        );
        assert!(prompt_depots("elders", &routes, &depots).is_empty());
        assert_eq!(
            prompt_discuss_words("builders", "web", Some("roles/builder.md")),
            "About the prompt of the group builders (roles/builder.md), as web reads it: "
        );
    }
}
