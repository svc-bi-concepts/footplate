//! The context drawer: what shapes one stage of a depot's flow —
//! its stage file, the group that serves it and the group's prompt —
//! or one crew member — its role and what its session reads when it
//! starts — standing at the pane's right. A press on a panel station
//! or a flow strip's knot opens the stage's; the Context button of a
//! crew member's conversation head opens the member's. Either stands
//! beside the list and the pane where the window has the room for the
//! three, beside the pane in the list's room where it has not, and as a
//! page of its own under that (`metrics::context_room`); it is never drawn
//! over the pane. It reads the depot's line through
//! `Line`, as Build does; its prompt editor is the stage file's editor
//! over the prompt (`stagefile.rs`), and its Served-by picker is
//! `line.rs`'s.

use gpui::{
    ClipboardItem, Context, Div, FocusHandle, FontWeight, SharedString, div, prelude::*, px, rems,
};

use super::Footplate;
use super::expanded_text_key;
use super::metrics::{CONTEXT_WIDTH, PANE_SIDE, READING_WIDTH, grown};
use super::motion;
use super::stagefile::{EditAt, StageAt};
use super::ui::{
    MarkShape, button_bezel, button_plain, button_symbol, kit_link, measure, status_mark, tip_of,
};
use super::words::begun;
use crate::api::{
    FlowStage, Line, LineFlow, LineGroup, LinePrompt, LineStage, PrimeDepot, PrimeFile,
    PrimeInputs, PrimeMemory, PrimeOperator,
};
use crate::model::{self, ContextSubject, Model, PromptOwner};
use crate::names;
use crate::select;
use crate::theme::{Palette, TYPE_BODY, TYPE_CODE, TYPE_LABEL, TYPE_META, TYPE_TITLE};
use gpui_kit::assets::IconName;
use gpui_kit::component::{Disableable as _, Selectable as _, Sizable as _, tab::TabBar};

/// What had the keys where a context drawer became a page, which draws none
/// of the pane: the line of the open row, or a card in its conversation.
pub(crate) struct KeysWait {
    /// The row that was open. Another one has the keys by its own rule.
    pub(crate) row: Option<model::Selected>,
    /// The card, by its bead and ask, and the part of it that had them.
    pub(crate) card: Option<((String, u64), FocusHandle)>,
}

/// Which of the drawer's tabs stands open: the stage's four — the beads at
/// it, the stage file, the serving group, the group's prompt — or the crew
/// member's two — its role, what its session reads when it starts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ContextTab {
    Beads,
    Stage,
    Group,
    Prompt,
    Role,
    Prime,
}

/// The context drawer standing at the window's right: what it stands
/// on, its tab, whether the Group tab's Served-by picker stands open,
/// and which long files stand shown whole past their fold.
pub(crate) struct ContextOpen {
    pub(crate) subject: ContextSubject,
    pub(crate) tab: ContextTab,
    pub(crate) served_open: bool,
    pub(crate) stage_whole: bool,
    pub(crate) prompt_whole: bool,
    pub(crate) role_whole: bool,
}

impl ContextOpen {
    /// The stage as the board has it, with its beads. The board is read apart
    /// from the line, by every window and not the operator's alone.
    fn board_stage<'a>(&self, model: &'a Model) -> Option<&'a FlowStage> {
        let ContextSubject::Stage {
            depot,
            flow,
            flow_type,
            stage,
        } = &self.subject
        else {
            return None;
        };
        (model.flow(depot, flow, flow_type)?.stages.iter()).find(|read| read.stage == *stage)
    }

    /// The member the drawer stands on, where it stands on one's
    /// conversation rather than on a stage.
    pub(crate) fn crew_member(&self) -> Option<&str> {
        match &self.subject {
            ContextSubject::Crew { member, .. } => Some(member),
            ContextSubject::Stage { .. } => None,
        }
    }

    /// Whether the drawer stands on the stage: a press on its station
    /// keeps the drawer and its tab.
    pub(crate) fn stands_on(&self, depot: &str, flow: &str, flow_type: &str, stage: &str) -> bool {
        matches!(&self.subject, ContextSubject::Stage {
            depot: at,
            flow: at_flow,
            flow_type: at_type,
            stage: at_stage,
        } if at == depot && at_flow == flow && at_type == flow_type && at_stage == stage)
    }
}

/// How many lines of a stage file or a prompt stand before the fold:
/// past these the drawer says how many more stand, and the whole file
/// stands behind one tap.
const FOLDED_LINES: usize = 30;

/// A long file folded: its first `shown` lines whole, with how many
/// lines stand past them. `None` where the file stands whole already. The
/// drawer folds at [`FOLDED_LINES`], Build's panel at its own.
pub(super) fn folded(text: &str, shown: usize) -> Option<(&str, usize)> {
    let mut rest = text.split_inclusive('\n');
    let mut end = 0;
    for _ in 0..shown {
        end += rest.next()?.len();
    }
    match rest.count() {
        0 => None,
        hidden => Some((&text[..end], hidden)),
    }
}

/// A herdr group's harness as the Group tab says it: its kind with its
/// model, each where the config names it, and the harness's own where
/// it names neither.
fn harness_words(group: &LineGroup) -> String {
    match (group.kind.is_empty(), group.model.is_empty()) {
        (false, false) => format!("{} · model {}", group.kind, group.model),
        (false, true) => group.kind.clone(),
        (true, false) => format!("model {}", group.model),
        (true, true) => "the harness's own".to_string(),
    }
}

/// The Group tab's second fact, by what serves the stage: a herdr
/// group's harness with its model, an exec group's command whole, a
/// manual group's members, and a peer group's yard. `None` where the
/// runner names nothing to say.
fn runner_detail(group: &LineGroup) -> Option<(&'static str, String)> {
    match group.runner.as_str() {
        "herdr" => Some(("Harness", harness_words(group))),
        "exec" if !group.cmd.is_empty() => Some(("Command", group.cmd.clone())),
        "manual" => Some((
            "Members",
            match group.members.is_empty() {
                true => "Anyone may move a bead on".to_string(),
                false => group.members.join(", "),
            },
        )),
        "peer" if !group.yard.is_empty() => Some(("Yard", group.yard.clone())),
        _ => None,
    }
}

/// A prompt's file line: its source where the read names one, its lines
/// counted, and whose sessions start with it.
fn prompt_meta(source: &str, lines: usize, group: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    if !matches!(source, "" | "store") {
        parts.push(model::source_words(source));
    }
    match lines {
        1 => parts.push("1 line".to_string()),
        lines => parts.push(format!("{lines} lines")),
    }
    parts.push(format!("the prompt {group} starts each session with"));
    parts.join(" · ")
}

/// What the Group tab says serves the stage, before the Served-by tap:
/// the stage of the depot's flow.
fn serves_words(depot: &str, flow: &str, stage: &str) -> String {
    format!("serves stage {stage} of {depot}'s {flow}")
}

/// What the Group tab says where no route serves the stage: a bead
/// here waits for a person to move it.
fn unserved_words(depot: &str, flow: &str, stage: &str) -> String {
    format!(
        "No group serves {stage} in {depot}'s {flow} flow: a bead here waits for a person to move it."
    )
}

/// A file's lines counted, as a file line says them.
pub(super) fn counted_lines(lines: usize) -> String {
    match lines {
        1 => "1 line".to_string(),
        lines => format!("{lines} lines"),
    }
}

/// A role's file line: the depot whose line it was read with, its
/// lines counted, and when its member's session reads it.
fn role_meta(depot: &str, lines: usize) -> String {
    format!(
        "depot {depot} · {} · read when its session starts",
        counted_lines(lines)
    )
}

/// What the Prime tab says a member's session reads when it starts, in
/// order: the yard's own command for it.
fn prime_command(member: &str) -> String {
    format!("yardr prime --crew {member}")
}

/// Words a crew member or the operator wrote, as one line of letters: no
/// control character, no mark of direction, and a run of spaces, tabs or
/// line breaks one space. A memory's title is a crew member's, and shown
/// as text and nothing else.
fn prime_one_line(words: &str) -> String {
    model::letters(words)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// What the Prime tab's operator item says: the style with the answer it
/// stands for, what the style asks of an agent, and their note, each
/// where the prime carries it, and whose words they are.
#[derive(Debug, PartialEq)]
struct OperatorWords {
    style: Option<String>,
    tells: Option<String>,
    note: Option<String>,
    whose: String,
}

/// The Prime tab's operator item, from what the prime says of them. `None`
/// where it carries neither their style nor their note, and the tab then
/// has no such item: the prime of a yard that has set neither says
/// nothing of them.
fn prime_operator_words(operator: &PrimeOperator) -> Option<OperatorWords> {
    let one_line = |words: &str| Some(prime_one_line(words)).filter(|words| !words.is_empty());
    let style = one_line(&operator.style).map(|style| match one_line(&operator.label) {
        Some(label) => format!("{style} · {label}"),
        None => style,
    });
    let note = one_line(&operator.note);
    if style.is_none() && note.is_none() {
        return None;
    }
    let whose = match one_line(&operator.name) {
        Some(name) => format!("{name}'s settings"),
        None => "the yard's settings".to_string(),
    };
    Some(OperatorWords {
        tells: one_line(&operator.tells).filter(|_| style.is_some()),
        whose: match (style.is_some(), note.is_some()) {
            (true, true) => format!("{whose} · every session reads both"),
            _ => whose,
        },
        style,
        note,
    })
}

/// How many items the Prime tab lists of a prime: its role, memories and
/// depots' rules, which it always lists, with the words that say where
/// one has nothing, and the operator's where the prime carries them.
fn prime_items(prime: &PrimeInputs) -> usize {
    3 + usize::from(
        prime
            .operator
            .as_ref()
            .and_then(prime_operator_words)
            .is_some(),
    )
}

/// The Prime tab's count: its items where a prime stands read, and none
/// where none does (it is being read, or the yard serves none to this
/// window), which is not a count of zero.
pub(super) fn prime_count(prime: Option<&PrimeInputs>) -> Option<usize> {
    prime.map(prime_items)
}

/// A role's or a rules file's quiet line: its lines counted, and for the
/// role that it stands as its session reads it, trimmed and with its
/// first-run steps folded once the setup is done.
fn prime_file_meta(lines: usize, role: bool) -> String {
    match role {
        true => format!("{} · as its session reads it", counted_lines(lines)),
        false => counted_lines(lines),
    }
}

/// A memory's quiet line in the Prime tab: whose it is (the yard's, or
/// the member's own), and when it retires where it does.
fn prime_memory_meta(memory: &PrimeMemory, member: &str) -> String {
    let whose = match memory.scope.as_str() {
        "all" => "the yard's".to_string(),
        scope => match scope.strip_prefix("crew:") {
            Some(owner) if owner == member => format!("{member}'s own"),
            _ => prime_one_line(scope),
        },
    };
    match (whose.is_empty(), model::grant_time(&memory.expires)) {
        (_, until) if until.is_empty() => whose,
        (true, until) => format!("until {until}"),
        (false, until) => format!("{whose} · until {until}"),
    }
}

/// What the Prime tab's memories item says of the memories the prime
/// leaves out, as the yard counts them.
fn prime_more_words(omitted: usize) -> Option<String> {
    (omitted > 0).then(|| format!("{omitted} more"))
}

/// What a drawer says where the window is not the operator's: the yard
/// reads the crew's prompts and primes to its operator alone.
const OPERATOR_ONLY: &str = "The context drawer is the operator's.";

/// A Prime item's title, as a section's head is.
fn prime_title(words: &str, palette: Palette) -> Div {
    div()
        .text_size(rems(TYPE_META))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(palette.text)
        .child(words.to_string())
}

/// A line of a Prime item in the code role, in the mono face where the
/// window has one: a path, a name, a setting's value.
fn prime_code(words: String, mono: Option<&SharedString>, palette: Palette) -> Div {
    let code = div()
        .text_size(rems(TYPE_CODE))
        .text_color(palette.text)
        .child(words);
    match mono {
        Some(mono) => code.font_family(mono.clone()),
        None => code,
    }
}

/// A line of a Prime item in the meta role, in the text colour: what the
/// item says.
fn prime_text(words: String, palette: Palette) -> Div {
    div()
        .text_size(rems(TYPE_META))
        .text_color(palette.text)
        .child(words)
}

/// A line of a Prime item in the meta role, quiet: of what it says, or
/// whose it is.
fn prime_quiet(words: String, palette: Palette) -> Div {
    div()
        .text_size(rems(TYPE_META))
        .text_color(palette.faint)
        .child(words)
}

/// The lines of the Prime tab's role item: the file it was read from and
/// its lines, or that the member's config names no prompt. A file's text
/// is counted and never drawn, here and in the depots' rules: what a
/// checkout holds is not the window's to show.
fn prime_role_lines(
    role: Option<&PrimeFile>,
    mono: Option<&SharedString>,
    palette: Palette,
) -> Vec<Div> {
    let mut lines = vec![prime_title("Its role", palette)];
    match role {
        Some(file) => {
            lines.push(prime_code(
                model::line_path_words(&model::letters(&file.path)),
                mono,
                palette,
            ));
            lines.push(prime_quiet(
                prime_file_meta(file.text.lines().count(), true),
                palette,
            ));
        }
        None => lines.push(prime_quiet("no prompt".to_string(), palette)),
    }
    lines
}

/// The lines of the Prime tab's operator item: the style, what it asks of
/// an agent and the note, each where the prime carries it, and whose they
/// are.
fn prime_operator_lines(
    words: OperatorWords,
    mono: Option<&SharedString>,
    palette: Palette,
) -> Vec<Div> {
    let mut lines = vec![prime_title("How to work with you", palette)];
    lines.extend(words.style.map(|style| prime_code(style, mono, palette)));
    lines.extend(words.tells.map(|tells| prime_text(tells, palette)));
    lines.extend(words.note.map(|note| prime_code(note, mono, palette)));
    lines.push(prime_quiet(words.whose, palette));
    lines
}

/// The lines of the Prime tab's memories item: a title each with its
/// quiet line under it, then how many more the yard left out, and that
/// there are none where there are none.
fn prime_memory_lines(prime: &PrimeInputs, member: &str, palette: Palette) -> Vec<Div> {
    let mut lines = vec![prime_title("Its memories", palette)];
    for (at, memory) in prime.memories.iter().enumerate() {
        let mut one = div()
            .flex()
            .flex_col()
            .debug_selector(move || format!("context prime memory {at}"))
            .child(prime_text(prime_one_line(&memory.title), palette));
        let meta = prime_memory_meta(memory, member);
        if !meta.is_empty() {
            one = one.child(prime_quiet(meta, palette));
        }
        lines.push(one);
    }
    if prime.memories.is_empty() {
        lines.push(
            prime_quiet("no memories".to_string(), palette)
                .debug_selector(|| "context prime no memories".to_string()),
        );
    }
    lines.extend(prime_more_words(prime.memories_omitted).map(|more| {
        prime_quiet(more, palette).debug_selector(|| "context prime more".to_string())
    }));
    lines
}

/// The lines of the Prime tab's depots item: each depot by name, with the
/// path and lines of each rules file under it, or that it has none.
fn prime_depot_lines(
    depots: &[PrimeDepot],
    mono: Option<&SharedString>,
    palette: Palette,
) -> Vec<Div> {
    let mut lines = vec![prime_title("The depots' rules", palette)];
    for depot in depots {
        let name = prime_one_line(&depot.name);
        let mut one =
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(prime_code(name.clone(), mono, palette));
        for (at, rule) in depot.rules.iter().enumerate() {
            let selector = format!("context prime rule {name} {at}");
            one = one.child(
                div()
                    .flex()
                    .flex_col()
                    .pl_3()
                    .debug_selector(move || selector.clone())
                    .child(prime_code(model::letters(&rule.path), mono, palette))
                    .child(prime_quiet(
                        prime_file_meta(rule.text.lines().count(), false),
                        palette,
                    )),
            );
        }
        if depot.rules.is_empty() {
            let selector = format!("context prime no rules {name}");
            one = one.child(
                prime_quiet("no rules".to_string(), palette)
                    .pl_3()
                    .debug_selector(move || selector.clone()),
            );
        }
        lines.push(one);
    }
    if depots.is_empty() {
        lines.push(
            prime_quiet("no depots".to_string(), palette)
                .debug_selector(|| "context prime no depots".to_string()),
        );
    }
    lines
}

/// The Prime tab's items for a prime read: the role and, where the prime
/// carries their words, the operator's, then the memories and the depots,
/// numbered as they stand.
fn prime_list(
    prime: &PrimeInputs,
    member: &str,
    mono: Option<&SharedString>,
    palette: Palette,
) -> Div {
    let mut items = vec![(
        "context prime role",
        prime_role_lines(prime.role.as_ref(), mono, palette),
    )];
    if let Some(words) = prime.operator.as_ref().and_then(prime_operator_words) {
        items.push((
            "context prime operator",
            prime_operator_lines(words, mono, palette),
        ));
    }
    items.push((
        "context prime memories",
        prime_memory_lines(prime, member, palette),
    ));
    items.push((
        "context prime depots",
        prime_depot_lines(&prime.depots, mono, palette),
    ));
    let mut list = div().flex().flex_col().px(px(PANE_SIDE)).pt_1().pb_4();
    for (at, (selector, lines)) in items.into_iter().enumerate() {
        let mut number = div()
            .w(px(18.))
            .flex_none()
            .text_size(rems(TYPE_CODE))
            .text_color(palette.faint)
            .child((at + 1).to_string());
        if let Some(mono) = mono {
            number = number.font_family(mono.clone());
        }
        list = list.child(
            div()
                .flex()
                .flex_row()
                .gap_2p5()
                .pt_4()
                .debug_selector(move || selector.to_string())
                .child(number)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .children(lines),
                ),
        );
    }
    list
}

/// What an edit does, under Edit on either drawer's prompt: it saves in
/// place, after the review and the gate, with no card.
pub(crate) const EDIT_NOTE: &str = "Review… shows the change line by line first. Once you save it, the yard writes the prompt itself, with no card; a session already running keeps the prompt it started with.";

/// What an edit does, under Edit on either drawer's prompt: `EDIT_NOTE`, or
/// for a depot's own role file, which the yard does not write, that a bead is
/// filed in the depot for a builder to commit and the text applies once it
/// lands.
pub(crate) fn edit_note(prompt: &LinePrompt, depot: &str) -> String {
    match model::prompt_is_role_file(prompt) {
        true => format!(
            "Review… shows the change line by line first. Once you press File Bead, a bead is filed in {depot} with the new text for a builder to commit; the prompt changes once that lands."
        ),
        false => EDIT_NOTE.to_string(),
    }
}

impl Footplate {
    /// A press on a stage's name, dot or count on the board: its drawer on
    /// the beads at it, or, at a stage with none, on what the stage is.
    pub(super) fn open_station(
        &mut self,
        depot: String,
        flow: String,
        flow_type: String,
        stage: String,
        cx: &mut Context<Self>,
    ) {
        self.depot_panel = None;
        self.open_context(depot, flow, flow_type, stage, cx);
        if let (Some(open), Some(model)) = (&self.context, &self.model)
            && open.tab != ContextTab::Beads
            && (open.board_stage(model)).is_some_and(|stage| !stage.beads.is_empty())
        {
            self.context_tab(ContextTab::Beads, cx);
        }
    }

    /// Stands the context drawer open on `stage` of the flow, and reads
    /// the depot's line where the one held is another depot's or none.
    /// One right-side panel shows: the bead drawer shuts with it. A
    /// press on the station it stands on keeps its tab and its place.
    pub(crate) fn open_context(
        &mut self,
        depot: String,
        flow: String,
        flow_type: String,
        stage: String,
        cx: &mut Context<Self>,
    ) {
        self.drawer = None;
        self.change(cx, |m| m.open_context(&depot, &flow, &flow_type, &stage));
        let subject = ContextSubject::Stage {
            depot,
            flow,
            flow_type,
            stage,
        };
        let same = self
            .context
            .as_ref()
            .is_some_and(|open| open.subject == subject);
        if !same {
            // A drawer opened anew leads back to Routing only where Routing
            // opened it, which `open_routed_stage` says after this.
            self.from_routing = None;
            self.context_scroll.scroll_to_item(0);
            self.context = Some(ContextOpen {
                subject,
                tab: ContextTab::Stage,
                served_open: false,
                stage_whole: false,
                prompt_whole: false,
                role_whole: false,
            });
        }
        cx.notify();
    }

    /// Stands the context drawer open on the crew member's
    /// conversation, and reads the first depot's line where the one
    /// held is another depot's or none: the crew's prompts read the
    /// same whatever depot names the call. Where an editor stands over the
    /// member's prompt it is read for the depot that was named then, though
    /// another is the first now: the editor is of that one's line. One
    /// right-side panel shows: the bead drawer shuts with it, as does a
    /// stage's drawer. A
    /// press on the button it stands on shuts it again; another press
    /// reads again, as a failed read's hint says.
    pub(crate) fn open_crew_context(&mut self, member: String, cx: &mut Context<Self>) {
        if self.context.as_ref().and_then(ContextOpen::crew_member) == Some(member.as_str()) {
            self.shut_context(cx);
            return;
        }
        let edited = (self.stage_edit.as_ref())
            .and_then(|edit| edit.at.prompt_of())
            .filter(|(_, owner)| **owner == PromptOwner::Crew(member.clone()))
            .map(|(depot, _)| depot);
        let depot = (self.model.as_ref())
            .and_then(|model| {
                (edited.and_then(|depot| model.depot(depot)))
                    .or(model.depots().first())
                    .map(|depot| depot.name.clone())
            })
            .unwrap_or_default();
        self.drawer = None;
        self.change(cx, |m| m.open_crew_context(&depot, &member));
        self.context_scroll.scroll_to_item(0);
        self.context = Some(ContextOpen {
            subject: ContextSubject::Crew { depot, member },
            tab: ContextTab::Role,
            served_open: false,
            stage_whole: false,
            prompt_whole: false,
            role_whole: false,
        });
        cx.notify();
    }

    /// The conversation head's Context button: the member's drawer open
    /// or shut. It stands selected while
    /// the drawer stands on this conversation.
    pub(crate) fn context_button(
        &self,
        with: &str,
        _: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let on = self.context.as_ref().and_then(ContextOpen::crew_member) == Some(with);
        let member = with.to_string();
        super::ui::button_symbol(
            format!("talk context {with}"),
            IconName::FileText,
            super::commands::tip(super::commands::Id::ToggleContext),
        )
        .selected(on)
        .on_click(cx.listener(move |this, _, _, cx| this.open_crew_context(member.clone(), cx)))
    }

    /// What the context drawer stands on, as the line its mails say they
    /// were written from: the depot, flow and stage of a stage's drawer. A
    /// crew member's drawer files nothing, and none stands where it is shut.
    pub(crate) fn context_on(&self) -> Option<String> {
        match &self.context.as_ref()?.subject {
            ContextSubject::Stage {
                depot, flow, stage, ..
            } => Some(model::on_line(&["Context", depot, flow, stage])),
            ContextSubject::Crew { .. } => None,
        }
    }

    /// Shuts the context drawer: a Line answer for its depot says
    /// nothing after this.
    pub(crate) fn shut_context(&mut self, cx: &mut Context<Self>) {
        self.context = None;
        self.change(cx, |m| {
            m.shut_context();
            Vec::new()
        });
    }

    /// Opens the drawer's `tab`, from its top.
    pub(crate) fn context_tab(&mut self, tab: ContextTab, cx: &mut Context<Self>) {
        if let Some(open) = self.context.as_mut() {
            open.tab = tab;
        }
        self.context_scroll.scroll_to_item(0);
        cx.notify();
    }

    /// Stands the Group tab's Served-by picker open, or shuts it again:
    /// the Served-by tap.
    pub(crate) fn context_served(&mut self, cx: &mut Context<Self>) {
        if let Some(open) = self.context.as_mut() {
            open.served_open = !open.served_open;
        }
        cx.notify();
    }

    /// Shows the open tab's file whole past its fold: the file's tap.
    /// The fold stands again on another stage.
    pub(crate) fn context_unfold(&mut self, cx: &mut Context<Self>) {
        if let Some(open) = self.context.as_mut() {
            match open.tab {
                ContextTab::Stage => open.stage_whole = true,
                ContextTab::Prompt => open.prompt_whole = true,
                ContextTab::Role => open.role_whole = true,
                ContextTab::Beads | ContextTab::Group | ContextTab::Prime => {}
            }
        }
        cx.notify();
    }

    /// The drawer's flow as the depot's line reads it, by the name and
    /// type the drawer stands on. None where the drawer stands on a
    /// crew member, which no flow carries.
    fn context_flow<'a>(open: &ContextOpen, model: &'a Model) -> Option<&'a LineFlow> {
        let ContextSubject::Stage {
            depot,
            flow,
            flow_type,
            ..
        } = &open.subject
        else {
            return None;
        };
        model.line_read_for(depot).and_then(|line| {
            line.flows
                .iter()
                .find(|read| read.name == *flow && read.flow_type == *flow_type)
        })
    }

    /// The drawer's stage as the depot's line reads it.
    fn context_stage<'a>(open: &ContextOpen, model: &'a Model) -> Option<&'a LineStage> {
        let ContextSubject::Stage { stage, .. } = &open.subject else {
            return None;
        };
        Self::context_flow(open, model)
            .and_then(|flow| flow.stages.iter().find(|read| read.stage == *stage))
    }

    /// The drawer's line as read for the depot it stands on, either
    /// subject's.
    fn context_line<'a>(open: &ContextOpen, model: &'a Model) -> Option<&'a Line> {
        model.line_read_for(open.subject.depot())
    }

    /// The drawer's member's role prompt as the depot's line reads it:
    /// the crew member's own. `None` where the read has none, as where
    /// the member's config names no prompt.
    fn context_role<'a>(open: &ContextOpen, model: &'a Model) -> Option<&'a LinePrompt> {
        let ContextSubject::Crew { member, .. } = &open.subject else {
            return None;
        };
        Self::context_line(open, model)
            .and_then(|line| model::line_prompt_of(line, &PromptOwner::Crew(member.clone())))
    }

    /// Whether the context drawer stands: the window's drawer and the
    /// model's agree, since it reads the model's line for the depot they name
    /// together.
    pub(crate) fn context_stands(&self) -> bool {
        self.context.as_ref().is_some_and(|open| {
            (self.model.as_ref()).is_some_and(|model| model.context() == Some(&open.subject))
        })
    }

    /// Whether the drawer shows what `at` edits, with its editor and what a
    /// save of it came to: it stands, since a sheet shuts it, on the tab that
    /// has it, and the line has what it stands on still.
    pub(crate) fn context_shows(&self, at: &EditAt) -> bool {
        let Some((open, model)) = self.context.as_ref().zip(self.model.as_ref()) else {
            return false;
        };
        if !self.context_stands() {
            return false;
        }
        let stage = Self::context_stage(open, model);
        match (open.tab, at.stage(), at.prompt_of()) {
            (ContextTab::Stage, Some(at), _) => {
                stage.is_some() && open.stands_on(&at.depot, &at.flow, &at.flow_type, &at.stage)
            }
            (ContextTab::Prompt, _, Some((depot, PromptOwner::Group(group)))) => {
                open.subject.depot() == depot
                    && (stage.and_then(|stage| stage.route.as_ref()?.chain.first()))
                        .is_some_and(|served| served.name == *group)
            }
            (ContextTab::Role, _, Some((depot, PromptOwner::Crew(member)))) => {
                open.subject.depot() == depot
                    && open.crew_member() == Some(member)
                    && Self::context_role(open, model).is_some()
            }
            _ => false,
        }
    }

    /// The context drawer at the window's right: one stage's file,
    /// its serving group and the group's prompt under three tabs, or
    /// one crew member's role and prime under two. None where no
    /// station stands pressed and no Context button. Where the window has
    /// room for it alone beside the rail it is a page, whose text keeps the
    /// reading width.
    pub(crate) fn context_drawer(
        &self,
        model: &Model,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let open = self.context.as_ref().filter(|_| self.context_stands())?;
        let page = self.context_paged();
        let drawer = match page {
            true => div().flex_1().min_w_0(),
            false => grown(CONTEXT_WIDTH)
                .flex_none()
                .border_l_1()
                .border_color(palette.line),
        };
        let mut drawer = drawer
            .h_full()
            .flex()
            .flex_col()
            .bg(palette.ground)
            .id("context drawer")
            .debug_selector(|| "context drawer".to_string())
            .child(self.context_head(open, model, palette, cx))
            .child(self.context_tabs(open, model, palette, cx))
            .children(page.then(|| self.lead_status(palette, cx)).flatten());
        // The stage's tabs stand on its stage as read; the member's on
        // its depot's line, and say themselves where the read has no
        // role prompt. The member's Prime tab is the yard's Prime call
        // and not the line: it stands, and says what it has, with the
        // line unread or refused.
        let (body, footer): (Div, Option<Div>) = match &open.subject {
            ContextSubject::Stage { .. } if open.tab == ContextTab::Beads => {
                let list = match open.board_stage(model) {
                    Some(stage) => self.station_beads(model, stage, palette, cx),
                    None => div()
                        .p(px(PANE_SIDE))
                        .text_color(palette.faint)
                        .debug_selector(|| "context empty".to_string())
                        .child("This stage is no longer on the line."),
                };
                (list, None)
            }
            ContextSubject::Stage { .. } => match Self::context_stage(open, model) {
                Some(stage) => (
                    self.context_body(open, model, stage, palette, cx),
                    self.context_footer(open, stage, palette, cx),
                ),
                None => (self.context_empty(open, model, palette), None),
            },
            ContextSubject::Crew { .. } => match Self::context_line(open, model) {
                Some(_) => (
                    self.context_crew_body(open, model, palette, cx),
                    self.context_crew_footer(open, model, palette, cx),
                ),
                None if open.tab == ContextTab::Prime => {
                    (self.context_crew_body(open, model, palette, cx), None)
                }
                None => (self.context_empty(open, model, palette), None),
            },
        };
        // What stands is from before a read that failed: it says so over it.
        // Neither a stage's beads nor a member's prime are the line's.
        let depot = open.subject.depot();
        let unread = (!matches!(open.tab, ContextTab::Beads | ContextTab::Prime)
            && model.line_read_for(depot).is_some())
        .then(|| self.line_failed_row(model, depot, palette, cx))
        .flatten();
        drawer = drawer.children(unread.map(|row| row.flex_none().px(px(PANE_SIDE)).py_4()));
        drawer = drawer.child(
            div()
                .id("context body")
                .debug_selector(|| "context body".to_string())
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&self.context_scroll)
                .child(measure(READING_WIDTH, false, body)),
        );
        drawer = drawer.children(footer.map(|foot| self.foot_clear(foot)));
        Some(motion::enter(
            drawer,
            "context drawer enters",
            motion::Kind::Slide,
            motion::Side::Below,
            cx,
        ))
    }

    /// What the stage of the drawer's line is called.
    fn stage_called(open: &ContextOpen, model: &Model, stage: &str) -> String {
        let flow = match &open.subject {
            ContextSubject::Stage {
                depot,
                flow,
                flow_type,
                ..
            } => model.flow(depot, flow, flow_type),
            ContextSubject::Crew { .. } => None,
        };
        match flow {
            Some(flow) => names::stage(&flow.stages, stage),
            None => names::alone(stage).to_string(),
        }
    }

    /// The drawer's head: the stage it stands on over its depot and line, or
    /// the member whose context it is, with Close. Where no list column stands
    /// and the drawer is a page, it names the yard too.
    fn context_head(
        &self,
        open: &ContextOpen,
        model: &Model,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let lead = (self.context_paged())
            .then(|| self.yard_lead(palette, cx))
            .flatten();
        let titles = div().flex_1().min_w_0();
        let titles = match &open.subject {
            ContextSubject::Stage {
                depot,
                flow,
                flow_type,
                stage,
            } => {
                let read = model.flow(depot, flow, flow_type);
                let line = (model.depot(depot).zip(read))
                    .map(|(depot, read)| Self::flow_shown(depot, read))
                    .unwrap_or_else(|| names::flow(flow).to_string());
                let shown = Self::stage_called(open, model, stage);
                titles
                    .flex()
                    .flex_col()
                    .child(super::ui::named(
                        div()
                            .debug_selector(|| "context head".into())
                            .truncate()
                            .text_size(rems(TYPE_TITLE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(super::ui::text_measured("context head", shown.clone())),
                        "context stage name".to_string(),
                        &shown,
                        stage,
                    ))
                    .child(super::ui::named(
                        div()
                            .debug_selector(|| "context location".into())
                            .truncate()
                            .text_size(rems(TYPE_META))
                            .text_color(palette.faint)
                            .child(format!("{depot} · {line}")),
                        "context flow name".to_string(),
                        names::flow(flow),
                        flow,
                    ))
            }
            ContextSubject::Crew { member, .. } => titles
                .flex()
                .items_center()
                .gap_2()
                .child(super::build::kind_chip("crew", select::mono(cx), palette))
                .child(
                    div()
                        .debug_selector(|| "context head".into())
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(rems(TYPE_LABEL))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(format!("{member}'s context")),
                ),
        };
        div()
            .flex_none()
            .min_h(px(super::metrics::PANE_HEAD))
            .py_2()
            .pl(px(PANE_SIDE))
            .pr_2()
            .flex()
            .items_center()
            .gap_2()
            .text_color(palette.text)
            .children(lead.map(|lead| div().flex_none().child(lead)))
            .children(self.routing_back(cx))
            .child(titles)
            .child(
                button_symbol(
                    "context close",
                    IconName::Close,
                    tip_of("Close", Some("Esc".into())),
                )
                .on_click(cx.listener(|this, _, _, cx| this.shut_context(cx))),
            )
    }

    /// The drawer's tabs: the beads at the stage, its instructions, the
    /// serving group and the group's prompt, or the member's role and its
    /// prime. The beads and the prime's items are counted where they are read.
    fn context_tabs(
        &self,
        open: &ContextOpen,
        model: &Model,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let listed = match &open.subject {
            ContextSubject::Stage { .. } => vec![
                (
                    ContextTab::Beads,
                    "context tab beads",
                    "Beads",
                    open.board_stage(model).map(|stage| stage.beads.len()),
                ),
                (ContextTab::Stage, "context tab stage", "Instructions", None),
                (ContextTab::Group, "context tab group", "Group", None),
                (ContextTab::Prompt, "context tab prompt", "Prompt", None),
            ],
            ContextSubject::Crew { member, .. } => vec![
                (ContextTab::Role, "context tab role", "Role", None),
                (
                    ContextTab::Prime,
                    "context tab prime",
                    "Prime",
                    prime_count(model.prime_read_for(member)),
                ),
            ],
        };
        let shown: Vec<ContextTab> = listed.iter().map(|(tab, ..)| *tab).collect();
        let picked = shown.iter().position(|tab| *tab == open.tab).unwrap_or(0);
        let mut tabs = TabBar::new("context tabs")
            .underline()
            .small()
            .flex_none()
            .px_3()
            .border_b_1()
            .border_color(palette.line)
            .selected_index(picked)
            .on_click(cx.listener(move |this, at: &usize, _, cx| {
                if let Some(tab) = shown.get(*at) {
                    this.context_tab(*tab, cx)
                }
            }));
        for (_, selector, label, count) in listed {
            tabs = tabs.child(
                super::ui::counted_tab(label, count, palette)
                    .text_size(rems(TYPE_META))
                    .debug_selector(move || selector.to_string()),
            );
        }
        tabs
    }

    /// The drawer's body where the line has nothing for it: the flow or
    /// the stage is gone from the line, the line is still being read,
    /// its read failed, the yard is too old for it, or the window is
    /// not the operator's. The member's, where the yard serves no depot
    /// to read the line of.
    fn context_empty(&self, open: &ContextOpen, model: &Model, palette: Palette) -> Div {
        let depot = open.subject.depot();
        let words = match &open.subject {
            ContextSubject::Stage { .. } if model.line_read_for(depot).is_some() => {
                match Self::context_flow(open, model) {
                    Some(_) => "The stage is gone.",
                    None => "The flow is gone.",
                }
            }
            ContextSubject::Crew { .. } if depot.is_empty() => {
                "The yard has no depot to read the line of."
            }
            _ if model.line_unserved() => model::LINE_TOO_OLD,
            _ if !model.is_operator() => OPERATOR_ONLY,
            _ => model.line_notice().unwrap_or("Reading the line…"),
        };
        let mut empty = div().flex().flex_col().gap_2().p(px(PANE_SIDE)).child(
            div()
                .debug_selector(|| "context empty".to_string())
                .text_color(palette.faint)
                .child(begun(words)),
        );
        if !depot.is_empty()
            && model.line_read_for(depot).is_none()
            && !model.line_unserved()
            && model.is_operator()
            && model.line_notice().is_some()
        {
            let retry = match &open.subject {
                ContextSubject::Stage { .. } => "Press the stage again to try again.",
                ContextSubject::Crew { .. } => "Press Context again to try again.",
            };
            empty = empty.child(
                div()
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.faint)
                    .debug_selector(|| "context retry".to_string())
                    .child(retry),
            );
        }
        empty
    }

    /// A stage drawer's body for the open tab: the stage file, the
    /// serving group, or the group's prompt.
    fn context_body(
        &self,
        open: &ContextOpen,
        model: &Model,
        stage: &LineStage,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        match open.tab {
            ContextTab::Stage => self.context_stage_tab(open, model, stage, palette, cx),
            ContextTab::Group => self.context_group_tab(open, model, stage, palette, cx),
            ContextTab::Prompt => self.context_prompt_tab(open, stage, palette, cx),
            // The beads are not the line's, and no crew tab stands on a stage.
            ContextTab::Beads | ContextTab::Role | ContextTab::Prime => div(),
        }
    }

    /// A crew drawer's body for the open tab: the member's role, or
    /// what its session reads when it starts.
    fn context_crew_body(
        &self,
        open: &ContextOpen,
        model: &Model,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        match open.tab {
            ContextTab::Role => self.context_role_tab(open, model, palette, cx),
            ContextTab::Prime => self.context_prime_tab(open, model, palette, cx),
            // No stage tab stands on a member.
            _ => div(),
        }
    }

    /// A tab's file line: the path in code over what names it — the
    /// depot and the flow's source for a stage file, the source, the
    /// lines and whose sessions for a prompt.
    fn context_file_meta(
        &self,
        selector: &str,
        path: &str,
        meta: &str,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_1()
            .px(px(PANE_SIDE))
            .pt_4()
            .child(
                div()
                    .debug_selector({
                        let selector = selector.to_string();
                        move || selector.clone()
                    })
                    .text_size(rems(TYPE_CODE))
                    .text_color(palette.text)
                    .child({
                        let mut code = div().child(path.to_string());
                        if let Some(mono) = select::mono(cx) {
                            code = code.font_family(mono);
                        }
                        code
                    }),
            )
            .child(
                div()
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(meta.to_string()),
            )
    }

    /// A tab's file rendered as the window's Markdown, folded past
    /// [`FOLDED_LINES`] lines behind one tap, with the whole file where
    /// `whole` stands.
    fn context_file(
        &self,
        key: u64,
        selector: &str,
        text: &str,
        whole: bool,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut file = div()
            .debug_selector({
                let selector = format!("{selector} text");
                move || selector.clone()
            })
            .px(px(PANE_SIDE))
            .py_3()
            .text_size(rems(TYPE_BODY))
            .text_color(palette.text);
        let shown = match whole {
            true => None,
            false => folded(text, FOLDED_LINES),
        };
        let (text, hidden) = match shown {
            Some((shown, hidden)) => (shown, hidden),
            None => (text, 0),
        };
        file = file.child(select::text(
            expanded_text_key(key, selector, 0, text),
            text.to_string(),
            &self.selection,
        ));
        if hidden > 0 {
            let words = match hidden {
                1 => "1 more line".to_string(),
                hidden => format!("{hidden} more lines"),
            };
            file = file.child(
                div()
                    .pt_2()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_baseline()
                    .gap_1()
                    .text_size(rems(TYPE_META))
                    .text_color(palette.faint)
                    .child(words)
                    .child("·")
                    .child(
                        kit_link(format!("{selector} whole"), "Show Whole File")
                            .on_click(cx.listener(|this, _, _, cx| this.context_unfold(cx))),
                    ),
            );
        }
        file
    }

    /// The Stage tab: the stage file rendered as the window's Markdown,
    /// with what can be done with it under its path — `stagefile.rs`'s
    /// section, over a head that names the depot and where the flow is
    /// read from — and the stage file editor in place of the
    /// rendered text while one stands open over the stage. A stage with no
    /// file says so and offers Add Instructions…, on a repository's flow too,
    /// whose save is a commit there.
    fn context_stage_tab(
        &self,
        open: &ContextOpen,
        model: &Model,
        stage: &LineStage,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let ContextSubject::Stage { depot, flow, .. } = &open.subject else {
            return div();
        };
        let Some(read) = Self::context_flow(open, model) else {
            return div();
        };
        let at = StageAt::of(depot, read, &stage.stage);
        let section = self.stage_file_source(&at, read, stage, "context stage", palette, cx);
        let editor = self.stage_file_editor(&at, "context stage", palette, cx);
        let mut tab = div().flex().flex_col();
        match stage.stage_file.as_ref() {
            None => {
                tab = tab.child(
                    div().px(px(PANE_SIDE)).pt_4().pb_2().child(
                        div()
                            .debug_selector(|| "context stage none".to_string())
                            .text_color(palette.faint)
                            .child(format!(
                                "No instructions for {} yet.",
                                Self::stage_called(open, model, &stage.stage)
                            )),
                    ),
                );
            }
            Some(file) => {
                let mut meta = format!("depot {depot}");
                if !matches!(read.source.as_str(), "" | "store") {
                    meta.push_str(&format!(" · {}", model::source_words(&read.source)));
                }
                tab = tab.child(self.context_file_meta(
                    "context stage file",
                    &file.path,
                    &meta,
                    palette,
                    cx,
                ));
            }
        }
        if let Some(section) = section {
            tab = tab.child(div().px(px(PANE_SIDE)).pt_3().child(section));
        }
        if let (Some(file), None) = (stage.stage_file.as_ref(), editor.as_ref()) {
            let key = select::key(("context stage", depot, flow, &stage.stage));
            tab = tab.child(self.context_file(
                key,
                "context stage",
                &file.text,
                open.stage_whole,
                palette,
                cx,
            ));
        }
        if let Some(editor) = editor {
            tab = tab.child(div().px(px(PANE_SIDE)).py_3().child(editor));
        }
        tab
    }

    /// The Group tab: the route's chain — the serving group's runner,
    /// harness and seats, its members and its prompt — with Served by…
    /// to change what serves the stage.
    fn context_group_tab(
        &self,
        open: &ContextOpen,
        model: &Model,
        stage: &LineStage,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let ContextSubject::Stage { depot, flow, .. } = &open.subject else {
            return div();
        };
        let Some(route) = stage.route.as_ref() else {
            return match stage.terminal {
                true => div().p(px(PANE_SIDE)).child(
                    div()
                        .debug_selector(|| "context group end".to_string())
                        .text_size(rems(TYPE_BODY))
                        .text_color(palette.faint)
                        .child(format!(
                            "No group serves {}: entering it closes the bead.",
                            Self::stage_called(open, model, &stage.stage)
                        )),
                ),
                false => self.context_unserved(open, model, stage, palette, cx),
            };
        };
        let Some(group) = route.chain.first() else {
            return self.context_unserved(open, model, stage, palette, cx);
        };
        let read = Self::context_flow(open, model);
        let heading = read
            .map(model::line_flow_shown)
            .unwrap_or_else(|| names::flow(flow).to_string());
        let mut tab = div().flex().flex_col().child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .px(px(PANE_SIDE))
                .pt_4()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .debug_selector(|| "context group name".to_string())
                                .text_size(rems(TYPE_LABEL))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(group.name.clone()),
                        )
                        .child(
                            div()
                                .text_size(rems(TYPE_META))
                                .text_color(palette.faint)
                                .child(serves_words(
                                    depot,
                                    &heading,
                                    &Self::stage_called(open, model, &stage.stage),
                                )),
                        ),
                )
                .child(
                    button_bezel("context served", "Served By…")
                        .on_click(cx.listener(|this, _, _, cx| this.context_served(cx))),
                ),
        );
        tab = tab.child(self.context_facts(open, model, group, palette));
        for group in route.chain.iter().skip(1) {
            let mut words = format!("then {} · {}", group.name, model::line_group_words(group));
            if !group.when.is_empty() {
                words.push_str(&format!(" where {}", group.when));
            }
            tab = tab.child(
                div()
                    .px(px(PANE_SIDE))
                    .pb_2()
                    .text_size(rems(TYPE_BODY))
                    .debug_selector({
                        let group = group.name.clone();
                        move || format!("context chain {group}")
                    })
                    .child(words),
            );
        }
        if open.served_open {
            let groups = model
                .line_read_for(depot)
                .map(model::line_groups)
                .unwrap_or_default();
            tab = tab.child(div().px(px(PANE_SIDE)).py_3().child(self.line_served(
                depot,
                &stage.stage,
                Some((&route.id, &route.scope, &route.filters)),
                &group.name,
                &groups,
                palette,
                cx,
            )));
        }
        if let Some(filed) = self
            .line_filed
            .as_ref()
            .filter(|f| f.depot == *depot && (f.stage.is_empty() || f.stage == stage.stage))
        {
            tab = tab.child(
                div()
                    .px(px(PANE_SIDE))
                    .pb_3()
                    .child(self.line_filed_row(filed, palette, cx)),
            );
        }
        tab
    }

    /// The Group tab where no route serves the stage: the warn, and
    /// Served By… to pick a group for it, whose route card the
    /// yardmaster files.
    fn context_unserved(
        &self,
        open: &ContextOpen,
        model: &Model,
        stage: &LineStage,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let ContextSubject::Stage { depot, flow, .. } = &open.subject else {
            return div();
        };
        let read = Self::context_flow(open, model);
        let heading = read
            .map(model::line_flow_shown)
            .unwrap_or_else(|| names::flow(flow).to_string());
        let mut tab = div().flex().flex_col().child(
            div()
                .flex()
                .flex_col()
                .items_start()
                .gap_3()
                .px(px(PANE_SIDE))
                .py_4()
                .child(
                    div()
                        .flex()
                        .items_start()
                        .gap_2()
                        .text_size(rems(TYPE_BODY))
                        .child(
                            div()
                                .h(select::line_of(TYPE_BODY))
                                .flex()
                                .items_center()
                                .child(status_mark(MarkShape::Triangle, palette.warn, palette)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .debug_selector(|| "context unserved".to_string())
                                .child(unserved_words(
                                    depot,
                                    &heading,
                                    &Self::stage_called(open, model, &stage.stage),
                                )),
                        ),
                )
                .child(
                    button_bezel("context served", "Served By…")
                        .on_click(cx.listener(|this, _, _, cx| this.context_served(cx))),
                )
                .child(
                    div()
                        .text_size(rems(TYPE_BODY))
                        .text_color(palette.faint)
                        .debug_selector(|| "context served note".to_string())
                        .child(
                            "Pick a group to mark it; Send mails the yardmaster the route card, which comes back as a card in Decide.",
                        ),
                ),
        );
        if open.served_open {
            let groups = model
                .line_read_for(depot)
                .map(model::line_groups)
                .unwrap_or_default();
            tab = tab.child(div().px(px(PANE_SIDE)).pb_3().child(self.line_served(
                depot,
                &stage.stage,
                None,
                "",
                &groups,
                palette,
                cx,
            )));
        }
        if let Some(filed) = self
            .line_filed
            .as_ref()
            .filter(|f| f.depot == *depot && (f.stage.is_empty() || f.stage == stage.stage))
        {
            tab = tab.child(
                div()
                    .px(px(PANE_SIDE))
                    .pb_3()
                    .child(self.line_filed_row(filed, palette, cx)),
            );
        }
        tab
    }

    /// One chain group's facts: its runner, what the runner runs on,
    /// its seats, its members and its prompt.
    fn context_facts(
        &self,
        open: &ContextOpen,
        model: &Model,
        group: &LineGroup,
        palette: Palette,
    ) -> Div {
        let mut facts = div().flex().flex_col().gap_2().px(px(PANE_SIDE)).py_3();
        let row = |label: &str, value: Div| {
            div()
                .flex()
                .flex_row()
                .gap_3()
                .child(
                    div()
                        .w(rems(5.))
                        .flex_none()
                        .text_size(rems(TYPE_BODY))
                        .text_color(palette.faint)
                        .child(label.to_string()),
                )
                .child(value)
        };
        facts = facts.child(row(
            "Runner",
            div()
                .flex_1()
                .min_w_0()
                .text_size(rems(TYPE_BODY))
                .text_color(palette.text)
                .debug_selector(|| "context facts runner".to_string())
                .child(format!(
                    "{} · {}",
                    group.runner,
                    model::line_runner_words(&group.runner)
                )),
        ));
        if let Some((label, value)) = runner_detail(group) {
            let value = match label {
                "Command" => div()
                    .flex_1()
                    .min_w_0()
                    .text_size(rems(TYPE_CODE))
                    .text_color(palette.text)
                    .child(value),
                _ => div()
                    .flex_1()
                    .min_w_0()
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.text)
                    .child(value),
            };
            facts = facts.child(row(
                label,
                value.debug_selector(|| "context facts runner detail".to_string()),
            ));
        }
        let seats = match &open.subject {
            ContextSubject::Stage {
                depot,
                flow,
                flow_type,
                stage,
            } => model
                .flow(depot, flow, flow_type)
                .and_then(|read| read.stages.iter().find(|read| read.stage == *stage))
                .and_then(|read| model::context_seats_words(read.limit, read.taken)),
            ContextSubject::Crew { .. } => None,
        };
        if let Some(seats) = seats {
            facts = facts.child(row(
                "Agents",
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.text)
                    .debug_selector(|| "context facts seats".to_string())
                    .child(seats),
            ));
        }
        if !group.members.is_empty() && group.runner != "manual" {
            facts = facts.child(row(
                "Members",
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.text)
                    .debug_selector(|| "context facts members".to_string())
                    .child(group.members.join(", ")),
            ));
        }
        match group.prompt.as_ref() {
            Some(prompt) => {
                facts = facts.child(row(
                    "Prompt",
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(rems(TYPE_CODE))
                        .text_color(palette.text)
                        .debug_selector(|| "context facts prompt".to_string())
                        .child(model::line_path_words(&prompt.path)),
                ));
            }
            None => {
                facts = facts.child(row(
                    "Prompt",
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(rems(TYPE_BODY))
                        .text_color(palette.faint)
                        .debug_selector(|| "context facts prompt".to_string())
                        .child(model::line_no_prompt_words(group).to_string()),
                ));
            }
        }
        facts
    }

    /// The Prompt tab: the serving group's prompt rendered as the
    /// window's Markdown, with the prompt's editor under it where one
    /// stands open, and what a save of it left.
    fn context_prompt_tab(
        &self,
        open: &ContextOpen,
        stage: &LineStage,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let ContextSubject::Stage { depot, flow, .. } = &open.subject else {
            return div();
        };
        let group = stage.route.as_ref().and_then(|route| route.chain.first());
        let prompt = group.and_then(|group| group.prompt.as_ref());
        let (Some(group), Some(prompt)) = (group, prompt) else {
            let words = match group {
                Some(group) => model::line_no_prompt_words(group).to_string(),
                None => "No group serves this stage, so there is no prompt.".to_string(),
            };
            // A first prompt begun in Build is the same editor here.
            let editor = group.and_then(|group| {
                let owner = PromptOwner::Group(group.name.clone());
                self.prompt_editor(depot, &owner, "context prompt", palette, cx)
            });
            return div()
                .p(px(PANE_SIDE))
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .debug_selector(|| "context prompt none".to_string())
                        .text_color(palette.faint)
                        .child(words),
                )
                .children(editor);
        };
        let key = select::key(("context prompt", depot, flow, &stage.stage));
        let mut tab = div().flex().flex_col().child(self.context_file_meta(
            "context prompt file",
            &model::line_path_words(&prompt.path),
            &prompt_meta(&prompt.source, prompt.text.lines().count(), &group.name),
            palette,
            cx,
        ));
        // The editor holds the text while it stands, as on the Stage tab.
        let owner = PromptOwner::Group(group.name.clone());
        if self.prompt_edit_at(depot, &owner).is_none() {
            tab = tab.child(self.context_file(
                key,
                "context prompt",
                &prompt.text,
                open.prompt_whole,
                palette,
                cx,
            ));
        }
        if prompt.text.is_empty() && !prompt.error.is_empty() {
            tab = tab.child(
                div()
                    .px(px(PANE_SIDE))
                    .pb_3()
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.faint)
                    .debug_selector(|| "context prompt error".to_string())
                    .child(match prompt.tried.is_empty() {
                        true => prompt.error.clone(),
                        false => format!("{} (tried {})", prompt.error, prompt.tried.join(", ")),
                    }),
            );
        }
        if let Some(editor) = self.prompt_editor(depot, &owner, "context prompt", palette, cx) {
            tab = tab.child(div().px(px(PANE_SIDE)).py_3().child(editor));
        }
        if let Some(saved) = self.prompt_saved(depot, &owner, prompt, "context prompt", palette, cx)
        {
            tab = tab.child(div().px(px(PANE_SIDE)).pb_3().child(saved));
        }
        tab
    }

    /// The Role tab: the member's role prompt rendered as the window's
    /// Markdown, with the prompt's editor under it where one stands open,
    /// and what a save of it left.
    fn context_role_tab(
        &self,
        open: &ContextOpen,
        model: &Model,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let ContextSubject::Crew { depot, member } = &open.subject else {
            return div();
        };
        let Some(prompt) = Self::context_role(open, model) else {
            return div().p(px(PANE_SIDE)).child(
                div()
                    .debug_selector(|| "context role none".to_string())
                    .text_color(palette.faint)
                    .child("No role prompt."),
            );
        };
        let key = select::key(("context role", depot, member));
        let mut tab = div().flex().flex_col().child(self.context_file_meta(
            "context role file",
            &model::line_path_words(&prompt.path),
            &role_meta(depot, prompt.text.lines().count()),
            palette,
            cx,
        ));
        let owner = PromptOwner::Crew(member.clone());
        if self.prompt_edit_at(depot, &owner).is_none() {
            tab = tab.child(self.context_file(
                key,
                "context role",
                &prompt.text,
                open.role_whole,
                palette,
                cx,
            ));
        }
        if prompt.text.is_empty() && !prompt.error.is_empty() {
            tab = tab.child(
                div()
                    .px(px(PANE_SIDE))
                    .pb_3()
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.faint)
                    .debug_selector(|| "context role error".to_string())
                    .child(match prompt.tried.is_empty() {
                        true => prompt.error.clone(),
                        false => format!("{} (tried {})", prompt.error, prompt.tried.join(", ")),
                    }),
            );
        }
        if let Some(editor) = self.prompt_editor(depot, &owner, "context role", palette, cx) {
            tab = tab.child(div().px(px(PANE_SIDE)).py_3().child(editor));
        }
        if let Some(saved) = self.prompt_saved(depot, &owner, prompt, "context role", palette, cx) {
            tab = tab.child(div().px(px(PANE_SIDE)).pb_3().child(saved));
        }
        tab
    }

    /// The Prime tab: what the member's session reads when it starts, as
    /// the yard's Prime call says it, numbered in the order it reads it —
    /// the role, the operator's style and note where the prime carries
    /// them, the titles of its memories, and the rules each depot's
    /// checkout carries — with the yard's command for the whole. Where
    /// the tab has no prime to list it says why instead: the window is
    /// not the operator's, the yard is read on its machine, is too old
    /// for the call or refused it, or the prime is being read.
    fn context_prime_tab(
        &self,
        open: &ContextOpen,
        model: &Model,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let ContextSubject::Crew { member, .. } = &open.subject else {
            return div();
        };
        let mono = select::mono(cx);
        let tab = div().flex().flex_col().child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .px(px(PANE_SIDE))
                .pt_4()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_baseline()
                        .gap_1()
                        .text_size(rems(TYPE_META))
                        .text_color(palette.faint)
                        .debug_selector(|| "context prime about".to_string())
                        .child(format!(
                            "What {member}'s session reads when it starts, in order:"
                        ))
                        .child(prime_code(prime_command(member), mono.as_ref(), palette)),
                ),
        );
        // What the window knows before it asks comes first, then what the
        // yard said.
        let (selector, words) = if !model.is_operator() {
            ("context prime operator only", OPERATOR_ONLY.to_string())
        } else if model.prime_on_the_yard() {
            (
                "context prime on the yard",
                model::PRIME_ON_THE_YARD.to_string(),
            )
        } else if model.prime_too_old() {
            ("context prime too old", model::PRIME_TOO_OLD.to_string())
        } else {
            match (model.prime_read_for(member), model.prime_notice()) {
                (Some(prime), _) => {
                    return tab.child(prime_list(prime, member, mono.as_ref(), palette));
                }
                (None, Some(notice)) => ("context prime notice", begun(notice)),
                (None, None) => ("context prime reading", "Reading the prime…".to_string()),
            }
        };
        let mut said = div().flex().flex_col().gap_2().p(px(PANE_SIDE)).child(
            div()
                .debug_selector(move || selector.to_string())
                .text_color(palette.faint)
                .child(words),
        );
        if selector == "context prime notice" {
            said = said.child(
                div()
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.faint)
                    .debug_selector(|| "context prime retry".to_string())
                    .child("Press Context again to try again."),
            );
        }
        tab.child(said)
    }

    /// A stage drawer's foot: Copy Path on a file, and on a prompt
    /// Edit… with what an edit does. The Group tab carries none: its
    /// Served by… stands in its body. None while the prompt's editor stands
    /// open: its Cancel and Review… are the foot then.
    fn context_footer(
        &self,
        open: &ContextOpen,
        stage: &LineStage,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        match open.tab {
            ContextTab::Beads | ContextTab::Group => None,
            // No crew tab stands on a stage.
            ContextTab::Role | ContextTab::Prime => None,
            ContextTab::Stage => {
                let file = stage.stage_file.as_ref()?;
                Some(Self::context_foot(palette).child(Self::copy_path(&file.path)))
            }
            ContextTab::Prompt => {
                let ContextSubject::Stage { depot, .. } = &open.subject else {
                    return None;
                };
                let group = stage.route.as_ref().and_then(|route| route.chain.first())?;
                let prompt = group.prompt.as_ref()?;
                let owner = PromptOwner::Group(group.name.clone());
                self.context_prompt_foot(depot, owner, prompt, palette, cx)
            }
        }
    }

    /// A crew drawer's foot: on the Role tab Edit… with what an edit does,
    /// and Copy Path. The Prime tab lists, and carries none.
    fn context_crew_footer(
        &self,
        open: &ContextOpen,
        model: &Model,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let ContextSubject::Crew { depot, member } = &open.subject else {
            return None;
        };
        if !matches!(open.tab, ContextTab::Role) {
            return None;
        }
        let prompt = Self::context_role(open, model)?;
        let owner = PromptOwner::Crew(member.clone());
        self.context_prompt_foot(depot, owner, prompt, palette, cx)
    }

    /// The foot under a prompt, a group's or a crew member's: what an edit of
    /// it does, or why it has none, under Edit… and Copy Path. None while its
    /// editor stands open.
    fn context_prompt_foot(
        &self,
        depot: &str,
        owner: PromptOwner,
        prompt: &LinePrompt,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        if self.prompt_edit_at(depot, &owner).is_some() {
            return None;
        }
        let editable = model::prompt_editable(prompt);
        let note = match editable {
            true => Some(("context foot note", edit_note(prompt, depot))),
            false => (!prompt.why.is_empty()).then(|| ("context edit why", prompt.why.clone())),
        };
        let edit = editable.then(|| {
            let (depot, prompt) = (depot.to_string(), prompt.clone());
            button_bezel("context edit", "Edit…")
                .disabled(self.line_stale())
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.edit_prompt(&depot, &owner, &prompt, window, cx)
                }))
        });
        Some(
            Self::context_foot(palette)
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .children(edit)
                        .child(Self::copy_path(&prompt.path)),
                )
                .children(note.map(|(selector, words)| {
                    div().max_w(rems(READING_WIDTH / 16.)).child(
                        div()
                            .text_size(rems(TYPE_BODY))
                            .text_color(palette.faint)
                            .debug_selector(move || selector.to_string())
                            .child(words),
                    )
                })),
        )
    }

    /// The drawer's foot, which holds what can be done with what is read.
    fn context_foot(palette: Palette) -> Div {
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap_2()
            .px(px(PANE_SIDE))
            .py_3()
            .border_t_1()
            .border_color(palette.line)
    }

    /// Copy Path, which returns the file's path whole. Its words, not its
    /// room, start where the foot's do.
    fn copy_path(path: &str) -> Div {
        let path = path.to_string();
        div().flex().child(
            button_plain("context copy path", "Copy Path")
                .ml(rems(-0.75))
                .on_click(move |_, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(path.clone()))
                }),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_file_folds_past_its_shown_lines_with_the_rest_counted() {
        assert_eq!(folded("", 30), None);
        assert_eq!(folded("one\n", 30), None);
        let thirty = (0..30).map(|n| format!("{n}\n")).collect::<String>();
        assert_eq!(folded(&thirty, 30), None);
        let over = format!("{thirty}last");
        assert_eq!(folded(&over, 30), Some((thirty.as_str(), 1)));
        let two = format!("{thirty}last\nbut one\n");
        assert_eq!(folded(&two, 30), Some((thirty.as_str(), 2)));
    }

    /// The note under Edit says what an edit does: a prompt's is written by
    /// the yard itself, and a depot's own role file's is filed as a bead in
    /// the depot, which is not the yard's to write.
    #[test]
    fn the_foot_note_says_what_an_edit_does_to_a_prompt_and_to_a_role_file() {
        let prompt = LinePrompt {
            carriable: true,
            ..Default::default()
        };
        assert_eq!(edit_note(&prompt, "yardr"), EDIT_NOTE);
        let role = LinePrompt {
            source: "depot".into(),
            found: ".yardr/roles/builders.md".into(),
            commit: "9f1c2ab".into(),
            ..Default::default()
        };
        assert_eq!(
            edit_note(&role, "yardr"),
            "Review… shows the change line by line first. Once you press File Bead, a bead is filed in yardr with the new text for a builder to commit; the prompt changes once that lands."
        );
    }

    #[test]
    fn the_group_tab_names_its_runner_and_crew_context_names_its_prime() {
        let herdr = LineGroup {
            runner: "herdr".into(),
            kind: "claude".into(),
            model: "opus".into(),
            ..Default::default()
        };
        assert_eq!(
            runner_detail(&herdr),
            Some(("Harness", "claude · model opus".to_string()))
        );
        let bare = LineGroup {
            runner: "herdr".into(),
            ..Default::default()
        };
        assert_eq!(
            runner_detail(&bare),
            Some(("Harness", "the harness's own".to_string()))
        );
        let exec = LineGroup {
            runner: "exec".into(),
            cmd: "scripts/merge-local --fast".into(),
            ..Default::default()
        };
        assert_eq!(
            runner_detail(&exec),
            Some(("Command", "scripts/merge-local --fast".to_string()))
        );
        let people = LineGroup {
            runner: "manual".into(),
            members: vec!["jo".into(), "sam".into()],
            ..Default::default()
        };
        assert_eq!(
            runner_detail(&people),
            Some(("Members", "jo, sam".to_string()))
        );
        let anyone = LineGroup {
            runner: "manual".into(),
            ..Default::default()
        };
        assert_eq!(
            runner_detail(&anyone),
            Some(("Members", "Anyone may move a bead on".to_string()))
        );
        let peer = LineGroup {
            runner: "peer".into(),
            yard: "elsewhere".into(),
            ..Default::default()
        };
        assert_eq!(
            runner_detail(&peer),
            Some(("Yard", "elsewhere".to_string()))
        );
        assert_eq!(runner_detail(&LineGroup::default()), None);
        assert_eq!(
            prompt_meta("home", 38, "builders"),
            "home · 38 lines · the prompt builders starts each session with"
        );
        assert_eq!(
            prompt_meta("pack starter", 38, "builders"),
            "line starter · 38 lines · the prompt builders starts each session with"
        );
        assert_eq!(
            prompt_meta("", 1, "builders"),
            "1 line · the prompt builders starts each session with"
        );
        assert_eq!(
            serves_words("footplate", "default", "new"),
            "serves stage new of footplate's default"
        );
        assert_eq!(
            unserved_words("footplate", "default", "review"),
            "No group serves review in footplate's default flow: a bead here waits for a person to move it."
        );
        assert_eq!(
            role_meta("footplate", 178),
            "depot footplate · 178 lines · read when its session starts"
        );
        assert_eq!(
            role_meta("notes", 1),
            "depot notes · 1 line · read when its session starts"
        );
        assert_eq!(prime_command("yardmaster"), "yardr prime --crew yardmaster");
        // The Prime tab's operator item, from what the prime says of them.
        assert_eq!(
            prime_operator_words(&the_operator()),
            Some(OperatorWords {
                style: Some("show · Show me".to_string()),
                tells: Some("Explain briefly what you do. Show the command you run.".to_string()),
                note: Some("I read diffs, not prose".to_string()),
                whose: "jo's settings · every session reads both".to_string(),
            })
        );
        // A note alone has no style, no answer and nothing the style asks.
        let note = PrimeOperator {
            style: String::new(),
            label: String::new(),
            tells: String::new(),
            ..the_operator()
        };
        assert_eq!(
            prime_operator_words(&note),
            Some(OperatorWords {
                style: None,
                tells: None,
                note: Some("I read diffs, not prose".to_string()),
                whose: "jo's settings".to_string(),
            })
        );
        // A style alone says what it asks and no note; one with no label
        // names the style only.
        let style = PrimeOperator {
            note: String::new(),
            label: String::new(),
            ..the_operator()
        };
        assert_eq!(
            prime_operator_words(&style),
            Some(OperatorWords {
                style: Some("show".to_string()),
                tells: Some("Explain briefly what you do. Show the command you run.".to_string()),
                note: None,
                whose: "jo's settings".to_string(),
            })
        );
        // Neither: the prime says nothing of them, and the tab has no item.
        // What the style asks is not said without the style.
        let neither = PrimeOperator {
            name: "jo".into(),
            tells: "Explain briefly what you do.".into(),
            ..Default::default()
        };
        assert_eq!(prime_operator_words(&neither), None);
        assert_eq!(prime_operator_words(&PrimeOperator::default()), None);
        // A name the yard left out is the yard's settings; marks of
        // direction and control characters in the words are cut.
        let unnamed = PrimeOperator {
            name: String::new(),
            note: "\u{202e}read\u{7} diffs".into(),
            style: String::new(),
            ..the_operator()
        };
        assert_eq!(
            prime_operator_words(&unnamed).map(|words| (words.note, words.whose)),
            Some((
                Some("read diffs".to_string()),
                "the yard's settings".to_string()
            ))
        );
        // The tab's label counts its items, as the prime carries them.
        let mut prime = PrimeInputs {
            operator: Some(the_operator()),
            ..Default::default()
        };
        // The role, the memories and the depots' rules always stand, each
        // saying where it has nothing; the operator's where the prime has
        // their words.
        assert_eq!(prime_items(&prime), 4);
        assert_eq!(prime_count(Some(&prime)), Some(4));
        prime.operator = None;
        assert_eq!(prime_count(Some(&prime)), Some(3));
        // An operator with neither style nor note is none.
        prime.operator = Some(PrimeOperator {
            name: "jo".into(),
            ..Default::default()
        });
        assert_eq!(prime_count(Some(&prime)), Some(3));
        // No prime read, as while it is read and where it is not made.
        assert_eq!(prime_count(None), None);
        // The words of its files and memories.
        assert_eq!(
            prime_file_meta(12, true),
            "12 lines · as its session reads it"
        );
        assert_eq!(prime_file_meta(1, true), "1 line · as its session reads it");
        assert_eq!(prime_file_meta(41, false), "41 lines");
        assert_eq!(prime_file_meta(0, false), "0 lines");
        let memory = |scope: &str, expires: &str| PrimeMemory {
            id: "mem-lamps".into(),
            title: "Lamps are lit at dusk".into(),
            scope: scope.into(),
            expires: expires.into(),
            updated_at: "2026-10-08T09:30:00Z".into(),
        };
        assert_eq!(
            prime_memory_meta(&memory("all", ""), "dispatcher"),
            "the yard's"
        );
        assert_eq!(
            prime_memory_meta(&memory("crew:dispatcher", ""), "dispatcher"),
            "dispatcher's own"
        );
        // A scope that is neither is said as it stands, as one line.
        assert_eq!(
            prime_memory_meta(&memory("crew:other\n", ""), "dispatcher"),
            "crew:other"
        );
        assert_eq!(prime_memory_meta(&memory("", ""), "dispatcher"), "");
        // Where one retires the time follows, in the zone of the reader.
        let until = model::grant_time("2026-10-08T09:30:00Z");
        assert!(!until.is_empty());
        assert_eq!(
            prime_memory_meta(&memory("all", "2026-10-08T09:30:00Z"), "dispatcher"),
            format!("the yard's · until {until}")
        );
        assert_eq!(
            prime_memory_meta(&memory("", "2026-10-08T09:30:00Z"), "dispatcher"),
            format!("until {until}")
        );
        // A time the yard did not write as one is no expiry.
        assert_eq!(
            prime_memory_meta(&memory("all", "soon"), "dispatcher"),
            "the yard's"
        );
        assert_eq!(prime_more_words(0), None);
        assert_eq!(prime_more_words(3), Some("3 more".to_string()));
        // A title is one line of letters, whoever wrote it.
        assert_eq!(
            prime_one_line("The  signal box\n is\tclosed\u{202e}\u{7}"),
            "The signal box is closed"
        );
    }

    /// What the yard's example says of the operator (docs/api.md, Prime).
    fn the_operator() -> PrimeOperator {
        PrimeOperator {
            name: "jo".into(),
            style: "show".into(),
            label: "Show me".into(),
            tells: "Explain briefly what you do.\nShow the command you run.".into(),
            note: "I read diffs, not prose".into(),
        }
    }
}
