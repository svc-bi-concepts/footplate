//! What the flow itself says of who works a stage, in its panel, on a yard
//! that takes a flow whole: the role whose seats take its beads, how many of
//! them run at once, and whether those seats' conditions hold. Each is a
//! change of the line that waits for its save (`build/draft.rs`), so it is
//! set on any machine's yard. Where the depot has a number or a pace of its
//! own, that is the one in force and the one shown.
use super::*;
use crate::line_draft::{RoleSet, Step, set_held, stage_max, stage_pace_off};

/// What the rows of the picked stage hold.
pub(crate) struct BuildRole {
    pick: BuildPick,
    role: Picker,
    pub(crate) max: Entity<InputState>,
    /// The number the field was given last: another on the line is an Undo, or
    /// the line read again.
    given: Option<u64>,
    /// Why the last change was not taken.
    held: Option<String>,
}

const MAX_RULE: &str = "At once is a whole number from 1, or empty for no limit of its own.";

/// The number typed for how many beads run at once: `Some(None)` for none, and
/// nothing where it is no such number.
fn typed_max(text: &str) -> Option<Option<u64>> {
    match text.trim() {
        "" => Some(None),
        text => text.parse().ok().filter(|max| *max > 0).map(Some),
    }
}

impl Footplate {
    /// The picked stage of the line that shows, where its record can be set.
    fn role_stage(&self) -> Option<(&BuildPick, &LineStage)> {
        let (pick, model) = (self.build_pick.as_ref()?, self.model.as_ref()?);
        self.build_picked_place()?;
        let flow = (model.line_read_for(&pick.depot)?.flows.iter())
            .find(|flow| flow.name == pick.flow && flow.flow_type == pick.flow_type)
            .filter(|flow| self.flow_changes(flow) == Some(LineChanges::Draft))?;
        let stage = (flow.stages.iter()).find(|at| at.stage == pick.stage && !at.terminal)?;
        Some((pick, stage))
    }

    pub(super) fn sync_role(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((pick, stage)) = self.role_stage() else {
            self.build_role = None;
            return;
        };
        let role = (stage.role.as_ref()).map_or(String::new(), |record| record.role.clone());
        let max = stage_max(stage);
        let pick = pick.clone();
        let model = self.model.as_ref();
        let mut names = model
            .map(|m| m.build_roles(&pick.depot))
            .unwrap_or_default();
        if !role.is_empty() && !names.contains(&role) {
            names.push(role.clone());
        }
        let none = Choice::new(String::new(), "No role", "build role none");
        let roles = (names.into_iter()).map(|name| {
            let at = format!("build role {name}");
            Choice::new(name.clone(), name, at)
        });
        let items: Vec<Choice> = std::iter::once(none).chain(roles).collect();
        let make = |searchable: bool, window: &mut Window, cx: &mut Context<Self>| {
            Picker::new(
                searchable,
                |this, value, window, cx| {
                    window.focus(&this.focus, cx);
                    this.set_role(RoleSet::Role(value), cx);
                },
                window,
                cx,
            )
        };
        let text = max.map_or(String::new(), |max| max.to_string());
        let mut fields = match self.build_role.take().filter(|fields| fields.pick == pick) {
            Some(fields) => fields,
            None => {
                let seed = text.clone();
                let field = cx.new(|cx| {
                    InputState::new(window, cx)
                        .placeholder("No limit of its own")
                        .default_value(seed)
                });
                cx.subscribe_in(&field, window, |this, _, event: &InputEvent, _, cx| {
                    if matches!(event, InputEvent::Change) {
                        this.type_max(cx);
                    }
                })
                .detach();
                BuildRole {
                    pick,
                    role: make(items.len() > SEARCH_AT, window, cx),
                    max: field,
                    given: max,
                    held: None,
                }
            }
        };
        if fields.given != max {
            fields.given = max;
            if typed_max(&fields.max.read(cx).value()) != Some(max) {
                (fields.max).update(cx, |field, cx| field.set_value(text, window, cx));
            }
            fields.held = None;
        }
        fields.role.sync(items, &role, make, window, cx);
        self.build_role = Some(fields);
    }

    /// A number typed stands on the line at once where it is one, or empty.
    fn type_max(&mut self, cx: &mut Context<Self>) {
        let Some(fields) = self.build_role.as_mut() else {
            return;
        };
        match typed_max(&fields.max.read(cx).value()) {
            Some(max) if max == fields.given => fields.held = None,
            Some(max) => return self.set_role(RoleSet::Max(max), cx),
            None => fields.held = Some(MAX_RULE.to_string()),
        }
        cx.notify();
    }

    /// Sets one field of the picked stage's record, as a change of the line.
    fn set_role(&mut self, set: RoleSet, cx: &mut Context<Self>) {
        if self.line_held() {
            return;
        }
        let Some((pick, stage)) = self.role_stage() else {
            return;
        };
        let (pick, held) = (pick.clone(), set_held(stage, &set));
        if held.is_none() {
            let stage = pick.stage.clone();
            self.draft_take(&pick.depot, &pick.flow_type, Step::Set { stage, set }, cx);
        }
        if let Some(fields) = self.build_role.as_mut() {
            fields.held = held;
        }
        cx.notify();
    }

    pub(super) fn role_open(&self, window: &Window, cx: &App) -> bool {
        self.build_role.as_ref().is_some_and(|fields| {
            fields.role.is_open(cx) || fields.max.focus_handle(cx).is_focused(window)
        })
    }

    /// The rows, under who works the stage. None on one that ends the flow, or
    /// on a yard that takes no such save.
    pub(super) fn role_facts(
        &self,
        depot: &str,
        flow: &LineFlow,
        stage: &LineStage,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        let fields = self.build_role.as_ref().filter(|fields| {
            let pick = &fields.pick;
            (&*pick.depot, &pick.flow_type, &pick.stage) == (depot, &flow.flow_type, &stage.stage)
        });
        let Some(fields) = fields else {
            return Vec::new();
        };
        let held = self.line_held() || self.reconnecting();
        let off = stage_pace_off(stage);
        let pace = [
            (
                "build pace on",
                "Hold",
                Some(ui::tip_words("Hold").help(
                    "Its seats wait for their conditions, such as how far a provider is used.",
                )),
            ),
            (
                "build pace off",
                "Off",
                Some(
                    ui::tip_words("Off").help("Its beads run whatever its seats’ conditions say."),
                ),
            ),
        ];
        let pace = ui::segmented(
            "build pace",
            &pace,
            usize::from(off),
            cx.listener(|this, at: &usize, _, cx| this.set_role(RoleSet::PaceOff(*at == 1), cx)),
        );
        let quiet = |at: &'static str, words: String| {
            div()
                .debug_selector(move || at.to_string())
                .ml(rems(FACT_LABEL + 0.75))
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child(words)
        };
        let own = match (stage.depot_max.is_some(), !stage.depot_pace.is_empty()) {
            (true, true) => Some("Both numbers are"),
            (true, false) => Some("At once is"),
            (false, true) => Some("Pace is"),
            (false, false) => None,
        };
        let entries = stage.role.as_ref().map_or(0, |record| record.entries.len());
        let mut rows = vec![
            fact(
                "Role",
                div().debug_selector(|| "build role".into()).child(
                    kit_select(&fields.role)
                        .placeholder("No role")
                        .disabled(held),
                ),
                palette,
            ),
            fact(
                "At once",
                div()
                    .debug_selector(|| "build max".into())
                    .child(kit_input(&fields.max).disabled(held)),
                palette,
            ),
            fact("Pace", div().flex().child(pace), palette),
        ];
        rows.extend(own.map(|own| {
            quiet(
                "build role own",
                format!("{own} {depot}’s own, in front of the flow’s."),
            )
        }));
        rows.extend((entries > 0).then(|| {
            quiet(
                "build role entries",
                format!(
                    "{} for some of its beads, which a save keeps as they are.",
                    model::count_phrase(entries, "rule", "rules")
                ),
            )
        }));
        rows.extend(
            (fields.held.clone())
                .map(|held| quiet("build role held", held).text_color(palette.warn)),
        );
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_at_once_is_whole_and_from_one_or_none() {
        assert_eq!(typed_max(" 3 "), Some(Some(3)));
        assert_eq!(typed_max(""), Some(None));
        for wrong in ["0", "-1", "two", "1.5"] {
            assert_eq!(typed_max(wrong), None, "{wrong}");
        }
    }
}
