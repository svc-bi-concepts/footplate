//! What a crew member runs on, beside the line its mail is written in: the
//! quiet control with the model and the effort, the menu it opens, and the
//! popover a pick opens, where the harness, the model and the effort are
//! chosen and what will really run is read before Switch.
//!
//! A switch costs the member a handoff, so a pick alone saves nothing: the
//! popover asks the yard for the plan (`PutCrewSettings` with no `expect`)
//! at its opening and after each change in it, and Switch sends that same
//! edit with the plan given back whole. The rules are plain functions of
//! what the yard answered, tested with no screen.

use std::fmt::Display;

use chrono::{DateTime, TimeZone, Utc};
use gpui::{
    AnyElement, App, Context, Div, Entity, FocusHandle, Focusable, FontWeight, Window, div,
    prelude::*, px, rems,
};
use gpui_kit::component::{
    Selectable, Sizable,
    button::{Button, ButtonVariants},
    input::{InputEvent, InputState},
};

use super::Footplate;
use super::agents::{
    EditShell, HARNESS_DEFAULT, MenuEntry, MenuMore, edit_shell, kit_hang, menu_frame_through,
    model_choices, save_failed_words,
};
use super::keys::{CREW_RUN_CONTEXT, SECONDARY};
use super::providers::{ago, label, provider_label};
use super::ui::{Choice, Picker, input as kit_input, select as kit_select, text_measured};
use crate::api::{
    CrewChange, CrewLogin, CrewMember, CrewRuns, ListFor, ModelRow, ProviderKind, Providers,
};
use crate::model::{Effect, Model, PlaceList, line_too_old};
use crate::select;
use crate::theme::{Palette, TYPE_BODY, TYPE_CODE, TYPE_LABEL, TYPE_META};

/// What the control, its menu and its popover hang by, and what the
/// popover's selectors stand under.
const RUN: &str = "crew run";
const PART: &str = "crew switch";

/// What stands for a harness's evidence of a login where there is none.
const NOT_SIGNED_IN: &str = "not signed in";

/// What stands for a provider the yard does not know, in the plan and as the
/// choice that says so.
const NOT_KNOWN: &str = "not known";

/// What stands for an account the yard cannot read.
const ACCOUNT_NOT_KNOWN: &str = "account not known";

/// What stands beside a setting that the list of its models lacks, a model's
/// own effort, and under a list that is not read yet.
const NOT_IN_LIST: &str = "not in the list";
const OWN_LEVEL: &str = "the model's own";
const READING: &str = "reading the list\u{2026}";

/// The last choice of every list of models, which asks for the id of one that
/// no list names. Its value can be no id, and is never a setting's.
pub(crate) const OTHER_MODEL: &str = "\u{0}other";
const OTHER_WORDS: &str = "Other model\u{2026}";

/// Presses `keys` for a shot, once the menu or the popover it opened has
/// taken the keys, as the next frame makes it.
#[cfg(debug_assertions)]
fn pose_keys(keys: &'static [&'static str], window: &mut Window) {
    window.on_next_frame(move |window, _| {
        window.on_next_frame(move |window, cx| {
            for key in keys {
                window.dispatch_keystroke(gpui::Keystroke::parse(key).unwrap(), cx);
            }
        })
    });
}

/// The flags of a member that are no preset's, over the flags themselves.
const OWN_FLAGS: &str = "own flags";
const NO_FLAGS: &str = "no flags";

/// The labels' column of the popover in rems, as its words grow with the text
/// size: the longest is Permissions.
const LABEL: f32 = 5.;

/// The popover, in pixels: its width, and what of the window's height is not
/// its body's: its foot with a refusal of two lines, and the margins it keeps
/// to the window.
const WIDE: f32 = 420.;
const NOT_BODY: f32 = 130.;
const BODY_LEAST: f32 = 120.;

/// What a pick changes. The first three are the menu's too; Permissions and
/// Provider are asked in the popover alone, where the plan needs them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RunPick {
    Harness,
    Model,
    Effort,
    Preset,
    Provider,
}

/// Every pick, in the order the popover's Selects stand.
const PICKS: [RunPick; 5] = [
    RunPick::Harness,
    RunPick::Model,
    RunPick::Effort,
    RunPick::Preset,
    RunPick::Provider,
];

impl RunPick {
    /// Its Select's selector, which its rows' selectors start with.
    fn field(self) -> &'static str {
        match self {
            RunPick::Harness => "crew switch harness",
            RunPick::Model => "crew switch model",
            RunPick::Effort => "crew switch effort",
            RunPick::Preset => "crew switch permissions",
            RunPick::Provider => "crew switch provider",
        }
    }

    fn label(self) -> &'static str {
        match self {
            RunPick::Harness => "Harness",
            RunPick::Model => "Model",
            RunPick::Effort => "Effort",
            RunPick::Preset => "Permissions",
            RunPick::Provider => "Provider",
        }
    }

    /// What its Select says where nothing is chosen.
    fn asks(self) -> &'static str {
        match self {
            RunPick::Preset => "Pick what it may do",
            RunPick::Provider => "Pick the provider",
            _ => "Pick one",
        }
    }
}

/// The three settings of a crew member the menu shows and changes: a model
/// or an effort empty where the harness's own applies, the kind empty where
/// the window cannot tell it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct RunSettings {
    pub kind: String,
    pub model: String,
    pub effort: String,
}

/// One edit of a crew member's settings, as `PutCrewSettings` takes it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct RunEdit {
    pub set: Vec<(&'static str, String)>,
    pub unset: Vec<&'static str>,
    pub preset: Option<String>,
}

impl RunEdit {
    pub fn is_empty(&self) -> bool {
        self.set.is_empty() && self.unset.is_empty()
    }

    /// Whether the yard weighs it: everything but an effort alone.
    pub fn weighed(&self) -> bool {
        let mut keys = self
            .set
            .iter()
            .map(|(key, _)| *key)
            .chain(self.unset.iter().copied());
        !(keys.all(|key| key == "effort") && self.preset.is_none())
    }
}

/// The edit that takes a member from `read` to `now`, with the permission
/// preset and the provider picked beside it (`provider` empty where the
/// person said that it is not known). A change of kind takes the old kind's
/// model and effort away by itself, so it unsets neither.
pub(crate) fn run_edit(
    read: &RunSettings,
    now: &RunSettings,
    preset: Option<&str>,
    provider: Option<&str>,
) -> RunEdit {
    let mut edit = RunEdit::default();
    let moved = read.kind != now.kind;
    if moved {
        edit.set.push(("kind", now.kind.clone()));
        edit.preset = preset.map(str::to_string);
    }
    for (key, was, is) in [
        ("model", &read.model, &now.model),
        ("effort", &read.effort, &now.effort),
    ] {
        match (moved, is.is_empty()) {
            (true, true) => {}
            (true, false) => edit.set.push((key, is.clone())),
            (false, _) if was == is => {}
            (false, true) => edit.unset.push(key),
            (false, false) => edit.set.push((key, is.clone())),
        }
    }
    if let Some(provider) = provider.filter(|word| !word.is_empty()) {
        edit.set.push(("provider", provider.to_string()));
    }
    edit
}

/// The kind a crew member runs: the one its record names, or, where it names
/// none, the one `Providers` lists it under, the yard's default.
pub(crate) fn member_kind<'a>(
    member: &CrewMember,
    providers: &'a Providers,
) -> Option<&'a ProviderKind> {
    match member.kind.is_empty() {
        true => (providers.kinds.iter())
            .find(|kind| kind.crew.iter().any(|used| used.name == member.name)),
        false => kind_of(&member.kind, providers),
    }
}

fn kind_of<'a>(kind: &str, providers: &'a Providers) -> Option<&'a ProviderKind> {
    providers.kinds.iter().find(|known| known.kind == kind)
}

/// What the member runs on, as its record and `Providers` have it.
pub(crate) fn settings_of(member: &CrewMember, providers: &Providers) -> RunSettings {
    RunSettings {
        kind: member_kind(member, providers)
            .map_or_else(|| member.kind.clone(), |kind| kind.kind.clone()),
        model: member.model.clone(),
        effort: member.effort.clone(),
    }
}

/// A kind by its label, or by its word where the yard told of none.
fn harness_words(kind: &str, providers: &Providers) -> String {
    kind_of(kind, providers).map_or_else(|| kind.to_string(), |known| label(known).to_string())
}

/// The control's words: the model, or the harness's label where none is set,
/// and the effort, empty where none is.
pub(crate) fn control_words(member: &CrewMember, providers: &Providers) -> (String, String) {
    let run = settings_of(member, providers);
    let model = match (run.model.is_empty(), run.kind.is_empty()) {
        (false, _) => run.model,
        (true, false) => harness_words(&run.kind, providers),
        (true, true) => HARNESS_DEFAULT.to_string(),
    };
    (model, run.effort)
}

/// A model or an effort as a list says it.
fn setting_words(value: &str) -> String {
    match value.is_empty() {
        true => HARNESS_DEFAULT.to_string(),
        false => value.to_string(),
    }
}

/// One choice of a list of models or of efforts: the value the setting
/// takes, empty for the harness's default, what a person reads, and what
/// stands fainter beside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Offer {
    pub value: String,
    pub words: String,
    pub note: Option<String>,
}

impl Offer {
    fn of(value: &str) -> Offer {
        Offer {
            value: value.to_string(),
            words: setting_words(value),
            note: None,
        }
    }

    fn noted(self, note: Option<&str>) -> Offer {
        Offer {
            note: note.map(str::to_string),
            ..self
        }
    }
}

/// What the selector of a list's row ends in, for the row of `value`.
pub(crate) fn row_name(value: &str) -> &str {
    match value {
        "" => "default",
        OTHER_MODEL => "other model",
        value => value,
    }
}

/// The rows a list of models shows: `rows`, with `picked` after the default
/// where a person typed it and none of them has it, and the choice to type
/// another last. The yard has not said that a list lacks what was typed, so
/// nothing stands beside it.
pub(crate) fn models_shown(mut rows: Vec<Offer>, picked: &str) -> Vec<Offer> {
    if !rows.iter().any(|row| row.value == picked) {
        rows.insert(rows.len().min(1), Offer::of(picked));
    }
    rows.push(Offer {
        value: OTHER_MODEL.to_string(),
        words: OTHER_WORDS.to_string(),
        note: None,
    });
    rows
}

/// The field a model's id is typed in, in the place of its Select.
pub(crate) fn model_field(window: &mut Window, cx: &mut App) -> Entity<InputState> {
    cx.new(|cx| InputState::new(window, cx).placeholder("a model's id"))
}

/// Gives the field the keys, holding the model now set, selected.
pub(crate) fn ask_model(
    field: &Entity<InputState>,
    model: &str,
    window: &mut Window,
    cx: &mut App,
) {
    field.update(cx, |field, cx| {
        field.set_value(model.to_string(), window, cx);
        field.select_all(window, cx);
        field.focus(window, cx);
    });
}

/// The id typed in the field; none where it is empty, or is `stands`.
pub(crate) fn typed_model(field: &Entity<InputState>, stands: &str, cx: &App) -> Option<String> {
    let typed = field.read(cx).value().trim().to_string();
    (!typed.is_empty() && typed != stands).then_some(typed)
}

/// The models `place` can be given of `kind`, for a crew member's menu and
/// popover and a group's Edit panel alike, and the line under them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Models {
    pub rows: Vec<Offer>,
    /// When the list was read, why there is none, or that it is being read.
    pub line: Option<String>,
    /// What the line says with its time as the yard wrote it, which changes
    /// only with the list, where "4m ago" changes by itself.
    pub read: String,
}

/// What a list of `place`'s models offers, with the harness's default first
/// and `current` after it where the list lacks it, marked where the yard says
/// so: the rows of the list that names `place`, those of one provider
/// together, or what the harness file offers where there are none. While no
/// list names `place` yet it says so, and never shows another's. A yard that
/// keeps no lists has the one the kind's agent gave.
pub(crate) fn models_for<Tz: TimeZone>(
    model: &Model,
    kind: Option<&ProviderKind>,
    place: &ListFor,
    current: &str,
    now: &DateTime<Tz>,
) -> Models
where
    Tz::Offset: Display,
{
    let plain = |listed: &[String]| -> Vec<Offer> {
        (model_choices(current, listed).iter())
            .map(|value| Offer::of(value))
            .collect()
    };
    let Some(kind) = kind else {
        // The yard's kinds are not read yet, or could not be.
        let line = match (model.providers(), model.keeps_lists()) {
            (None, None | Some(true)) => match model.providers_notice() {
                Some(why) => Some(why.to_string()),
                None => Some(READING.to_string()),
            },
            _ => None,
        };
        return Models {
            rows: plain(&[]),
            line,
            read: String::new(),
        };
    };
    match model.place_list(kind, place) {
        PlaceList::Older => Models {
            rows: plain(match kind.models.is_empty() {
                true => &kind.offers,
                false => &kind.models,
            }),
            ..Models::default()
        },
        PlaceList::Reading => Models {
            rows: plain(&[]),
            line: Some(READING.to_string()),
            read: String::new(),
        },
        PlaceList::NoRows(why) => Models {
            rows: plain(&kind.offers),
            line: Some(match why.is_empty() {
                true => "no models listed".to_string(),
                false => format!("not listed: {why}"),
            }),
            read: why.to_string(),
        },
        PlaceList::Rows { list, failed } => {
            let mut rows = vec![Offer::of("")];
            if !current.is_empty() && !list.rows.iter().any(|row| row.id == current) {
                let lacks = model.unlisted(kind, place, current, "model");
                rows.push(Offer::of(current).noted(lacks.then_some(NOT_IN_LIST)));
            }
            let mut whose: Vec<&str> = Vec::new();
            for row in &list.rows {
                if !whose.contains(&row.provider.as_str()) {
                    whose.push(&row.provider);
                }
            }
            for whose in whose {
                rows.extend(
                    (list.rows.iter())
                        .filter(|row| row.provider == whose)
                        .map(|row| Offer {
                            value: row.id.clone(),
                            words: row.name().to_string(),
                            note: (!whose.is_empty()).then(|| whose.to_string()),
                        }),
                );
            }
            let why = failed.unwrap_or(&list.unknown);
            Models {
                rows,
                line: Some(list_words(&list.read_at, why, now)),
                read: format!("{}\n{why}", list.read_at),
            }
        }
    }
}

/// When a list was read, at `read_at`, and why the last read of it failed,
/// where `why` says.
pub(crate) fn list_words<Tz: TimeZone>(read_at: &str, why: &str, now: &DateTime<Tz>) -> String
where
    Tz::Offset: Display,
{
    let read = format!("list read {}", ago(read_at, now));
    match why.is_empty() {
        true => read,
        false => format!("{read} \u{b7} the last read failed: {why}"),
    }
}

/// The line under a Select of models ([`Models::line`]).
pub(crate) fn list_line(selector: &'static str, words: String, palette: Palette) -> Div {
    div()
        .debug_selector(move || selector.to_string())
        .text_size(rems(TYPE_META))
        .text_color(palette.faint)
        .child(text_measured(selector, words))
}

/// The row of `chosen` in `place`'s list, where the yard keeps one.
fn listed_row<'a>(
    model: &'a Model,
    kind: &'a ProviderKind,
    place: &ListFor,
    chosen: &str,
) -> Option<&'a ModelRow> {
    match model.place_list(kind, place) {
        PlaceList::Rows { list, .. } => list.rows.iter().find(|row| row.id == chosen),
        _ => None,
    }
}

/// The efforts the model `chosen` takes: its own, else the kind's.
pub(crate) fn levels<'a>(kind: &'a ProviderKind, row: Option<&'a ModelRow>) -> &'a [String] {
    match row {
        Some(row) if !row.efforts.is_empty() => &row.efforts,
        _ => kind.efforts.as_deref().unwrap_or_default(),
    }
}

/// What a list of the efforts of the model `chosen` offers, with `current`
/// after the default where the model lacks it, and the model's own default
/// marked. Nothing for a kind that takes none, nor for a model that has one
/// level and runs at it: the model was the choice.
pub(crate) fn efforts_for(
    model: &Model,
    kind: Option<&ProviderKind>,
    place: &ListFor,
    chosen: &str,
    current: &str,
) -> Vec<Offer> {
    let Some(kind) = kind else {
        return Vec::new();
    };
    let row = listed_row(model, kind, place, chosen);
    let levels = levels(kind, row);
    let own = row.map_or("", |row| row.effort.as_str());
    let fixed = matches!(levels, [only] if only == own && (current.is_empty() || current == own));
    if levels.is_empty() || fixed {
        return Vec::new();
    }
    let lacks = !levels.iter().any(|level| level == current)
        && model.unlisted(kind, place, chosen, "effort");
    (model_choices(current, levels).iter())
        .map(|level| {
            let note = match level.as_str() {
                "" => None,
                level if level == own => Some(OWN_LEVEL),
                level if level == current && lacks => Some(NOT_IN_LIST),
                _ => None,
            };
            Offer::of(level).noted(note)
        })
        .collect()
}

/// Whether the model `chosen` can be left at `effort`: one that lacks it
/// goes back to its default. A yard that keeps no lists does not say which
/// model takes which.
pub(crate) fn keeps_effort(
    model: &Model,
    kind: Option<&ProviderKind>,
    place: &ListFor,
    chosen: &str,
    effort: &str,
) -> bool {
    let Some(kind) = kind.filter(|kind| kind.lists.is_some() && !effort.is_empty()) else {
        return true;
    };
    let levels = levels(kind, listed_row(model, kind, place, chosen));
    levels.is_empty() || levels.iter().any(|level| level == effort)
}

/// The kinds the member can be moved to: those on the yard's machine, with
/// the one it runs whatever is said of that.
pub(crate) fn harnesses<'a>(providers: &'a Providers, current: &str) -> Vec<&'a ProviderKind> {
    (providers.kinds.iter())
        .filter(|kind| kind.installed == Some(true) || kind.kind == current)
        .collect()
}

/// The preset of `to` that stands chosen when the member comes to it: the
/// first that is `strong` as today's is. None where today's flags are no
/// preset's, or where none is alike. `strong` says only that a session never
/// stops to ask, so it orders the choice and says nothing of what else the
/// two let a session do.
pub(crate) fn preset_alike(
    today: &CrewRuns,
    from: Option<&ProviderKind>,
    to: &ProviderKind,
) -> Option<String> {
    let strong = (from?.presets.iter())
        .find(|preset| preset.label == today.preset)?
        .strong;
    (to.presets.iter())
        .find(|preset| preset.strong == strong)
        .map(|preset| preset.label.clone())
}

/// The flags word for word, each quoted where it would not read as one word.
fn flags_words(args: &[String]) -> String {
    let word = |arg: &String| match arg.is_empty()
        || arg.contains(|c: char| c.is_whitespace() || matches!(c, '\'' | '"'))
    {
        true => format!("'{}'", arg.replace('\'', "'\\''")),
        false => arg.clone(),
    };
    match args.is_empty() {
        true => NO_FLAGS.to_string(),
        false => args.iter().map(word).collect::<Vec<_>>().join(" "),
    }
}

/// What a session may do, as the plan has it: the preset's label with its
/// flags, or the flags as the member's own where no preset has them.
pub(crate) fn permission_words(runs: &CrewRuns) -> String {
    let name = match runs.preset.is_empty() {
        true => OWN_FLAGS,
        false => &runs.preset,
    };
    format!("{name}: {}", flags_words(&runs.args))
}

/// The provider, by its maker as Providers names it.
fn provider_words(word: &str, providers: &Providers) -> String {
    match word.is_empty() {
        true => NOT_KNOWN.to_string(),
        false => provider_label(providers, word).to_string(),
    }
}

/// One session's login: how it reaches the session, and the account.
pub(crate) fn login_words(login: &CrewLogin) -> String {
    let way = match login.way.as_str() {
        "env_file" => "its own env file",
        "env_command" => "its own env command",
        "key" => "the yard's key file",
        "program" => "the harness's own login",
        "" => "not known how",
        other => other,
    };
    let account = match login.account.is_empty() {
        true => ACCOUNT_NOT_KNOWN,
        false => &login.account,
    };
    format!("{way}, {account}")
}

/// One line of what will run: its label, its words, and the words it had
/// where they change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RunRow {
    pub key: String,
    pub label: &'static str,
    pub words: String,
    pub was: Option<String>,
}

/// What will really run, from the plan: the permissions, the provider and a
/// line for each login, the line session's first.
pub(crate) fn run_rows(plan: &CrewChange, providers: &Providers) -> Vec<RunRow> {
    let row = |key: String, label, was: Option<String>, words: String| RunRow {
        key,
        label,
        was: was.filter(|was| *was != words),
        words,
    };
    let mut rows = vec![
        row(
            "permissions".to_string(),
            "Permissions",
            Some(permission_words(&plan.was)),
            permission_words(&plan.is),
        ),
        row(
            "provider".to_string(),
            "Provider",
            Some(provider_words(&plan.was.provider, providers)),
            provider_words(&plan.is.provider, providers),
        ),
    ];
    // An effort the new model lacks went with the old one, and its Select
    // may be gone with it. A new harness takes the effort in any case.
    if plan.was.kind == plan.is.kind && plan.is.effort.is_empty() {
        rows.extend((!plan.was.effort.is_empty()).then(|| {
            row(
                "effort".to_string(),
                "Effort",
                Some(plan.was.effort.clone()),
                HARNESS_DEFAULT.to_string(),
            )
        }));
    }
    rows.extend(plan.is.logins.iter().map(|login| {
        let whose = match login.user.is_empty() {
            true => "line session".to_string(),
            false => format!("session with {}", login.user),
        };
        let was = (plan.was.logins.iter()).find(|was| was.user == login.user);
        let mut row = row(
            format!("login {}", login.user).trim().to_string(),
            "Login",
            was.map(login_words),
            login_words(login),
        );
        row.words = format!("{whose}: {}", row.words);
        row
    }));
    rows
}

/// What Switch does, in words. `fallback` is whether the change takes a
/// fallback model away, `sign_in` the harness the yard will ask a login of.
pub(crate) fn switch_words(name: &str, fallback: bool, sign_in: Option<&str>) -> String {
    let mut words = format!(
        "{name} writes a handoff first, then starts again on this. {name} switches when it is \
         next idle. The handoff takes less than a minute."
    );
    if fallback {
        words.push_str(" Its fallback model is removed.");
    }
    if let Some(harness) = sign_in {
        words.push_str(&format!(" The yard will ask you to sign in to {harness}."));
    }
    words
}

/// The quiet line beside the control while a switch stands: the member still
/// works, or it was idle since and writes its handoff.
pub(crate) fn waiting_words(name: &str, idle: bool) -> String {
    match idle {
        true => format!("{name} is writing its handoff"),
        false => format!("switches when {name} is idle"),
    }
}

/// The popover while it stands: whose settings, as they were read and as
/// they are picked, what the yard said to the last plan, and whether a call
/// is with it.
pub(crate) struct RunDraft {
    /// Which call this is waiting for: an answer to an older one, or to
    /// another popover's, says nothing here.
    pub call: u64,
    pub crew: String,
    pub read: RunSettings,
    pub now: RunSettings,
    /// The permission preset picked for a new kind.
    pub preset: Option<String>,
    /// The provider picked where the plan knew none: empty for `not known`.
    pub provider: Option<String>,
    /// What the member runs on, once a plan told.
    pub today: Option<CrewRuns>,
    /// The last plan with the edit it is of, which Switch sends.
    pub plan: Option<(RunEdit, CrewChange)>,
    pub planning: bool,
    pub sending: bool,
    /// What the last call that did not go says, in red where it was refused.
    pub said: Option<(String, bool)>,
    focus: FocusHandle,
    /// The Select the keys walked to last.
    at: Option<RunPick>,
    /// The model as its field opened with it, while an id is typed there in
    /// the place of the Select. A plan can move the member's model
    /// meanwhile, and a field nobody typed in must not put the old one back.
    typing: Option<String>,
}

impl RunDraft {
    pub fn edit(&self) -> RunEdit {
        run_edit(
            &self.read,
            &self.now,
            self.preset.as_deref(),
            self.provider.as_deref(),
        )
    }

    fn moves_kind(&self) -> bool {
        self.read.kind != self.now.kind
    }

    fn place(&self) -> ListFor {
        ListFor::Crew(self.crew.clone())
    }

    /// The efforts of the model picked. The member's own stands in them
    /// beside its own model alone.
    fn efforts(&self, model: &Model, kind: Option<&ProviderKind>) -> Vec<Offer> {
        // A yard that keeps no lists says nothing of one model's efforts.
        let older = kind.is_some_and(|kind| kind.lists.is_none());
        let own = !self.moves_kind() && (older || self.now.model == self.read.model);
        let current = match own {
            true => self.read.effort.as_str(),
            false => "",
        };
        efforts_for(model, kind, &self.place(), &self.now.model, current)
    }

    /// Whether the new kind's permissions are still to be picked: the yard
    /// plans no change of kind without them.
    pub fn wants_preset(&self, providers: &Providers) -> bool {
        self.moves_kind()
            && self.preset.is_none()
            && kind_of(&self.now.kind, providers).is_some_and(|kind| !kind.presets.is_empty())
    }

    /// Whether the provider is the person's to say: the plan knows none, or
    /// they said it already.
    fn asks_provider(&self) -> bool {
        self.provider.is_some()
            || (self.plan.as_ref()).is_some_and(|(_, plan)| plan.is.provider.is_empty())
    }

    /// What Switch would send: the edit as it was planned, with the plan;
    /// none while anything is out, changed since, or left to be picked.
    pub fn ready(&self) -> Option<&(RunEdit, CrewChange)> {
        let planned = self.plan.as_ref()?;
        let (edit, plan) = planned;
        let known = !plan.is.provider.is_empty() || self.provider.is_some();
        (!self.planning && !self.sending && known && !edit.is_empty() && *edit == self.edit())
            .then_some(planned)
    }

    /// The settings as the yard answered them (`was`): what was not picked
    /// follows them, so that a change made elsewhere since is not undone.
    fn rebase(&mut self, was: &CrewRuns) {
        let old = std::mem::replace(
            &mut self.read,
            RunSettings {
                kind: was.kind.clone(),
                model: was.model.clone(),
                effort: was.effort.clone(),
            },
        );
        if self.now.kind == old.kind {
            self.now.kind = self.read.kind.clone();
        }
        if self.now.kind == self.read.kind {
            if self.now.model == old.model {
                self.now.model = self.read.model.clone();
            }
            if self.now.effort == old.effort {
                self.now.effort = self.read.effort.clone();
            }
        }
    }

    /// A pick made. A change of harness takes the model, the effort, the
    /// permissions and the provider with it, since each is of its kind; back
    /// on today's harness the settings are today's.
    fn pick(&mut self, pick: RunPick, value: String) {
        match pick {
            RunPick::Harness if value == self.now.kind => {}
            RunPick::Harness => {
                self.now = match value == self.read.kind {
                    true => self.read.clone(),
                    false => RunSettings {
                        kind: value,
                        ..RunSettings::default()
                    },
                };
                self.preset = None;
                self.provider = None;
            }
            RunPick::Model => self.now.model = value,
            RunPick::Effort => self.now.effort = value,
            RunPick::Preset => self.preset = Some(value),
            RunPick::Provider => self.provider = Some(value),
        }
    }
}

/// The popover's Selects and the field a model's id is typed in, made once,
/// when it is first drawn.
pub(crate) struct RunFields {
    pickers: [Picker; 5],
    pub model: Entity<InputState>,
}

impl RunFields {
    fn new(window: &mut Window, cx: &mut Context<Footplate>) -> RunFields {
        let model = model_field(window, cx);
        cx.subscribe_in(&model, window, |this, _, event: &InputEvent, window, cx| {
            // The field loses the focus with the whole window too, where
            // the person went to copy an id: it stays as they left it.
            if matches!(event, InputEvent::Blur) && window.is_window_active() {
                this.take_run_model(cx);
            }
        })
        .detach();
        RunFields {
            pickers: PICKS.map(|pick| run_picker(pick, false, window, cx)),
            model,
        }
    }

    pub fn picker(&self, pick: RunPick) -> &Picker {
        &self.pickers[pick as usize]
    }
}

fn run_picker(
    pick: RunPick,
    searchable: bool,
    window: &mut Window,
    cx: &mut Context<Footplate>,
) -> Picker {
    Picker::new(
        searchable,
        move |this, value, window, cx| {
            if value == OTHER_MODEL {
                return this.type_run_model(window, cx);
            }
            // The keys are the popover's again, so that Enter is Switch.
            if let Some(draft) = this.crew_run.as_ref() {
                window.focus(&draft.focus.clone(), cx);
            }
            this.pick_crew_run(pick, value, cx);
        },
        window,
        cx,
    )
}

/// The key of the control's menu among the window's menus.
fn menu_key(crew: &str) -> String {
    format!("{RUN} {crew}")
}

/// The key that opens the menu, as the cheatsheet and the tooltip say it.
pub(crate) fn run_key() -> String {
    format!("{SECONDARY}+shift+m")
}

impl Footplate {
    /// The crew member whose control stands beside the line: the one whose
    /// conversation is the window's pane, where the operator may switch it.
    pub(crate) fn run_shown(&self) -> Option<&CrewMember> {
        if self.covered() || self.home_open {
            return None;
        }
        let model = self.model.as_ref()?;
        if model.building() {
            return None;
        }
        model.crew_run_offered(model.selected_conversation()?)
    }

    pub(crate) fn run_menu_open(&self) -> bool {
        (self.providers_menu.as_deref()).is_some_and(|key| key.starts_with(RUN))
    }

    /// Esc on the menu or the popover, which the window's own way out asks
    /// first: whether one stood. In the model's field it puts the Select back,
    /// with the model as it was, and leaves the popover.
    pub(crate) fn leave_crew_run(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if let Some(draft) = self.crew_run.as_mut()
            && draft.typing.take().is_some()
        {
            window.focus(&draft.focus, cx);
            cx.notify();
            return true;
        }
        if self.crew_run.is_some() {
            self.shut_crew_run(Some(window), cx);
            return true;
        }
        if self.run_menu_open() {
            self.shut_menu();
            window.focus(&self.line.focus_handle(cx), cx);
            cx.notify();
            return true;
        }
        false
    }

    /// The control pressed, or its key: the menu opens at once from what
    /// was last read, and the list of the member's models is asked for behind
    /// it, which can take many seconds. A yard that keeps no lists reads all
    /// its harnesses again.
    pub(crate) fn toggle_run_menu(&mut self, by_key: bool, cx: &mut Context<Self>) {
        let Some(name) = self.run_shown().map(|member| member.name.clone()) else {
            return;
        };
        if self.run_menu_open() {
            self.shut_menu();
            cx.notify();
            return;
        }
        self.crew_run = None;
        self.providers_menu = Some(menu_key(&name));
        self.menu_select_first = by_key;
        self.change(cx, |model| match model.keeps_lists() {
            Some(false) if model.providers_asking() => Vec::new(),
            Some(false) => model.ask_providers(),
            _ => {
                let kind = (model.crew_run_offered(&name).zip(model.providers()))
                    .map(|(member, providers)| settings_of(member, providers).kind);
                model.ask_model_list(&kind.unwrap_or_default(), ListFor::Crew(name))
            }
        });
        cx.notify();
    }

    /// The menu's entries, where `key` is the menu of the control shown:
    /// the model the member runs on, then its efforts, the models of its
    /// harness and the harnesses, each a list to the side.
    pub(crate) fn run_menu_spec(&self, key: &str) -> Option<(String, Vec<MenuEntry>)> {
        let member = self
            .run_shown()
            .filter(|member| key == menu_key(&member.name))?;
        let model = self.model.as_ref()?;
        let providers = model.providers()?;
        let run = settings_of(member, providers);
        let kind = kind_of(&run.kind, providers);
        let place = ListFor::Crew(member.name.clone());
        let models = models_for(model, kind, &place, &run.model, &Utc::now());
        let entry = |pick: RunPick, value: &str, words: String, checked: bool| {
            let (crew, value) = (member.name.clone(), value.to_string());
            MenuEntry {
                selector: format!("{RUN} {} {}", pick.label(), row_name(&value)),
                label: words,
                separated: false,
                danger: false,
                disabled: false,
                act: Box::new(move |this, window, cx| {
                    this.open_crew_run(&crew, pick, value.clone(), window, cx)
                }),
                more: MenuMore {
                    checked,
                    ..MenuMore::default()
                },
            }
        };
        let offered = |pick: RunPick, offer: &Offer, current: &str| {
            let checked = offer.value == current;
            let mut entry = entry(pick, &offer.value, offer.words.clone(), checked);
            entry.more.note = offer.note.clone();
            entry
        };
        let list = |pick: RunPick, offers: &[Offer], current: &str| -> Vec<MenuEntry> {
            (offers.iter())
                .map(|offer| offered(pick, offer, current))
                .collect()
        };
        let side = |label: &str, separated: bool, under: Vec<MenuEntry>| MenuEntry {
            selector: format!("{RUN} {label}"),
            label: label.to_string(),
            separated,
            danger: false,
            disabled: false,
            act: Box::new(|_, _, _| {}),
            more: MenuMore {
                under,
                ..MenuMore::default()
            },
        };
        let stands = (models.rows.iter())
            .find(|offer| offer.value == run.model)
            .cloned()
            .unwrap_or_else(|| Offer::of(&run.model));
        let mut entries = vec![offered(RunPick::Model, &stands, &run.model)];
        let efforts = efforts_for(model, kind, &place, &run.model, &run.effort);
        let efforts = list(RunPick::Effort, &efforts, &run.effort);
        if !efforts.is_empty() {
            // The kit's row of a side list holds one text, so the level
            // stands in it, after the word.
            let words = format!("Effort\u{2003}{}", setting_words(&run.effort));
            entries.push(side(&words, true, efforts));
        }
        let rows = models_shown(models.rows, &run.model);
        let mut more = list(RunPick::Model, &rows, &run.model);
        more.extend(models.line.map(|words| MenuEntry {
            selector: format!("{RUN} models line"),
            label: words,
            separated: true,
            danger: false,
            disabled: true,
            act: Box::new(|_, _, _| {}),
            more: MenuMore {
                line: Some(models.read),
                ..MenuMore::default()
            },
        }));
        entries.push(side("More models", true, more));
        let kinds = (harnesses(providers, &run.kind).into_iter())
            .map(|kind| {
                let mut entry = entry(
                    RunPick::Harness,
                    &kind.kind,
                    label(kind).to_string(),
                    kind.kind == run.kind,
                );
                entry.more.note = (kind.signed_in.is_empty()).then(|| NOT_SIGNED_IN.to_string());
                entry
            })
            .collect();
        entries.push(side("Harness", true, kinds));
        Some((RUN.to_string(), entries))
    }

    /// A pick in the menu: the popover opens with it made. One that changes
    /// nothing opens nothing, but for [`OTHER_MODEL`], which opens it with the
    /// model's field standing, over what the member runs on today.
    pub(crate) fn open_crew_run(
        &mut self,
        crew: &str,
        pick: RunPick,
        value: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let read = (self.run_shown().filter(|member| member.name == crew))
            .zip(self.model.as_ref().and_then(|model| model.providers()))
            .map(|(member, providers)| settings_of(member, providers));
        let Some(read) = read else {
            return;
        };
        let focus = cx.focus_handle();
        let mut draft = RunDraft {
            call: 0,
            crew: crew.to_string(),
            now: read.clone(),
            read,
            preset: None,
            provider: None,
            today: None,
            plan: None,
            planning: false,
            sending: false,
            said: None,
            focus: focus.clone(),
            at: None,
            typing: None,
        };
        let other = value == OTHER_MODEL;
        if !other {
            draft.pick(pick, value);
        }
        self.crew_run = Some(draft);
        self.settle_crew_run(pick, cx);
        if !other && (self.crew_run.as_ref()).is_some_and(|draft| draft.now == draft.read) {
            self.crew_run = None;
            return;
        }
        window.focus(&focus, cx);
        if other {
            self.type_run_model(window, cx);
        }
        self.plan_crew_run(cx);
    }

    /// `Other model…`: the field stands in the place of the Model's Select.
    fn type_run_model(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = self.crew_run.as_mut().filter(|draft| !draft.sending) else {
            return;
        };
        let model = draft.now.model.clone();
        draft.typing = Some(model.clone());
        draft.at = Some(RunPick::Model);
        let fields = (self.crew_run_fields).get_or_insert_with(|| RunFields::new(window, cx));
        ask_model(&fields.model, &model, window, cx);
        cx.notify();
    }

    /// Takes the id typed as a pick of the Model and puts its Select back:
    /// whether the field stood.
    fn take_run_model(&mut self, cx: &mut Context<Self>) -> bool {
        let was = (self.crew_run.as_mut()).and_then(|draft| draft.typing.take());
        let Some((was, fields)) = was.zip(self.crew_run_fields.as_ref()) else {
            return false;
        };
        if let Some(typed) = typed_model(&fields.model, &was, cx) {
            self.pick_crew_run(RunPick::Model, typed, cx);
        }
        cx.notify();
        true
    }

    /// What a pick brings with it: a model that lacks the effort now set puts
    /// it back to the default, and a harness has its list of models for this
    /// member asked for.
    fn settle_crew_run(&mut self, pick: RunPick, cx: &mut Context<Self>) {
        let Some((draft, model)) = self.crew_run.as_mut().zip(self.model.as_ref()) else {
            return;
        };
        match pick {
            RunPick::Model => {
                let kind = (model.providers()).and_then(|all| kind_of(&draft.now.kind, all));
                let (chosen, effort) = (&draft.now.model, &draft.now.effort);
                let own = draft.now == draft.read;
                if !own && !keeps_effort(model, kind, &draft.place(), chosen, effort) {
                    draft.now.effort.clear();
                }
            }
            RunPick::Harness => {
                let (kind, place) = (draft.now.kind.clone(), draft.place());
                self.change(cx, |model| model.ask_model_list(&kind, place));
            }
            _ => {}
        }
    }

    /// A pick in the popover: what will run is asked again. Nothing while a
    /// Switch is with the yard. `not known` changes nothing the yard is
    /// asked, so the plan stands.
    pub(crate) fn pick_crew_run(&mut self, pick: RunPick, value: String, cx: &mut Context<Self>) {
        let Some(draft) = self.crew_run.as_mut().filter(|draft| !draft.sending) else {
            return;
        };
        draft.pick(pick, value);
        draft.said = None;
        self.settle_crew_run(pick, cx);
        let stands = (self.crew_run.as_ref()).is_some_and(|draft| {
            !draft.planning && (draft.plan.as_ref()).is_some_and(|(edit, _)| *edit == draft.edit())
        });
        if !stands {
            self.plan_crew_run(cx);
        }
        cx.notify();
    }

    /// Asks the yard what the picks would run (`PutCrewSettings` with no
    /// `expect`), which saves nothing. A new kind whose permissions are not
    /// picked is not asked: what the member runs on today is, once, so that
    /// the preset alike can be chosen.
    fn plan_crew_run(&mut self, cx: &mut Context<Self>) {
        let session = self.session;
        let Some(providers) = self.model.as_ref().and_then(|model| model.providers()) else {
            return;
        };
        let Some(draft) = self.crew_run.as_mut() else {
            return;
        };
        self.crew_run_calls += 1;
        let call = self.crew_run_calls;
        draft.call = call;
        draft.planning = false;
        let mut edit = draft.edit();
        if draft.wants_preset(providers) {
            draft.plan = None;
            if draft.today.is_some() {
                draft.alike(providers);
                if draft.preset.is_none() {
                    cx.notify();
                    return;
                }
                edit = draft.edit();
            } else {
                edit = RunEdit::default();
            }
        }
        draft.planning = true;
        let crew = draft.crew.clone();
        self.ask_in(
            session,
            cx,
            {
                let edit = edit.clone();
                move |client, me| send_run(client, &crew, &edit, None, me)
            },
            move |this, answered, cx| {
                if this.session != session {
                    return;
                }
                if answered.as_ref().is_err_and(line_too_old) {
                    return this.no_crew_run(cx);
                }
                let Some(draft) = (this.crew_run.as_mut()).filter(|draft| draft.call == call)
                else {
                    return;
                };
                draft.planning = false;
                match answered {
                    Ok(plan) => {
                        draft.rebase(&plan.was);
                        draft.today = Some(plan.was.clone());
                        let of = draft.edit();
                        draft.plan = Some((edit, plan));
                        // The plan is of another edit where the permissions
                        // wait, or where the member moved since it was read.
                        if draft.plan.as_ref().is_some_and(|(edit, _)| *edit != of) {
                            this.plan_crew_run(cx);
                        }
                    }
                    Err(err) => {
                        draft.plan = None;
                        let refused = matches!(err, crate::api::Error::Refused { .. });
                        draft.said = Some((err.to_string(), refused));
                    }
                }
                cx.notify();
            },
        );
        cx.notify();
    }

    /// The yard has no such call: the control goes, and what stood at it.
    fn no_crew_run(&mut self, cx: &mut Context<Self>) {
        self.shut_crew_run(None, cx);
        self.change(cx, |model| {
            model.crew_settings_unserved();
            Vec::new()
        });
    }

    /// Switch: the edit as it was planned, held to the plan whole. A refusal
    /// stays in the popover and the plan is asked again, for the person to
    /// read and press Switch again; a call with no answer says that it may
    /// or may not have saved, and the crew is read again. While a model's id
    /// is typed it takes that and sends nothing, since the person has not seen
    /// what it would run.
    pub(crate) fn switch_crew_run(&mut self, cx: &mut Context<Self>) {
        let typed = self.take_run_model(cx);
        let Some(draft) = self.crew_run.as_mut() else {
            return;
        };
        if typed {
            let focus = draft.focus.clone();
            return self.give_keys(focus, None, cx);
        }
        let Some((edit, plan)) = draft.ready().cloned() else {
            return;
        };
        draft.sending = true;
        draft.said = None;
        let (crew, call, session) = (draft.crew.clone(), draft.call, self.session);
        self.ask_in(
            session,
            cx,
            {
                let crew = crew.clone();
                move |client, me| send_run(client, &crew, &edit, Some(&plan.expect), me)
            },
            move |this, answered, cx| {
                if this.session != session {
                    return;
                }
                let mine = (this.crew_run.as_ref()).is_some_and(|draft| draft.call == call);
                match answered {
                    Ok(change) => {
                        this.change_in(session, cx, |m| m.crew_settings_read(&crew, &change));
                        if mine {
                            this.shut_crew_run(None, cx);
                        }
                    }
                    Err(err) => {
                        let (words, refused) = save_failed_words(&err, &crew);
                        if let Some(draft) = this.crew_run.as_mut().filter(|_| mine) {
                            draft.sending = false;
                            draft.said = Some((words, refused));
                        }
                        match refused {
                            true if mine => this.plan_crew_run(cx),
                            true => {}
                            false => this.change_in(session, cx, |_| vec![Effect::Crew]),
                        }
                    }
                }
                cx.notify();
            },
        );
        cx.notify();
    }

    /// The popover shuts, and the line has the keys again.
    pub(crate) fn shut_crew_run(&mut self, window: Option<&mut Window>, cx: &mut Context<Self>) {
        if self.crew_run.take().is_none() {
            return;
        }
        self.give_keys(self.line.focus_handle(cx), window, cx);
        cx.notify();
    }

    /// The popover's Selects that stand now, in order.
    fn run_picks(&self) -> Vec<RunPick> {
        let Some((draft, model)) = self.crew_run.as_ref().zip(self.model.as_ref()) else {
            return Vec::new();
        };
        let Some(providers) = model.providers() else {
            return Vec::new();
        };
        let kind = kind_of(&draft.now.kind, providers);
        (PICKS.into_iter())
            .filter(|pick| match pick {
                RunPick::Harness | RunPick::Model => true,
                RunPick::Effort => !draft.efforts(model, kind).is_empty(),
                RunPick::Preset => {
                    draft.moves_kind() && kind.is_some_and(|kind| !kind.presets.is_empty())
                }
                RunPick::Provider => draft.asks_provider(),
            })
            .collect()
    }

    /// Tab and the arrows in the popover: the Select after, or before, the
    /// one walked to last, round. From the model's field they take the id
    /// first, since the Selects that stand go by the model.
    pub(crate) fn step_crew_run(
        &mut self,
        back: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.take_run_model(cx);
        let picks = self.run_picks();
        let Some((draft, fields)) = self.crew_run.as_mut().zip(self.crew_run_fields.as_ref())
        else {
            return;
        };
        let at = draft
            .at
            .and_then(|at| picks.iter().position(|pick| *pick == at));
        let next = match (at, back) {
            (None, false) => 0,
            (None, true) => picks.len() - 1,
            (Some(at), false) => (at + 1) % picks.len(),
            (Some(at), true) => (at + picks.len() - 1) % picks.len(),
        };
        draft.at = Some(picks[next]);
        let focus = fields.picker(picks[next]).state.focus_handle(cx);
        window.focus(&focus, cx);
        cx.notify();
    }

    /// Whether one of the popover's lists stands open over it.
    pub(crate) fn run_list_open(&self, cx: &gpui::App) -> bool {
        self.crew_run.is_some()
            && (self.crew_run_fields.as_ref())
                .is_some_and(|fields| fields.pickers.iter().any(|picker| picker.is_open(cx)))
    }

    /// At the start of each frame: a menu or a popover whose conversation is
    /// not the one shown goes, and the popover's Selects are told their
    /// choices and what stands picked.
    pub(crate) fn sync_crew_run(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        #[cfg(debug_assertions)]
        self.shot_crew_run(window, cx);
        let shown = self.run_shown().map(|member| member.name.clone());
        if self.run_menu_open() && self.providers_menu != shown.as_deref().map(menu_key) {
            self.shut_menu();
        }
        if self
            .crew_run
            .as_ref()
            .is_some_and(|draft| Some(&draft.crew) != shown.as_ref())
        {
            self.crew_run = None;
        }
        self.crew_run_room = (window.viewport_size().height - px(NOT_BODY)).max(px(BODY_LEAST));
        let picks = self.run_picks();
        let given: Vec<(RunPick, Vec<Choice>, String)> = picks
            .iter()
            .filter_map(|pick| self.run_choices(*pick))
            .collect();
        if given.is_empty() {
            return;
        }
        let mut fields = self
            .crew_run_fields
            .take()
            .unwrap_or_else(|| RunFields::new(window, cx));
        for (pick, choices, chosen) in given {
            fields.pickers[pick as usize].sync(
                choices,
                &chosen,
                move |searchable, window, cx| run_picker(pick, searchable, window, cx),
                window,
                cx,
            );
        }
        self.crew_run_fields = Some(fields);
    }

    /// The `crew-run` shots, posed once the control can stand, as presses
    /// would leave them (a shot has no pointer): the menu open, its list of
    /// harnesses open beside it, and the popover after Codex is picked.
    #[cfg(debug_assertions)]
    fn shot_crew_run(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Ok(state) = std::env::var("FOOTPLATE_SHOT") else {
            return;
        };
        let posed = self.crew_run.is_some() || self.run_menu_open();
        if posed || self.run_shown().is_none() {
            return;
        }
        match state.as_str() {
            "crew-run-menu" => self.toggle_run_menu(true, cx),
            "crew-run-harness" => {
                self.toggle_run_menu(true, cx);
                pose_keys(&["down", "down", "down", "enter"], window);
            }
            "crew-run-models" => {
                self.toggle_run_menu(true, cx);
                pose_keys(&["down", "down", "enter"], window);
            }
            "crew-run-efforts" => {
                let model = "gpt-5.5-codex".to_string();
                self.open_crew_run("yardmaster", RunPick::Model, model, window, cx);
                pose_keys(&["tab", "tab", "tab", "enter"], window);
            }
            "crew-run-switch" | "crew-run-unknown" => {
                self.open_crew_run("yardmaster", RunPick::Harness, "codex".into(), window, cx)
            }
            "crew-run-other" => {
                self.open_crew_run("yardmaster", RunPick::Model, OTHER_MODEL.into(), window, cx)
            }
            _ => {}
        }
    }

    /// The models of the harness picked. The member's own stands in the list
    /// of its own harness.
    fn run_models(&self, draft: &RunDraft, model: &Model) -> Models {
        let kind = (model.providers()).and_then(|all| kind_of(&draft.now.kind, all));
        let current = match draft.moves_kind() {
            true => "",
            false => &draft.read.model,
        };
        models_for(model, kind, &draft.place(), current, &Utc::now())
    }

    /// What a Select of the popover lists, and the value that stands picked:
    /// one no row has where nothing is.
    pub(crate) fn run_choices(&self, pick: RunPick) -> Option<(RunPick, Vec<Choice>, String)> {
        const NOTHING: &str = "\u{0}";
        let draft = self.crew_run.as_ref()?;
        let model = self.model.as_ref()?;
        let providers = model.providers()?;
        let kind = kind_of(&draft.now.kind, providers);
        let choice = |value: &str, words: String| {
            let selector = format!("{} pick {}", pick.field(), row_name(value));
            Choice::new(value, words, selector)
        };
        let offered = |offers: Vec<Offer>| -> Vec<Choice> {
            (offers.into_iter())
                .map(|offer| {
                    let row = choice(&offer.value, offer.words);
                    match offer.note {
                        Some(note) => row.whole_note(note),
                        None => row,
                    }
                })
                .collect()
        };
        let (choices, chosen) = match pick {
            RunPick::Harness => (
                (harnesses(providers, &draft.read.kind).into_iter())
                    .map(|kind| {
                        let row = choice(&kind.kind, label(kind).to_string());
                        match kind.signed_in.is_empty() {
                            true => row.note(NOT_SIGNED_IN),
                            false => row,
                        }
                    })
                    .collect(),
                draft.now.kind.clone(),
            ),
            RunPick::Model => (
                offered(models_shown(
                    self.run_models(draft, model).rows,
                    &draft.now.model,
                )),
                draft.now.model.clone(),
            ),
            RunPick::Effort => (
                offered(draft.efforts(model, kind)),
                draft.now.effort.clone(),
            ),
            RunPick::Preset => (
                (kind.map_or(&[][..], |kind| &kind.presets).iter())
                    .map(|preset| choice(&preset.label, preset.label.clone()))
                    .collect(),
                draft.preset.clone().unwrap_or_else(|| NOTHING.to_string()),
            ),
            RunPick::Provider => (
                (providers.providers.iter())
                    .map(|known| choice(&known.name, provider_words(&known.name, providers)))
                    .chain([choice("", NOT_KNOWN.to_string())])
                    .collect(),
                draft
                    .provider
                    .clone()
                    .unwrap_or_else(|| NOTHING.to_string()),
            ),
        };
        Some((pick, choices, chosen))
    }

    /// The control, beside the line's one button: the model and, fainter,
    /// the effort, as quiet words that open the menu, with the line of a
    /// switch that stands before them. The name gives way in a narrow pane,
    /// and the button beside it never moves.
    pub(crate) fn run_control(
        &self,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let member = self.run_shown()?;
        let model = self.model.as_ref()?;
        let (name, effort) = control_words(member, model.providers()?);
        let key = menu_key(&member.name);
        let open = self.crew_run.is_some() || self.run_menu_open();
        let button = Button::new(RUN)
            .debug_selector(|| RUN.to_string())
            .ghost()
            .small()
            .tab_stop(false)
            .selected(open)
            .min_w_0()
            .flex_shrink(1.)
            .tooltip(format!("What {} runs on ({})", member.name, run_key()))
            .child(
                div()
                    .debug_selector(|| "crew run model".to_string())
                    .min_w_0()
                    .truncate()
                    .text_color(palette.text)
                    .child(text_measured("crew run model", name)),
            )
            .when(!effort.is_empty(), |el| {
                el.child(
                    div()
                        .debug_selector(|| "crew run effort".to_string())
                        .flex_none()
                        .text_color(palette.faint)
                        .child(text_measured("crew run effort", effort)),
                )
            })
            .on_click(cx.listener(|this, _, _, cx| this.toggle_run_menu(false, cx)));
        let hung = match self.crew_run.as_ref() {
            Some(draft) => self.run_panel(draft, palette, cx),
            None => self.open_menu_for(&key).map(|menu| {
                let at = self.panel_spots.spot(RUN);
                menu_frame_through(format!("{RUN} list"), menu, at, cx)
            }),
        };
        let waits = model.crew_waits(&member.name).map(|idle| {
            div()
                .debug_selector(|| "crew run waits".to_string())
                .min_w_0()
                .truncate()
                .text_sm()
                .text_color(palette.faint)
                .child(text_measured(
                    "crew run waits",
                    waiting_words(&member.name, idle),
                ))
        });
        Some(
            div()
                .min_w_0()
                .flex()
                .items_center()
                .gap_2()
                .children(waits)
                .child(
                    kit_hang(
                        div().relative().min_w_0().flex(),
                        RUN.to_string(),
                        &self.panel_spots,
                        hung,
                    )
                    .child(button),
                )
                .into_any_element(),
        )
    }

    /// The popover: the Selects, what will really run, what Switch does in
    /// words, and Cancel and Switch. Its body scrolls where the window is
    /// too low for it, and its foot stands. None until its Selects are made,
    /// at the start of the frame.
    fn run_panel(&self, draft: &RunDraft, palette: Palette, cx: &mut Context<Self>) -> Option<Div> {
        let fields = self.crew_run_fields.as_ref()?;
        let model = self.model.as_ref()?;
        let providers = model.providers()?;
        let models_line = self.run_models(draft, model).line;
        let mono = select::mono(cx);
        let line = |label: &'static str, control: Div| {
            div()
                .flex()
                .items_baseline()
                .gap_2p5()
                .child(
                    div()
                        .flex_none()
                        .w(rems(LABEL))
                        .whitespace_nowrap()
                        .text_size(rems(TYPE_META))
                        .text_color(palette.faint)
                        .child(label),
                )
                .child(control.flex_1().min_w_0())
        };
        let picks = self.run_picks();
        let picker = |pick: RunPick| {
            if pick == RunPick::Model && draft.typing.is_some() {
                let field = div()
                    .debug_selector(|| "crew switch model typed".to_string())
                    .child(kit_input(&fields.model));
                return line(pick.label(), field);
            }
            let selector = pick.field();
            line(
                pick.label(),
                div()
                    .debug_selector(move || selector.to_string())
                    .text_size(rems(TYPE_LABEL))
                    .text_color(palette.text)
                    .child(kit_select(fields.picker(pick)).placeholder(pick.asks())),
            )
        };
        let kind = kind_of(&draft.now.kind, providers);
        let may = (draft.preset.as_ref())
            .and_then(|label| kind?.presets.iter().find(|preset| preset.label == *label))
            .map(|preset| preset.description.clone())
            .filter(|words| !words.is_empty() && picks.contains(&RunPick::Preset));
        // The provider's Select stands in the place of its line.
        let asks = picks.contains(&RunPick::Provider);
        let mut rows: Vec<AnyElement> = Vec::new();
        for row in (draft.plan.as_ref())
            .map(|(_, plan)| run_rows(plan, providers))
            .unwrap_or_default()
        {
            if asks && row.key == "provider" {
                rows.push(picker(RunPick::Provider).into_any_element());
                continue;
            }
            let selector = format!("{PART} runs {}", row.key);
            let caption = format!("{selector} caption");
            let was = row.was.map(|was| {
                div().text_color(palette.faint).child(text_measured(
                    &format!("{selector} was"),
                    format!("was {was}"),
                ))
            });
            rows.push(
                // A value of several lines has its caption beside the first.
                div()
                    .debug_selector({
                        let selector = selector.clone();
                        move || selector.clone()
                    })
                    .flex()
                    .items_start()
                    .gap_2p5()
                    .child(
                        div()
                            .debug_selector(move || caption.clone())
                            .flex_none()
                            .w(rems(LABEL))
                            .whitespace_nowrap()
                            .text_size(rems(TYPE_META))
                            .text_color(palette.faint)
                            .child(row.label),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(rems(TYPE_CODE))
                            .text_color(palette.text)
                            .when_some(mono.clone(), |el, mono| el.font_family(mono))
                            .child(text_measured(&selector, row.words))
                            .children(was),
                    )
                    .into_any_element(),
            );
        }
        // A provider picked stays in view while its plan is asked.
        if asks && draft.plan.is_none() {
            rows.push(picker(RunPick::Provider).into_any_element());
        }
        let sign_in =
            (kind.filter(|kind| draft.moves_kind() && kind.signed_in.is_empty())).map(label);
        let fallback = draft.moves_kind()
            && (draft.plan.as_ref()).is_some_and(|(_, plan)| {
                !plan.was.fallback_model.is_empty() && plan.is.fallback_model.is_empty()
            });
        let body = div()
            .id("crew switch body")
            .max_h(self.crew_run_room)
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_2p5()
            .children(
                (picks.iter())
                    .filter(|pick| **pick != RunPick::Provider)
                    .flat_map(|pick| {
                        // The kit's Select draws no line under its list.
                        let under = models_line.clone().filter(|_| *pick == RunPick::Model);
                        [
                            Some(picker(*pick)),
                            under.map(|words| {
                                line("", list_line("crew switch models line", words, palette))
                            }),
                        ]
                    })
                    .flatten(),
            )
            .children(may.map(|words| {
                line(
                    "",
                    div()
                        .debug_selector(|| "crew switch may".to_string())
                        .text_size(rems(TYPE_BODY))
                        .child(text_measured("crew switch may", words)),
                )
            }))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .pt_2()
                    .border_t_1()
                    .border_color(palette.line)
                    // What stood before is not what the picks would run.
                    .when(draft.planning, |el| el.opacity(0.5))
                    .children(rows),
            )
            .child(
                div()
                    .debug_selector(|| "crew switch words".to_string())
                    .text_size(rems(TYPE_BODY))
                    .text_color(palette.text)
                    .child(text_measured(
                        "crew switch words",
                        switch_words(&draft.crew, fallback, sign_in),
                    )),
            );
        let panel = edit_shell(
            EditShell {
                selector: PART.to_string(),
                part: PART,
                act: "Switch",
                wide: WIDE,
                changes: Vec::new(),
                weight: None,
                said: draft.said.clone(),
                can_save: draft.ready().is_some(),
                sending: draft.sending,
                save: |this, cx| this.switch_crew_run(cx),
                cancel: |this, window, cx| this.shut_crew_run(window, cx),
            },
            div().child(body),
            palette,
            cx,
        );
        Some(
            panel
                .key_context(CREW_RUN_CONTEXT)
                .track_focus(&draft.focus)
                .font_weight(FontWeight::NORMAL)
                .on_action(
                    cx.listener(|this, _: &super::RunSwitch, _, cx| this.switch_crew_run(cx)),
                )
                .on_action(cx.listener(|this, _: &super::RunNext, window, cx| {
                    this.step_crew_run(false, window, cx)
                }))
                .on_action(cx.listener(|this, _: &super::RunPrevious, window, cx| {
                    this.step_crew_run(true, window, cx)
                })),
        )
    }
}

impl RunDraft {
    /// Chooses the new kind's preset that is alike today's, where one is.
    fn alike(&mut self, providers: &Providers) {
        self.preset = (self.today.as_ref())
            .zip(kind_of(&self.now.kind, providers))
            .and_then(|(today, to)| preset_alike(today, kind_of(&today.kind, providers), to));
    }
}

/// One `PutCrewSettings`: the plan of `edit`, or with `expect` its save.
fn send_run(
    client: &crate::api::Client,
    crew: &str,
    edit: &RunEdit,
    expect: Option<&serde_json::Value>,
    me: &str,
) -> Result<CrewChange, crate::api::Error> {
    let set: Vec<(&str, &str)> = (edit.set.iter())
        .map(|(key, value)| (*key, value.as_str()))
        .collect();
    client.put_crew_settings(
        crew,
        &set,
        &edit.unset,
        edit.preset.as_deref(),
        expect,
        me,
        expect.is_some() && edit.weighed(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn providers() -> Providers {
        serde_json::from_value(json!({"kinds": [
            {"kind": "claude", "label": "Claude Code", "installed": true, "signed_in": "jo",
             "crew": [{"name": "yardmaster"}], "models": ["fable", "opus"],
             "efforts": ["low", "high"],
             "presets": [{"label": "asks first", "strong": false},
                         {"label": "never asks", "strong": true}]},
            {"kind": "codex", "label": "Codex", "installed": true, "signed_in": "",
             "models": [], "offers": ["gpt-5.5"], "efforts": [],
             "presets": [{"label": "read only", "strong": false},
                         {"label": "full access", "strong": true},
                         {"label": "danger", "strong": true}]},
            {"kind": "grok", "label": "Grok", "installed": false, "efforts": []}],
            "providers": [{"name": "claude", "label": "Anthropic"}]}))
        .unwrap()
    }

    fn run(kind: &str, model: &str, effort: &str) -> RunSettings {
        RunSettings {
            kind: kind.into(),
            model: model.into(),
            effort: effort.into(),
        }
    }

    fn member(kind: &str, model: &str, effort: &str) -> CrewMember {
        CrewMember {
            name: "yardmaster".into(),
            kind: kind.into(),
            model: model.into(),
            effort: effort.into(),
            ..CrewMember::default()
        }
    }

    /// opencode as a yard that keeps lists answers it: one list for the
    /// yardmaster, over two providers, and another for the shaper.
    fn listing() -> Providers {
        serde_json::from_value(json!({"kinds": [
            {"kind": "opencode", "label": "opencode", "installed": true, "signed_in": "jo",
             "crew": [{"name": "yardmaster", "model": "gone/old", "effort": "max",
                       "unlisted": ["model"]},
                      {"name": "shaper", "model": "zai/glm-5"}],
             "models": [], "models_unknown": "not asked", "offers": ["file/one"],
             "efforts": ["low", "high"],
             "lists": [
                {"new": true, "crew": ["yardmaster"], "read_at": "2026-10-08T11:56:00Z",
                 "rows": [
                    {"id": "openai/gpt-5.5", "label": "GPT-5.5", "provider": "OpenAI",
                     "efforts": ["low", "medium", "high"], "effort": "medium"},
                    {"id": "anthropic/opus", "label": "Opus", "provider": "Anthropic"},
                    {"id": "openai/gpt-5.5-pro", "provider": "OpenAI",
                     "efforts": ["high"], "effort": "high"}]},
                {"crew": ["shaper"], "read_at": "2026-10-08T10:00:00Z", "unknown": "timed out",
                 "rows": [{"id": "zai/glm-5"}]},
                {"crew": ["signalman"], "unknown": "not signed in"}]}]}))
        .unwrap()
    }

    #[test]
    fn a_member_is_offered_the_rows_of_its_own_list() {
        let model = model_of(listing());
        let kind = Some(&model.providers().unwrap().kinds[0]);
        let models = |name: &str, current: &str| {
            let models = models_for(&model, kind, &crew(name), current, &noon());
            let rows: Vec<(String, String, String)> = (models.rows.into_iter())
                .map(|row| (row.value, row.words, row.note.unwrap_or_default()))
                .collect();
            (rows, models.line.unwrap_or_default())
        };
        let row = |value: &str, words: &str, note: &str| {
            (value.to_string(), words.to_string(), note.to_string())
        };
        // One provider's stand together, in the yard's order, each by its
        // label or, where it has none, its id. The model in use stays, and
        // says that the list lacks it.
        assert_eq!(
            models("yardmaster", "gone/old"),
            (
                vec![
                    row("", HARNESS_DEFAULT, ""),
                    row("gone/old", "gone/old", "not in the list"),
                    row("openai/gpt-5.5", "GPT-5.5", "OpenAI"),
                    row("openai/gpt-5.5-pro", "openai/gpt-5.5-pro", "OpenAI"),
                    row("anthropic/opus", "Opus", "Anthropic"),
                ],
                "list read 4m ago".to_string()
            )
        );
        // Only the model the yard spoke of is marked.
        assert_eq!(
            models("yardmaster", "other").0[1],
            row("other", "other", "")
        );
        // The other member's list is another, of an earlier read.
        assert_eq!(
            models("shaper", "zai/glm-5"),
            (
                vec![
                    row("", HARNESS_DEFAULT, ""),
                    row("zai/glm-5", "zai/glm-5", "")
                ],
                "list read 2h ago \u{b7} the last read failed: timed out".to_string()
            )
        );
        // One with no rows says why, over what the harness file offers.
        let file = vec![
            row("", HARNESS_DEFAULT, ""),
            row("file/one", "file/one", ""),
        ];
        assert_eq!(
            models("signalman", ""),
            (file, "not listed: not signed in".to_string())
        );
        // No list names this one: it is being read, and none is shown.
        assert_eq!(
            models("newcomer", ""),
            (vec![row("", HARNESS_DEFAULT, "")], READING.to_string())
        );
    }

    #[test]
    fn every_list_ends_with_the_entry_for_a_model_it_does_not_name() {
        let listing = model_of(listing());
        let mut older = model_of(Providers::default());
        older.providers_read(2, providers());
        let shown = |model: &Model, kind: Option<&str>, name: &str, picked: &str| {
            let kind = kind.and_then(|kind| kind_of(kind, model.providers()?));
            let rows = models_for(model, kind, &crew(name), "", &noon()).rows;
            values(&models_shown(rows, picked)).join(" ")
        };
        let opencode = Some("opencode");
        // A list that was read, one that is empty, one being read, none known
        // yet and an older yard's.
        let read = "openai/gpt-5.5 openai/gpt-5.5-pro anthropic/opus";
        for (model, kind, name, rows) in [
            (&listing, opencode, "yardmaster", format!(" {read}")),
            (&listing, opencode, "signalman", " file/one".to_string()),
            (&listing, opencode, "newcomer", String::new()),
            (&listing, None, "yardmaster", String::new()),
            (
                &older,
                Some("claude"),
                "yardmaster",
                " fable opus".to_string(),
            ),
        ] {
            let shows = |picked: &str| shown(model, kind, name, picked);
            assert_eq!(shows(""), format!("{rows} {OTHER_MODEL}"), "{name}");
            // One typed stands after the default, once.
            let typed = format!(" acme/new{rows} {OTHER_MODEL}");
            assert_eq!(shows("acme/new"), typed, "{name}");
        }
        let named = shown(&listing, opencode, "yardmaster", "anthropic/opus");
        assert_eq!(named, format!(" {read} {OTHER_MODEL}"));
        // The yard has not said that the list lacks it.
        assert_eq!(models_shown(vec![Offer::of("")], "acme/new")[1].note, None);
    }

    #[test]
    fn the_efforts_are_the_models_own() {
        let model = model_of(listing());
        let kind = Some(&model.providers().unwrap().kinds[0]);
        let place = crew("yardmaster");
        let efforts = |chosen: &str, current: &str| -> Vec<(String, String)> {
            (efforts_for(&model, kind, &place, chosen, current).into_iter())
                .map(|offer| (offer.value, offer.note.unwrap_or_default()))
                .collect()
        };
        let row = |value: &str, note: &str| (value.to_string(), note.to_string());
        assert_eq!(
            efforts("openai/gpt-5.5", ""),
            vec![
                row("", ""),
                row("low", ""),
                row("medium", "the model's own"),
                row("high", ""),
            ]
        );
        // A model that names none takes the kind's.
        assert_eq!(
            efforts("anthropic/opus", ""),
            vec![row("", ""), row("low", ""), row("high", "")]
        );
        // One level that is its own is no choice, unless another is set.
        assert!(efforts("openai/gpt-5.5-pro", "").is_empty());
        assert!(efforts("openai/gpt-5.5-pro", "high").is_empty());
        assert_eq!(
            efforts("openai/gpt-5.5-pro", "low"),
            vec![row("", ""), row("low", ""), row("high", "the model's own")]
        );

        let keeps = |chosen: &str, effort: &str| keeps_effort(&model, kind, &place, chosen, effort);
        assert!(keeps("openai/gpt-5.5", "medium") && keeps("anthropic/opus", "low"));
        assert!(!keeps("anthropic/opus", "medium") && !keeps("openai/gpt-5.5-pro", "low"));
        assert!(keeps("openai/gpt-5.5-pro", ""));
        // An older yard says nothing of what one model takes.
        let older = providers();
        let claude = kind_of("claude", &older);
        assert!(keeps_effort(&model, claude, &place, "opus", "max"));
    }

    #[test]
    fn an_edit_carries_what_changed_and_a_new_harness_its_permissions() {
        let read = run("claude", "opus", "high");
        assert!(run_edit(&read, &read, None, None).is_empty());
        let effort = run_edit(&read, &run("claude", "opus", "low"), None, None);
        assert_eq!(effort.set, vec![("effort", "low".to_string())]);
        assert!(!effort.weighed());
        let both = run_edit(&read, &run("claude", "fable", ""), None, None);
        assert_eq!(both.set, vec![("model", "fable".to_string())]);
        assert_eq!(both.unset, vec!["effort"]);
        assert!(both.weighed());
        // The old kind's model and effort go with it, so neither is unset.
        let moved = run_edit(&read, &run("codex", "", ""), Some("full access"), Some(""));
        assert_eq!(moved.set, vec![("kind", "codex".to_string())]);
        assert!(moved.unset.is_empty() && moved.weighed());
        assert_eq!(moved.preset.as_deref(), Some("full access"));
        // A provider picked goes along, and a preset with a kind alone.
        let burns = run_edit(&read, &read, Some("full access"), Some("claude"));
        assert_eq!(burns.set, vec![("provider", "claude".to_string())]);
        assert_eq!(burns.preset, None);
        assert!(burns.weighed());
    }

    #[test]
    fn the_control_says_the_model_or_the_harness_and_the_effort() {
        let providers = providers();
        let words = |member| control_words(&member, &providers);
        let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(
            words(member("claude", "opus", "high")),
            pair("opus", "high")
        );
        assert_eq!(words(member("claude", "opus", "")), pair("opus", ""));
        assert_eq!(words(member("codex", "", "")), pair("Codex", ""));
        // A record that names no kind runs the one that lists it.
        assert_eq!(words(member("", "", "")), pair("Claude Code", ""));
        // A kind the yard told nothing of is its own word.
        assert_eq!(words(member("odd", "", "")), pair("odd", ""));
    }

    /// The operator's model once the yard has answered `providers`.
    fn model_of(providers: Providers) -> Model {
        let state = crate::model::State {
            me: "jo".into(),
            operator: "jo".into(),
            ..Default::default()
        };
        let (mut model, _) = Model::new(state, crate::model::Mode::Chat, None);
        model.ask_providers();
        model.providers_kept(1, Ok(providers));
        model
    }

    fn noon() -> DateTime<Utc> {
        "2026-10-08T12:00:00Z".parse().unwrap()
    }

    fn crew(name: &str) -> ListFor {
        ListFor::Crew(name.into())
    }

    /// The values a list offers, for a yard that has no more of them.
    fn values(offers: &[Offer]) -> Vec<&str> {
        offers.iter().map(|offer| offer.value.as_str()).collect()
    }

    #[test]
    fn the_lists_offer_what_the_kind_takes_and_the_harness_default() {
        let providers = providers();
        let mut model = model_of(Providers::default());
        model.providers_read(2, providers.clone());
        let place = crew("yardmaster");
        let models = |kind: &str, current: &str| {
            let kind = kind_of(kind, &providers);
            let models = models_for(&model, kind, &place, current, &noon());
            // An older yard's rows are ids alone, with no line under them.
            assert_eq!(models.line, None);
            assert!(models.rows.iter().all(|offer| offer.note.is_none()));
            let ids = models.rows.iter().map(|offer| offer.value.clone());
            ids.collect::<Vec<_>>()
        };
        let efforts = |kind: &str, current: &str| {
            let kind = kind_of(kind, &providers);
            efforts_for(&model, kind, &place, "opus", current)
        };
        assert_eq!(models("claude", "opus"), vec!["", "fable", "opus"]);
        // One that lists none offers its harness file's.
        assert_eq!(models("codex", ""), vec!["", "gpt-5.5"]);
        assert_eq!(values(&efforts("claude", "")), vec!["", "low", "high"]);
        assert!(efforts("codex", "").is_empty());
        let kinds = |current| -> Vec<&str> {
            (harnesses(&providers, current).iter())
                .map(|kind| kind.kind.as_str())
                .collect()
        };
        assert_eq!(kinds("claude"), vec!["claude", "codex"]);
        assert_eq!(kinds("grok"), vec!["claude", "codex", "grok"]);
    }

    #[test]
    fn the_first_preset_as_strong_as_todays_is_chosen_and_none_where_none_is() {
        let providers = providers();
        let claude = kind_of("claude", &providers);
        let codex = kind_of("codex", &providers).unwrap();
        let today = |preset: &str| CrewRuns {
            kind: "claude".into(),
            preset: preset.into(),
            ..CrewRuns::default()
        };
        let alike = |preset| preset_alike(&today(preset), claude, codex);
        assert_eq!(alike("never asks").as_deref(), Some("full access"));
        assert_eq!(alike("asks first").as_deref(), Some("read only"));
        assert_eq!(alike(""), None);
        let mut weak = codex.clone();
        weak.presets.truncate(1);
        assert_eq!(preset_alike(&today("never asks"), claude, &weak), None);
    }

    #[test]
    fn the_plan_says_the_flags_the_provider_and_each_login() {
        let login = |user: &str, way: &str, account: &str| CrewLogin {
            user: user.into(),
            way: way.into(),
            account: account.into(),
        };
        let was = CrewRuns {
            preset: "never asks".into(),
            args: vec!["--skip".into()],
            provider: "claude".into(),
            logins: vec![
                login("", "program", "jo@yard"),
                login("sam", "env_file", ""),
            ],
            ..CrewRuns::default()
        };
        let is = CrewRuns {
            preset: String::new(),
            args: vec!["-c".into(), "a b".into()],
            provider: String::new(),
            logins: vec![login("", "program", ""), login("sam", "env_file", "")],
            ..CrewRuns::default()
        };
        let plan = CrewChange {
            was,
            is,
            ..CrewChange::default()
        };
        let rows: Vec<_> = run_rows(&plan, &providers())
            .into_iter()
            .map(|row| (row.key, row.words, row.was))
            .collect();
        let row = |key: &str, words: &str, was: Option<&str>| {
            (key.to_string(), words.to_string(), was.map(str::to_string))
        };
        assert_eq!(
            rows,
            vec![
                row(
                    "permissions",
                    "own flags: -c 'a b'",
                    Some("never asks: --skip")
                ),
                row("provider", "not known", Some("Anthropic")),
                row(
                    "login",
                    "line session: the harness's own login, account not known",
                    Some("the harness's own login, jo@yard")
                ),
                row(
                    "login sam",
                    "session with sam: its own env file, account not known",
                    None
                ),
            ]
        );
        assert_eq!(
            permission_words(&CrewRuns::default()),
            "own flags: no flags"
        );
    }

    #[test]
    fn the_words_say_the_handoff_the_fallback_and_the_sign_in() {
        assert_eq!(
            switch_words("yardmaster", false, None),
            "yardmaster writes a handoff first, then starts again on this. yardmaster switches \
             when it is next idle. The handoff takes less than a minute."
        );
        let all = switch_words("yardmaster", true, Some("Codex"));
        assert!(all.ends_with(
            "Its fallback model is removed. The yard will ask you to sign in to Codex."
        ));
    }
}
