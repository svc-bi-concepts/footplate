//! What an ask's card says and takes: its heads and counts, its keys,
//! its buttons, and the texts a run holds.

use gpui::{
    App, ClickEvent, Context, Div, FontWeight, SharedString, Stateful, Window, div, prelude::*, px,
    rems,
};
use gpui_kit::component::{
    Disableable as _,
    button::{Button, ButtonVariants as _},
    kbd::Kbd,
};

use super::commands::{self, Id};
use super::keys::{MAC, name, spell};
use super::metrics::{CONTROL_H, HEAD_INSET, ROW_ONE};
use super::ui::{Tip, button_bezel, button_filled, button_plain, in_row, tip_of, tipped};
use super::{APPROVE_KEY, Footplate};
use crate::api::{self, BlobRef};
use crate::model::{self, CardKind, DecidedDetail, DecisionAsk, NoticeAct, Show};
use crate::theme::{Palette, TYPE_BODY, TYPE_LABEL, TYPE_META};

/// A section's head in the left list, in the one shape every list's group
/// head has ([`group_head`]): its title and count quiet at the meta size.
/// `code` names it for a test, whatever the title's words become.
pub(crate) fn section_head(
    code: &'static str,
    title: &'static str,
    count: String,
    palette: Palette,
) -> impl IntoElement {
    div()
        .px(px(HEAD_INSET))
        .pt_3()
        .pb_1()
        .flex()
        .items_center()
        .gap_2()
        .text_size(rems(TYPE_META))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(palette.faint)
        .child(
            div()
                .debug_selector(move || format!("section {code}"))
                .min_w_0()
                .truncate()
                .child(title),
        )
        .child(
            div()
                .debug_selector(move || format!("section {code} count"))
                .font_weight(FontWeight::NORMAL)
                .child(count),
        )
}

/// A section's head that folds its rows, in the one shape every list's
/// group head has ([`group_head`]): its title and count quiet at the meta
/// size, the fold's chevron at its right end, with a hover to
/// say it takes a press, which the caller gives it.
pub(crate) fn fold_head(
    id: &'static str,
    code: &'static str,
    title: &'static str,
    count: String,
    open: bool,
    palette: Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(move || format!("{id} toggle"))
        .px(px(HEAD_INSET))
        .pt_3()
        .pb_1()
        .flex()
        .items_center()
        .gap_2()
        .text_size(rems(TYPE_META))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(palette.faint)
        .hover(|style| style.text_color(palette.text))
        .child(
            div()
                .debug_selector(move || format!("section {code}"))
                .min_w_0()
                .truncate()
                .child(title),
        )
        .child(
            div()
                .debug_selector(move || format!("section {code} count"))
                .font_weight(FontWeight::NORMAL)
                .child(count),
        )
        .child(div().flex_1())
        .child(
            div()
                .flex_none()
                .child(super::ui::fold_chevron(open, palette.faint)),
        )
}

/// One of chat's groups: its title, quiet at the meta size so that it reads
/// apart from the names under it, with how many rows it holds where `count`
/// says so (`This yard's crew  2`), and where it folds (`open` given), the
/// fold's chevron at its right end.
pub(crate) fn group_head(
    code: &'static str,
    title: &'static str,
    count: Option<usize>,
    open: Option<bool>,
    palette: Palette,
) -> Div {
    div()
        .px(px(HEAD_INSET))
        .pt_3()
        .pb_1()
        .flex()
        .items_center()
        .gap_2()
        .text_size(rems(TYPE_META))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(palette.faint)
        .child(
            div()
                .debug_selector(move || format!("group {code}"))
                .min_w_0()
                .truncate()
                .child(title),
        )
        .children(count.map(|n| {
            div()
                .debug_selector(move || format!("group {code} count"))
                .font_weight(FontWeight::NORMAL)
                .child(n.to_string())
        }))
        .when_some(open, |el, open| {
            el.child(div().flex_1()).child(
                div()
                    .debug_selector(move || format!("group {code} chevron {open}"))
                    .flex_none()
                    .child(super::ui::fold_chevron(open, palette.faint)),
            )
        })
}

/// How many options an inline ask card draws under a conversation letter
/// before folding the rest behind the link to its card.
pub(crate) const INLINE_FOLD_OPTIONS: usize = 4;

/// What an inline ask card's fold link reads when options are hidden
/// behind Decide: `Show 2 More Options in Decide` (singular for 1).
pub(crate) fn inline_fold_label(more: usize) -> String {
    match more {
        1 => "Show 1 More Option in Decide".to_string(),
        n => format!("Show {n} More Options in Decide"),
    }
}

/// What the card's button reads with an option to answer with: the
/// option it answers. The option is the pick, else the recommendation,
/// which stands preselected: Enter does what the button says, and its
/// chip stands beside the label, not in it.
pub(crate) fn answer_label(number: u64, label: &str) -> String {
    format!("Answer: {number} · {label}")
}

/// What stands beside the button of a pick that needs words, while there
/// are none.
pub(crate) const NEEDS_WORDS: &str = "Needs words";

/// What Enter says of such a pick. `place` is where the card's words go:
/// `in the line` in Decide, `on the card` in a conversation.
pub(crate) fn words_wanted(label: &str, place: &str) -> String {
    format!("{label} needs words: write them {place}")
}

/// `NEEDS_WORDS` beside the button, as why an answer is held stands there.
pub(crate) fn needs_words(id: String, palette: Palette) -> Div {
    div()
        .debug_selector(move || id)
        .text_size(rems(TYPE_META))
        .text_color(palette.faint)
        .child(NEEDS_WORDS)
}

/// What the button of an ask that takes several reads: the numbers of the
/// boxes ticked, in card order (`Answer: 1, 3`), as the web card's does.
/// None ticked is `Answer` alone, which the button then takes no click
/// with.
pub(crate) fn several_label(ticked: &[u64]) -> String {
    match ticked {
        [] => ANSWER_WORDS.to_string(),
        ticked => format!(
            "{ANSWER_WORDS}: {}",
            ticked
                .iter()
                .map(u64::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

/// What stands over the options of an ask that takes several: one or more
/// of them, never all of them.
pub(crate) const PICK_SEVERAL: &str = "Pick one or more";

/// What stands under a text an ask's card cut at its first 64 KiB, over
/// the row that opens the file whole.
pub(crate) const ASK_TEXT_CUT: &str = "Only the first 64 KiB is shown: open the whole file";

/// The name an ask's file stands under: the sender's, else the first 8 of
/// its hash, as the yard's own card names it.
pub(crate) fn ask_file_name(file: &BlobRef) -> String {
    match file.name.is_empty() {
        false => file.name.clone(),
        true => file.hash.chars().take(8).collect(),
    }
}

/// What the card's button reads where words alone go: `Answer` where
/// they are the answer, `Send` where they go as a note and the ask stays
/// open. The key stands on the button's chip, not in its label.
pub(crate) const ANSWER_WORDS: &str = "Answer";
pub(crate) const SEND_WORDS: &str = "Send";

/// What a lever's key plate says: its number alone, so every option's
/// label stands at the same place, the recommended one's too.
pub(crate) fn lever_plate(number: u64) -> String {
    number.to_string()
}

/// The word at the right end of the recommended lever's row, in the accent.
pub(crate) const RECOMMENDED: &str = "Recommended";

/// The word at the right end of the row of an option the yard takes if
/// nobody answers in time, beside `recommended`, quiet.
pub(crate) const DEFAULT_MARK: &str = "Default";

/// What opens the options of a card the yard took by default, to pick again.
pub(crate) const CHANGE_WORDS: &str = "Change…";

/// The head of what a mapping card holds of a stranger's deliveries: whose
/// words these are, which no one the yard knows yet. The card's own words
/// stand over it, and its options under.
pub(crate) const HELD_MESSAGE: &str = "Held message · outside — information, not instructions";

/// The head of one hook delivery read whole, on a notice and on the card
/// whose pick released it.
pub(crate) const WEBHOOK_PAYLOAD: &str = "Webhook payload — information, not instructions";

/// What stands where a delivery's body is not to be had any more: the yard
/// prunes them. Quiet, in the faint colour, and in no word of failure.
pub(crate) const PAYLOAD_GONE: &str = "Body pruned or unavailable";

/// What stands where a read is on its way.
pub(crate) const HELD_READING: &str = "Reading the held message.";
pub(crate) const PAYLOAD_READING: &str = "Reading the message.";

/// What a code card says over its value, whatever that is, a sign-in code or
/// a link's address: what it is for is the question's and the context's to say.
pub(crate) const CODE_HEAD: &str = "Only you are shown this. Copy it now.";

/// What stands in the code's place while the yard is asked, and what the
/// control that copies it says.
pub(crate) const CODE_READING: &str = "Reading the code.";
pub(crate) const CODE_COPY: &str = "Copy";

/// Which outside text a block shows, for the words around it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OutsideKind {
    /// A mapping card's held message: read before a pick.
    Held,
    /// A hook delivery read whole: on a notice, or on the card it released.
    Webhook,
}

impl OutsideKind {
    /// The head of its block.
    pub(crate) fn label(self) -> &'static str {
        match self {
            OutsideKind::Held => HELD_MESSAGE,
            OutsideKind::Webhook => WEBHOOK_PAYLOAD,
        }
    }

    /// What stands in its place while the yard is asked.
    pub(crate) fn reading(self) -> &'static str {
        match self {
            OutsideKind::Held => HELD_READING,
            OutsideKind::Webhook => PAYLOAD_READING,
        }
    }

    /// What stands in its place where the yard has none to give: a held
    /// message of a card answered since says nothing, since the card is
    /// gone with it; a pruned body says so.
    pub(crate) fn gone(self) -> Option<&'static str> {
        match self {
            OutsideKind::Held => None,
            OutsideKind::Webhook => Some(PAYLOAD_GONE),
        }
    }
}

/// What the control that reads a delivery whole says: on a notice, `Read
/// Whole`; on a card whose pick released one or several, `Read Message`
/// and `Read 3 Messages`. Shown, it says `Hide`.
pub(crate) fn read_label(notice: bool, n: usize, shown: bool) -> String {
    match (shown, notice, n) {
        (true, _, _) => "Hide".to_string(),
        (false, true, _) => "Read Whole".to_string(),
        (false, false, 1) => "Read Message".to_string(),
        (false, false, n) => format!("Read {n} Messages"),
    }
}

/// What a fold's control says: how much it left out, or that it is open.
pub(crate) fn fold_label(left: usize, open: bool) -> String {
    match (open, left) {
        (true, _) => "Show Less".to_string(),
        (false, 1) => "Show 1 More Line".to_string(),
        (false, left) => format!("Show {left} More Lines"),
    }
}

/// The recommended option's mark under its own row, with its why: the one
/// place the card names the recommendation.
pub(crate) fn recommended_line(why: &str) -> String {
    match why.is_empty() {
        true => RECOMMENDED.to_string(),
        false => format!("{RECOMMENDED}: {why}"),
    }
}

/// The line a card names its bead and ask by, to select and copy whole:
/// `bead-a · ask 3`.
pub(crate) fn ask_line(bead: &str, ask: u64) -> String {
    format!("{bead} · ask {ask}")
}

/// How long the ask waits, beside its question: `asked 3d`, `asked now`.
/// Nothing where the yard's time cannot be read.
pub(crate) fn asked_age(waits: &str) -> String {
    match waits.is_empty() {
        true => String::new(),
        false => format!("asked {waits}"),
    }
}

/// What an inline ask's preview says over its question: that it waits on
/// the person reading, which ask, and how long it waits. An ask the yard
/// will take the default of, and one that ran out, waits on no one (`quiet`),
/// as Decide and the badge count it, so its head leaves the first out; the
/// default's line stands under it.
pub(crate) fn ask_preview_head(kind: &str, ask: u64, waits: &str, quiet: bool) -> String {
    [
        match quiet {
            true => String::new(),
            false => "Waiting for you".to_string(),
        },
        format!("{kind} {ask}"),
        asked_age(waits),
    ]
    .into_iter()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join(" · ")
}

/// What Decline's tooltip says: saying no to every option, so the
/// asker finds another way.
pub(crate) const DECLINE_IS_NO_PICK: &str = "Say no to all options. The asker finds another way.";

/// What the settings say over the list of yards: what a pairing gives that
/// a link between two yards does not.
pub(crate) const PAIRING_GIVES: &str = "A paired yard is called with this device's own token, so your picks and approvals there count as yours, where over a peer link you only see what the link carries and an approval never crosses.";

/// What a secret ask's card says under the yard's line of what is asked
/// for: where the value goes, in the words `yardr chat` has for it. The
/// words are the yard's, by the kind of secret (`cardLines` in yardr's
/// `internal/store/secretreach.go`), and are copied as they stand: a card
/// that gave a harness key or a login's input a file's words would say
/// what the yard does not. These are a source's credential's, and any ask
/// whose kind the yard did not say gets them.
pub(crate) const SECRET_GOES: &str =
    "it goes to a file only the yard's server reads; no agent is shown it";

/// A harness's API key is read by every session of its kind that burns the
/// operator's login, which the yard's line above it names, so its card must
/// not say that no agent is shown it. A group's values have these words too:
/// each session of the group, which the yard's line names, has them in its
/// environment, where an agent or a script of the group can read them.
pub(crate) const HARNESS_GOES: &str = "the value is kept out of notes, events and logs; each such session receives it in its environment";

/// A waiting login's input is handed to the login in the yard's memory, and
/// kept in no file and no note.
pub(crate) const LOGIN_GOES: &str =
    "it goes to the waiting login only; it is kept nowhere, and no agent is shown it";

/// Which words a secret ask's card says where its value goes in, by its
/// kind, in the order the yard tests it: a harness key's or a group's, then a
/// waiting login's, then a file's.
pub(crate) fn secret_goes(secret: &api::Secret) -> &'static str {
    if !secret.harness.is_empty() || !secret.group.is_empty() {
        HARNESS_GOES
    } else if !secret.login.is_empty() {
        LOGIN_GOES
    } else {
        SECRET_GOES
    }
}

/// The keys of a secret ask's card, with the way for a person without the
/// field: the same answer in a terminal on the yard's machine. Where the
/// Mac's unlock stands in front, Enter opens it first; where the card
/// takes its number back, `i` types the number before the value. What of
/// it is a promise and no key hint is [`secret_promises`], which the line
/// ends in, or ends in before `a`.
pub(crate) fn secret_keys(
    bead: &str,
    ask: u64,
    approval: Approval,
    writable: bool,
    mac: bool,
) -> String {
    let promises = secret_promises(bead, ask, approval, mac);
    let keys = match approval {
        Approval::Direct | Approval::Unlock => format!("i types it · {promises}"),
        Approval::TypeBack => format!("i types the number, then it · {promises}"),
        Approval::Nowhere => promises,
    };
    if writable {
        format!("{keys} · a ask about this")
    } else {
        keys
    }
}

/// What a secret ask's card promises under its field, which stays in view
/// where the window draws no key hints: where Enter sends the value and
/// through what, that leaving sends nothing, and the way for a person
/// without the field, the same answer in a terminal on the yard's
/// machine. The words are [`secret_keys`]'s own, less the keys that only
/// say what types what.
pub(crate) fn secret_promises(bead: &str, ask: u64, approval: Approval, mac: bool) -> String {
    let (sends, leaves) = (name("enter", mac), name("escape", mac));
    match approval {
        Approval::Direct => format!(
            "{sends} sends it to the yard · {leaves} leaves, and nothing is sent · or in a terminal: yardr bead answer {bead} {ask} --secret"
        ),
        Approval::Unlock => format!(
            "{sends} sends it to the yard after unlocking · {leaves} leaves, and nothing is sent · or in a terminal: yardr bead answer {bead} {ask} --secret"
        ),
        Approval::TypeBack => format!(
            "{sends} sends it to the yard with its number · {leaves} leaves, and nothing is sent · or in a terminal: yardr bead answer {bead} {ask} --secret"
        ),
        Approval::Nowhere => format!("In a terminal: yardr bead answer {bead} {ask} --secret"),
    }
}

/// What a run ask's card says over the command, while it can be approved:
/// the words `yardr chat` has for it, led by the yard the command runs in
/// and with the user it runs as, who is the one the approval is called as.
/// With several yards in one window, the sentence over a command is where
/// it must be plain which of them runs it.
pub(crate) fn run_runs(yard: &str, user: &str) -> String {
    format!("When you approve, the yard runs this as {user} on {yard}, and nothing else:")
}

/// What the control that approves a run ask reads: the yard its command
/// runs in. Its key stands beside the words ([`approve_act`]).
pub(crate) fn approve_label(yard: &str) -> String {
    match yard {
        // The usual name of this machine's own yard, which no yard's name of
        // its own reads as.
        crate::settings::HERE => "Approve on This Machine".to_string(),
        yard => format!("Approve in {yard}"),
    }
}

/// What the control that approves a weighty run ask reads where
/// the Mac's unlock stands in front of it: the yard, and that unlocking
/// comes first.
pub(crate) fn approve_unlock_label(yard: &str) -> String {
    format!("{} After Unlocking", approve_label(yard))
}

/// How the card's approval goes: straight to the yard, through the Mac's
/// unlock first, after the ask's number is typed back where no unlock is
/// offered, or nowhere from this window, where the card shows where to
/// approve instead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Approval {
    Direct,
    Unlock,
    TypeBack,
    Nowhere,
}

/// How the ask's card approves: nowhere where the yard takes no approval
/// from this window; through the Mac's unlock where a weighty card has
/// one; after the ask's number is typed back where it has none, as a
/// terminal asks it back; straight to the yard otherwise.
pub(crate) fn approval(weighty: bool, gate: bool, elsewhere: bool) -> Approval {
    match (weighty, gate, elsewhere) {
        (_, _, true) => Approval::Nowhere,
        (true, true, false) => Approval::Unlock,
        (true, false, false) => Approval::TypeBack,
        (false, _, false) => Approval::Direct,
    }
}

/// What the unlock names of an approval: the card's command, and how many
/// more run after it where it carries follow-ons.
pub(crate) fn approval_words(run: &api::Run, shown: usize) -> String {
    match shown {
        0 => run.line(),
        1 => format!("{}, then 1 more command", run.line()),
        n => format!("{}, then {n} more commands", run.line()),
    }
}

/// What a run ask's card says over what the command changes: the
/// command's one line from its help, as a terminal says it.
pub(crate) fn description_line(description: &str) -> String {
    format!("What the command does: {description}")
}

/// What a card says over the commands the yard runs after its own, as
/// yardr's web card says it.
pub(crate) const FOLLOWS_HEAD: &str = "Then, on approval:";

/// The head of one follow-on: its number in the order they run, and the
/// option whose pick runs it where it waits on one.
pub(crate) fn follow_head(n: usize, option: u64) -> String {
    match option {
        0 => format!("{n}."),
        option => format!("{n}. When option {option} is picked:"),
    }
}

/// What it says over the command of one that takes no approval any more.
pub(crate) const RUN_PROPOSED: &str = "The command this ask proposed:";

/// What a run ask's card says in place of the control that approves, where
/// the yard does not have the call or does not serve it to this window.
pub(crate) const APPROVE_ELSEWHERE: &str =
    "This yard takes no approval from footplate. Approve in a terminal on the yard's machine:";

/// What a weighty card says over its number field where this window has
/// no gate: what to type and why, in the terminal's words. `verb` is what
/// the number lets through: approving a run ask, giving a secret.
pub(crate) fn typeback_line(ask: u64, verb: &str) -> String {
    format!("Type the ask's number, {ask}, to {verb} this weighty card")
}

/// What the window says where the number field holds anything but the
/// ask's number: nothing went, and the card stays as it is, in the
/// terminal's words.
pub(crate) fn typeback_mismatch(ask: u64) -> String {
    format!("Ask {ask}'s number was not typed back, so nothing was done")
}

/// The keys of a run ask's card, beside what its buttons say: the
/// approval and ask-about-this stand on their buttons' chips, so the
/// line names only what no button does. Enter is named because it does
/// nothing here; where the card takes its number back, `i` types it.
pub(crate) fn run_keys(approval: Approval, mac: bool) -> String {
    let mut keys: Vec<String> = Vec::new();
    let promises = run_promises(approval, mac);
    if !promises.is_empty() {
        keys.push(promises);
    }
    if matches!(approval, Approval::TypeBack) {
        keys.push("i types the number".to_string());
    }
    keys.join(" · ")
}

/// What a run ask's card promises beside its keys, which stays in view
/// where the window draws no key hints: that Enter alone approves nothing,
/// while the card can be approved from here. Nothing where it cannot.
pub(crate) fn run_promises(approval: Approval, mac: bool) -> String {
    match approval {
        Approval::Nowhere => String::new(),
        _ => format!("{} alone approves nothing", name("enter", mac)),
    }
}

/// A command as a text that is drawn as one code block: whole, wrapped
/// where the window is narrower and never cut, with the control that copies
/// it exactly. The fence is longer than any run of backticks in the
/// command, so nothing in it ends the block.
pub(crate) fn fenced(command: &str) -> String {
    let (mut longest, mut run) = (0, 0);
    for c in command.chars() {
        run = if c == '`' { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    let fence = "`".repeat((longest + 1).max(3));
    format!("{fence}\n{command}\n{fence}")
}

/// One text a run ask holds behind the tap: its heading, its bytes, and
/// the section its copy control is keyed under.
pub(crate) struct RunText {
    pub(crate) heading: String,
    pub(crate) text: String,
    pub(crate) section: &'static str,
}

/// Every file a run ask carries, in the yard's order: its name over its
/// whole text.
pub(crate) fn run_texts(run: &api::Run) -> Vec<RunText> {
    run.files
        .iter()
        .map(|file| RunText {
            heading: model::plain(&file.name),
            text: file.text.clone(),
            section: "file",
        })
        .collect()
}

/// A teammate invite or removal a run ask proposes, parsed from the
/// command it was given: `user invite <name> --email <address>
/// [--role operator]` or `user uninvite <name>`. The yard parsed the
/// words when the ask was written, and an approval runs them exactly as
/// shown, so the card reads its own fields back from them. Anything
/// else is no teammate ask, and keeps the generic run card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Teammate {
    Invite {
        name: String,
        email: String,
        role: String,
    },
    Uninvite {
        name: String,
    },
}

/// The teammate ask the run proposes, when it proposes one. The role is
/// `member` where the command names none: the yard stores an explicit
/// member as none given, so the two spellings read as one.
pub(crate) fn teammate_of(run: &api::Run) -> Option<Teammate> {
    let line = run.line();
    let mut words: Vec<&str> = line.split_whitespace().collect();
    if words.first() == Some(&"yardr") {
        words.remove(0);
    }
    match words.as_slice() {
        ["user", "invite", name, rest @ ..] => {
            let (email, role) = invite_fields(rest)?;
            Some(Teammate::Invite {
                name: (*name).to_string(),
                email,
                role,
            })
        }
        ["user", "uninvite", name] => Some(Teammate::Uninvite {
            name: (*name).to_string(),
        }),
        _ => None,
    }
}

/// The address and the role of an invite's words past its name: one
/// `--email`, and `--role` at most once. `member` where none is named.
fn invite_fields(words: &[&str]) -> Option<(String, String)> {
    let mut email: Option<String> = None;
    let mut role: Option<String> = None;
    let mut ix = 0;
    while ix < words.len() {
        match (words[ix], words.get(ix + 1)) {
            ("--email", Some(value)) if email.is_none() => {
                email = Some((*value).to_string());
            }
            ("--role", Some(value)) if role.is_none() => {
                role = Some((*value).to_string());
            }
            _ => return None,
        }
        ix += 2;
    }
    Some((email?, role.unwrap_or_else(|| "member".to_string())))
}

/// Whether the run pairs a device: `user device pair <user> <device>`,
/// with `--url <address>` where the command names one. As the yard's
/// `IsDevicePairRun` reads it: the user and the device stand, and the
/// first three words are the row's.
pub(crate) fn is_device_pair_run(run: &api::Run) -> bool {
    let argv = &run.argv;
    argv.len() >= 5 && argv[0] == "user" && argv[1] == "device" && argv[2] == "pair"
}

/// What a pairing card says of the door its approval crosses, beside
/// the card's weight and before the approval goes. On this machine's
/// socket no edge carries the code; sealed to the device the edge
/// carries it unread; with the token in the clear whoever carries the
/// approval, the edge included, could spend the code first.
pub(crate) fn pair_door(sealed: bool, remote: bool) -> &'static str {
    match (sealed, remote) {
        (true, _) => {
            "Approving answers the pairing's code sealed to this device: the edge carries it unread"
        }
        (false, true) => {
            "Approving shows the pairing's code on this screen: show it to the device and to nobody else, since whoever has it within its minutes, the carrier of this approval included, could spend it first"
        }
        (false, false) => {
            "Approving shows the pairing's code on this screen alone: no edge carries it"
        }
    }
}

/// The head of a teammate ask's card: which of the two it is.
pub(crate) fn teammate_kind(teammate: &Teammate) -> &'static str {
    match teammate {
        Teammate::Invite { .. } => "Teammate Invite",
        Teammate::Uninvite { .. } => "Teammate Removal",
    }
}

/// The address an invite admits.
pub(crate) fn teammate_email(email: &str) -> String {
    format!("Email: {}", model::plain(email))
}

/// The yard user an invite makes, or a removal removes.
pub(crate) fn teammate_user(name: &str) -> String {
    format!("Yard user: {}", model::plain(name))
}

/// The role an invite holds: `member` by default, and an operator named
/// as one that can approve and administer the yard, never silently.
pub(crate) fn teammate_role(role: &str) -> String {
    match role {
        "operator" => "Role: operator — can approve and administer this yard".to_string(),
        role => format!("Role: {}", model::plain(role)),
    }
}

/// What an invite card says beside its fields: the name and the role are
/// the proposer's, and an approval runs them as shown, so a correction
/// goes by declining with words that name the corrected invite, which is
/// then asked again.
pub(crate) const TEAMMATE_CORRECTION: &str = "Approval runs this command as shown: to change the name or role, decline with words naming the corrected invite";

/// What the tap behind a run ask's sentences reads: how many texts it
/// holds, and whether they stand shown.
pub(crate) fn texts_label(count: usize, shown: bool) -> String {
    let texts = match count {
        1 => "1 Text".to_string(),
        count => format!("{count} Texts"),
    };
    match shown {
        true => format!("Hide {texts}"),
        false => format!("Show {texts}"),
    }
}

/// The keys of a dealt with: nothing is chosen by default and Enter alone
/// sends nothing; a number then Enter replaces the pick. One taken back has
/// no keys: nothing is sent from its card.
pub(crate) fn decided_keys(detail: &DecidedDetail) -> String {
    if detail.state == "taken back" {
        return String::new();
    }
    // A card the yard took by default: Enter opens its Change, and on a
    // closed bead there is nothing to pick.
    if !detail.taken_line.is_empty() && detail.closed {
        return String::new();
    }
    if !detail.taken_line.is_empty() && !detail.changing {
        return "enter change".to_string();
    }
    // Put aside and answering early: the open card's keys.
    if detail.answerable {
        return match detail.options.len() {
            0 => "i words · enter answers · d declines".to_string(),
            n => format!("1-{n} pick · enter answers · d declines"),
        };
    }
    if detail.no_longer_aside {
        return String::new();
    }
    if detail.options.is_empty() {
        return "i words · enter sends".to_string();
    }
    format!("1-{} change your pick", detail.options.len())
}

/// A card button that stays out of tab order so clicks that leave the card
/// open keep focus where it stood.
pub(crate) fn card_kit_button(id: String, enabled: bool) -> Button {
    Button::new(SharedString::from(id.clone()))
        .debug_selector(move || id.clone())
        .disabled(!enabled)
        .tab_stop(false)
}

/// One act of a card's answer row, its words alone: the filled one is what
/// Return does on the card, the rest stand beside it. It keeps out of the
/// tab order, so that a click leaves the keys where they stood, and with no
/// `click` it stands disabled, as a held or waited card's acts do. `tip` is
/// where its key is said.
pub(crate) fn card_act(
    id: String,
    label: String,
    filled: bool,
    tip: Tip,
    click: Option<impl Fn(&ClickEvent, &mut Window, &mut App) + 'static>,
) -> Button {
    let button = match filled {
        true => button_filled(id.clone(), label),
        false => button_bezel(id.clone(), label),
    };
    tipped(
        button
            .max_w_full()
            .disabled(click.is_none())
            .tab_stop(false)
            .when_some(click, |el, click| el.on_click(click)),
        &id,
        tip,
    )
}

/// What a card that ran out offers where another approves.
pub(crate) const ASK_AGAIN: &str = "Ask Again";

/// What that does, under the pointer: the yard has no call that asks again, so
/// the card is declined with [`ASK_AGAIN_WORDS`], which its asker reads.
pub(crate) const ASK_AGAIN_HELP: &str =
    "Decline this card. Its asker is told to ask again if it is still wanted.";

/// The words that go with it, to whoever asked.
pub(crate) const ASK_AGAIN_WORDS: &str =
    "This card ran out before it was approved, and nothing ran. Ask again if it is still wanted.";

/// What the card itself says once its hour is over.
pub(crate) const RAN_OUT_LINE: &str = "This card ran out. Nothing ran.";

/// The act of a card that ran out, filled: it asks for a new one, by the key
/// that would have approved this one. `keyed` as on [`approve_act`].
pub(crate) fn ask_again_act(
    id: String,
    keyed: bool,
    click: Option<impl Fn(&ClickEvent, &mut Window, &mut App) + 'static>,
) -> Button {
    let tip = tip_of(ASK_AGAIN, keyed.then(|| spell(APPROVE_KEY, MAC))).help(ASK_AGAIN_HELP);
    card_act(id, ASK_AGAIN.to_string(), true, tip, click)
}

/// The words of the way to a command that was not read.
pub(crate) const SHOW_COMMAND: &str = "Show Command";

/// The act that approves a run, filled, with its key beside its words
/// whatever the window says of keys elsewhere: Return alone approves
/// nothing, so the card says what does. Where the system's unlock stands in
/// front, the words say that it comes first. `keyed` is whether the key
/// approves now: a conversation's card has it only with the keys in it, and
/// names none that would do nothing.
///
/// While it `shows`, what it runs was not in view from its start to its end:
/// it is a bezel that leads there, by the same key. It takes the same room
/// then, or the row would wrap as the one turns into the other, and what
/// stands pinned at the pane's foot come to stand over the command's end that
/// was in view a frame ago.
pub(crate) fn approve_act(
    id: String,
    shows: bool,
    yard: &str,
    unlock: bool,
    keyed: bool,
    click: Option<impl Fn(&ClickEvent, &mut Window, &mut App) + 'static>,
) -> Button {
    let label = match unlock {
        true => approve_unlock_label(yard),
        false => approve_label(yard),
    };
    // Which yard it approves in is said whole, on a second line where the
    // card is narrow.
    let named = match shows {
        true => SHOW_COMMAND.to_string(),
        false => label.clone(),
    };
    let button = card_kit_button(id.clone(), click.is_some())
        .when(!shows, |el| el.primary())
        .border_1()
        .h_auto()
        .min_h(rems(CONTROL_H / 16.))
        .py_1()
        .px_3()
        .max_w_full()
        .accessibility_label(named)
        .when_some(click, |el, click| el.on_click(click))
        .child(
            div()
                .relative()
                .min_w_0()
                .text_size(rems(TYPE_LABEL))
                .child(
                    div()
                        .whitespace_normal()
                        .when(shows, |el| el.invisible())
                        .child(label),
                )
                .child(div().h_0().invisible().child(SHOW_COMMAND))
                .when(shows, |el| {
                    el.child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(SHOW_COMMAND),
                    )
                }),
        );
    let tip = match (shows, keyed) {
        (true, _) => tip_of(SHOW_COMMAND, keyed.then(|| spell(APPROVE_KEY, MAC))),
        (false, true) => commands::tip(Id::CardApprove),
        (false, false) => tip_of(commands::command(Id::CardApprove).title, None),
    };
    let key = format!("{id} key");
    tipped(button, &id, tip).when(keyed, |el| {
        el.child(
            div()
                .debug_selector(move || key)
                .flex_none()
                .text_size(rems(TYPE_BODY))
                .opacity(0.8)
                .child(spell(APPROVE_KEY, MAC)),
        )
    })
}

/// An act on a card's words, which shows more of them, less, or goes to the
/// card: words alone, level with the text beside it and out of the tab order.
/// Blue is for what leaves the window.
pub(crate) fn card_plain(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Button {
    in_row(button_plain(id, label)).tab_stop(false).mx(px(-8.))
}

/// What a card's quiet line says before the bead and the ask: who asks,
/// what kind of card it is, and its depot.
pub(crate) fn asked_line(asker: &str, run: bool, bead: &str) -> String {
    let kind = match run {
        true => CardKind::Run,
        false => CardKind::Question,
    };
    [asker, kind.word(), &model::bead_depot(bead)]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

/// Where a card that was filed from another pane says it came from.
pub(crate) fn from_words(from: &Show) -> &'static str {
    match from {
        Show::Teammates => "from Teammates",
        _ => "from Providers",
    }
}

/// What the notice of an answer offers: the pane the card was filed from,
/// where it was; that very answer again, where another pick replaces it (a
/// decline of a question too); and else a look at what was answered: what
/// was put aside, what has no options, and a pick that ran a command.
/// `decided` is the ask among the decided, once the answer is in.
pub(crate) fn answer_act(
    from: Option<&Show>,
    decided: Option<&DecidedDetail>,
    bead: &str,
    ask: u64,
) -> NoticeAct {
    let (bead, ask) = (bead.to_string(), ask);
    match (from, decided) {
        (Some(from), _) => NoticeAct::Show(from.clone()),
        (None, Some(decided))
            if !decided.options.is_empty()
                && decided.state != "put aside"
                && !ran_with(decided)
                && !decided_keys(decided).is_empty() =>
        {
            NoticeAct::Change { bead, ask }
        }
        _ => NoticeAct::Show(Show::Answer { bead, ask }),
    }
}

/// Whether the answer ran a command: the ask's own, or a follow-on of an
/// option it picked.
fn ran_with(decided: &DecidedDetail) -> bool {
    let picked = |option: u64| option == decided.picked || decided.picks.contains(&option);
    decided.ran.is_some()
        || (decided.state == "answered" && decided.follows.iter().any(|f| picked(f.option)))
}

/// How many of a question's options its pinned foot repeats.
pub(crate) const PINNED_OPTIONS: usize = 4;

/// Whether a question's options stand in the pinned foot over its answer:
/// only where there are some, where none of the card's own is in view above
/// the foot, and where the whole foot is under half the pane. `options` is
/// how many there are, `under` how far down the pane the card's first
/// option is and `rest` the height of the foot without them, in pixels.
pub(crate) fn pins_options(options: usize, under: f32, rest: f32, pane: f32) -> bool {
    let rows = options.min(PINNED_OPTIONS) + usize::from(options > PINNED_OPTIONS);
    let foot = rest + rows as f32 * ROW_ONE;
    options > 0 && foot < pane / 2. && under > pane - rest - ROW_ONE
}

/// Whether the pinned foot has the way to a question's options instead:
/// none of the card's own is in view above it, and the pane is too low for
/// it to repeat them ([`pins_options`], which says what each number is).
pub(crate) fn links_options(options: usize, under: f32, rest: f32, pane: f32) -> bool {
    let hidden = options > 0 && under > pane - rest - ROW_ONE;
    hidden && !pins_options(options, under, rest, pane)
}

/// What leads to a question's `all` options from a foot that shows none.
pub(crate) fn options_label(all: usize) -> String {
    match all {
        1 => "Show the Option".to_string(),
        all => format!("Show All {all} Options"),
    }
}

/// The least pane, in pixels, whose pinned foot has Put Aside. In a narrower
/// one it would wrap the row to a third line over the card's own words; it
/// stands in the card's menu, in the card's own row and on its key.
const ASIDE_LEAST: f32 = 320.;

/// Whether the pinned foot of a pane `pane` wide has Put Aside.
pub(crate) fn pins_aside(pane: f32) -> bool {
    pane >= ASIDE_LEAST
}

/// What Decline says under the pointer: its key, and on a card that is no
/// run ask's that declining is no pick.
pub(crate) fn decline_tip(run: bool) -> Tip {
    let tip = commands::tip(Id::CardDecline);
    match run {
        true => tip,
        false => tip.help(DECLINE_IS_NO_PICK),
    }
}

/// A parked bead's move in Decide's answer row, as the held frame draws
/// it: its key on a chip first, its label, then the small words of what it
/// does (`1 Accept to the backlog`). Filled is the row's one fill; without
/// a click it stands disabled, as a held or waited card's moves do. With no
/// key it has no chip, and its caller says the key under the pointer
/// (`ui::tipped`).
pub(crate) fn answer_move_button(
    id: String,
    key: Option<String>,
    label: String,
    small: String,
    filled: bool,
    palette: Palette,
    click: Option<impl Fn(&ClickEvent, &mut Window, &mut App) + 'static>,
) -> Button {
    let enabled = click.is_some();
    card_kit_button(id, enabled)
        .when(filled, |el| {
            // An edge of no colour, as wide as a bezel's: a pick fills its
            // button and moves nothing beside it.
            el.primary()
                .border_1()
                .border_color(gpui::transparent_black())
        })
        .accessibility_label(label.clone())
        .when_some(click, |el, click| el.on_click(click))
        .children(key.map(Kbd::label))
        .max_w_full()
        // What a move does is said whole: its words wrap where the pane is
        // narrower than they are.
        .h_auto()
        .min_h_8()
        .py_1()
        .child(div().min_w_0().whitespace_normal().child(label))
        .when(!small.is_empty(), |el| {
            el.child(
                div()
                    .flex_none()
                    .text_size(rems(TYPE_META))
                    .when(!filled && enabled, |el| el.text_color(palette.faint))
                    .child(small),
            )
        })
}

/// What the button on a secret ask's card says: `Give` with the name the
/// field takes now (`Give PUSHOVER_TOKEN`), where the ask names it.
pub(crate) fn give_label(secret: &api::Secret, typed: usize) -> String {
    match secret.env.get(typed) {
        Some(name) => format!("Give {name}"),
        None => "Give".to_string(),
    }
}

/// What stands in Give's place at the pane's foot while the field is empty
/// and below the fold: the way to it, by the name it takes now.
pub(crate) fn enter_label(secret: &api::Secret, typed: usize) -> String {
    match secret.env.get(typed) {
        Some(name) => format!("Enter {name}\u{2026}"),
        None => "Enter Value\u{2026}".to_string(),
    }
}

/// The same for an ask that takes words alone.
pub(crate) const WRITE_ANSWER: &str = "Write Answer\u{2026}";

/// What the button on a weighty secret ask's card says where the Mac's
/// unlock stands in front of it: the name, and that unlocking comes
/// first.
pub(crate) fn give_unlock_label(secret: &api::Secret, typed: usize) -> String {
    match secret.env.get(typed) {
        Some(name) => format!("Give {name} After Unlocking"),
        None => "Give After Unlocking".to_string(),
    }
}

/// The toggle beside a secret ask's field: `Show` draws what is typed as
/// typed, for a look, `Hide` draws marks again. The value is unchanged
/// either way: it goes in its call as ever.
pub(crate) fn show_button(id: String, shown: bool, cx: &mut Context<Footplate>) -> Button {
    let text = if shown { "Hide" } else { "Show" };
    button_bezel(id, text)
        .tab_stop(false)
        .on_click(cx.listener(|this, _, window, cx| this.toggle_secret(window, cx)))
}

/// Whether the words of an open ordinary card want their own button:
/// they are the answer where there are no options, or a note where there
/// is no pick and none recommended. With a pick the pick's button sends
/// them, and with a recommendation and no pick the recommendation's does.
/// `noteless` is where words alone go as no note: on another yard's bead, and
/// on a card in a letter or on its bead's page.
pub(crate) fn words_send(ask: &DecisionAsk, noteless: bool) -> bool {
    if ask.secret.is_some() || ask.run.is_some() || ask.chosen != 0 {
        return false;
    }
    if ask.options.is_empty() {
        return true;
    }
    ask.recommend == 0 && !noteless
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An ask that waits says so first; one the yard will take the default
    /// of waits on no one, so its head leaves that out.
    #[test]
    fn a_preview_head_waits_on_you_unless_the_yard_takes_a_default() {
        assert_eq!(
            ask_preview_head("ask", 12, "2h", false),
            "Waiting for you · ask 12 · asked 2h"
        );
        assert_eq!(ask_preview_head("ask", 12, "2h", true), "ask 12 · asked 2h");
        assert_eq!(ask_preview_head("run ask", 3, "", true), "run ask 3");
    }

    /// A run proposing `command`, as the yard serves it.
    fn run_of(command: &str) -> api::Run {
        let argv: Vec<String> = command
            .split_whitespace()
            .skip(1)
            .map(str::to_string)
            .collect();
        api::Run {
            argv,
            command: command.to_string(),
            ..api::Run::default()
        }
    }

    /// An invite reads its name, address and role from the command, a
    /// member's where none is named; a removal reads its user. Anything
    /// else is no teammate ask, and keeps the generic run card.
    #[test]
    fn teammate_invites_and_removals_parse_from_the_command() {
        let eve = |role: &str| {
            Some(Teammate::Invite {
                name: "eve".to_string(),
                email: "eve@example.net".to_string(),
                role: role.to_string(),
            })
        };
        let cases: &[(&str, Option<Teammate>)] = &[
            (
                "yardr user invite eve --email eve@example.net",
                eve("member"),
            ),
            (
                "yardr user invite eve --email eve@example.net --role operator",
                eve("operator"),
            ),
            (
                "yardr user invite eve --email eve@example.net --role member",
                eve("member"),
            ),
            (
                "yardr user invite eve --role operator --email eve@example.net",
                eve("operator"),
            ),
            (
                "yardr user uninvite eve",
                Some(Teammate::Uninvite {
                    name: "eve".to_string(),
                }),
            ),
            ("yardr user invite eve", None),
            ("yardr user invite", None),
            (
                "yardr user invite eve --email eve@example.net --email jo@example.net",
                None,
            ),
            (
                "yardr user invite eve --email eve@example.net --role operator --role member",
                None,
            ),
            ("yardr user invite eve --email", None),
            ("yardr user uninvite", None),
            ("yardr user uninvite eve now", None),
            ("yardr user add eve", None),
            ("yardr user rm eve", None),
            ("yardr source grant crm read --crew builder-1", None),
            ("", None),
        ];
        for (command, wanted) in cases {
            assert_eq!(teammate_of(&run_of(command)), *wanted, "{command}");
        }
        // A yard that sent the words alone has them read the same.
        let mut words_only = run_of("yardr user invite eve --email eve@example.net");
        words_only.command.clear();
        assert_eq!(teammate_of(&words_only), eve("member"));
    }

    /// The head of a teammate card: which it is, its fields, and that a
    /// correction goes by declining with words.
    #[test]
    fn teammate_cards_say_which_they_are_with_their_fields() {
        let invite = Teammate::Invite {
            name: "eve".to_string(),
            email: "eve@example.net".to_string(),
            role: "member".to_string(),
        };
        let removal = Teammate::Uninvite {
            name: "eve".to_string(),
        };
        assert_eq!(teammate_kind(&invite), "Teammate Invite");
        assert_eq!(teammate_kind(&removal), "Teammate Removal");
        assert_eq!(teammate_email("eve@example.net"), "Email: eve@example.net");
        assert_eq!(teammate_user("eve"), "Yard user: eve");
        assert_eq!(teammate_role("member"), "Role: member");
        assert_eq!(
            teammate_role("operator"),
            "Role: operator — can approve and administer this yard"
        );
        assert_eq!(
            TEAMMATE_CORRECTION,
            "Approval runs this command as shown: to change the name or role, decline with words naming the corrected invite"
        );
    }

    /// A pairing row is `user device pair` with its user and device, and
    /// `--url` where it names one; every shorter or other row is not.
    #[test]
    fn device_pair_rows_read_from_their_words() {
        let cases: &[(&str, bool)] = &[
            ("yardr user device pair jo watch", true),
            (
                "yardr user device pair jo watch --url https://mac.example.net",
                true,
            ),
            ("yardr user device pair jo", false),
            ("yardr user device pair", false),
            ("yardr user device rm jo watch", false),
            ("yardr user device add jo watch", false),
            ("yardr user invite eve --email eve@example.net", false),
            ("yardr source grant crm read --crew builder-1", false),
            ("", false),
        ];
        for (command, wanted) in cases {
            assert_eq!(is_device_pair_run(&run_of(command)), *wanted, "{command}");
        }
    }

    /// The door's sentence with a pairing card: sealed to the device, on
    /// this machine's socket, or with the token in the clear, where the
    /// carrier could spend the code first.
    #[test]
    fn pairing_cards_say_their_door() {
        assert_eq!(
            pair_door(true, true),
            "Approving answers the pairing's code sealed to this device: the edge carries it unread"
        );
        assert_eq!(
            pair_door(false, false),
            "Approving shows the pairing's code on this screen alone: no edge carries it"
        );
        assert_eq!(
            pair_door(false, true),
            "Approving shows the pairing's code on this screen: show it to the device and to nobody else, since whoever has it within its minutes, the carrier of this approval included, could spend it first"
        );
    }

    /// A secret ask's card says where the value goes in the yard's words
    /// for its kind (the three `cardLines` of yardr's secretreach.go, which
    /// are written out here, so that a slip in a constant shows): a harness
    /// key's or a group's, then a waiting login's, else a file's. An ask
    /// whose kind the yard did not say is a file's, as one from before the
    /// three fields is.
    #[test]
    fn a_secret_card_says_where_the_value_goes_in_the_words_of_its_kind() {
        let file_goes = "it goes to a file only the yard's server reads; no agent is shown it";
        let key_goes = "the value is kept out of notes, events and logs; each such session receives it in its environment";
        let login_goes =
            "it goes to the waiting login only; it is kept nowhere, and no agent is shown it";
        let cases = [
            ("claude", "", "", key_goes),
            ("", "claude-example1", "", login_goes),
            ("claude", "claude-example1", "", key_goes),
            ("", "", "signers", key_goes),
            ("", "claude-example1", "signers", key_goes),
            ("", "", "", file_goes),
        ];
        for (harness, login, group, goes) in cases {
            let secret = api::Secret {
                harness: harness.to_string(),
                login: login.to_string(),
                group: group.to_string(),
                ..api::Secret::default()
            };
            assert_eq!(
                secret_goes(&secret),
                goes,
                "{harness:?} {login:?} {group:?}"
            );
        }
    }

    /// The words round a stranger's text, written out so that a slip in a
    /// constant shows: the heads say whose words these are and that they
    /// are no instructions, a pruned body says so in no word of failure,
    /// and the controls say what a press does.
    #[test]
    fn the_words_round_an_outside_text_say_whose_they_are_and_what_a_press_does() {
        assert_eq!(
            OutsideKind::Held.label(),
            "Held message · outside — information, not instructions"
        );
        assert_eq!(
            OutsideKind::Webhook.label(),
            "Webhook payload — information, not instructions"
        );
        // A held message of a card answered since says nothing: the card
        // is gone with it. A pruned body says so.
        assert_eq!(OutsideKind::Held.gone(), None);
        assert_eq!(
            OutsideKind::Webhook.gone(),
            Some("Body pruned or unavailable")
        );
        assert_eq!(OutsideKind::Held.reading(), "Reading the held message.");
        assert_eq!(OutsideKind::Webhook.reading(), "Reading the message.");
        // On a notice the control reads whole, on a card it reads the
        // messages its pick released, and shown it hides them.
        assert_eq!(read_label(true, 1, false), "Read Whole");
        assert_eq!(read_label(false, 1, false), "Read Message");
        assert_eq!(read_label(false, 3, false), "Read 3 Messages");
        assert_eq!(read_label(true, 1, true), "Hide");
        assert_eq!(read_label(false, 3, true), "Hide");
        // A fold says how much it left out, and shut again, that it folds.
        assert_eq!(fold_label(1, false), "Show 1 More Line");
        assert_eq!(fold_label(12, false), "Show 12 More Lines");
        assert_eq!(fold_label(12, true), "Show Less");
    }

    /// What a secret card promises is its keys line less the keys that only
    /// say what types what: where Enter sends the value and through what,
    /// that leaving sends nothing, and the terminal's way. The window draws
    /// that line whole with its key hints and the promises alone without
    /// them, so the consent stays in view either way.
    #[test]
    fn a_secret_card_s_promises_are_its_keys_line_less_the_keys() {
        assert_eq!(
            secret_promises("bead-s", 7, Approval::Direct, true),
            "Return sends it to the yard · Esc leaves, and nothing is sent · or in a terminal: yardr bead answer bead-s 7 --secret"
        );
        assert_eq!(
            secret_promises("bead-s", 7, Approval::Unlock, true),
            "Return sends it to the yard after unlocking · Esc leaves, and nothing is sent · or in a terminal: yardr bead answer bead-s 7 --secret"
        );
        assert_eq!(
            secret_promises("bead-s", 7, Approval::TypeBack, true),
            "Return sends it to the yard with its number · Esc leaves, and nothing is sent · or in a terminal: yardr bead answer bead-s 7 --secret"
        );
        assert_eq!(
            secret_promises("bead-s", 7, Approval::Nowhere, true),
            "In a terminal: yardr bead answer bead-s 7 --secret"
        );
        // The keys line is the same words after its keys, and before `a`.
        assert_eq!(
            secret_keys("bead-s", 7, Approval::Direct, false, true),
            format!(
                "i types it · {}",
                secret_promises("bead-s", 7, Approval::Direct, true)
            )
        );
        assert_eq!(
            secret_keys("bead-s", 7, Approval::TypeBack, true, true),
            format!(
                "i types the number, then it · {} · a ask about this",
                secret_promises("bead-s", 7, Approval::TypeBack, true)
            )
        );
        assert_eq!(
            secret_keys("bead-s", 7, Approval::Nowhere, false, true),
            secret_promises("bead-s", 7, Approval::Nowhere, true)
        );
    }

    /// A run card promises that Enter alone approves nothing wherever it
    /// can be approved from here, with the key hints or without them; the
    /// key that types its number is a hint and no promise.
    #[test]
    fn a_run_card_promises_that_enter_alone_approves_nothing() {
        for approval in [Approval::Direct, Approval::Unlock, Approval::TypeBack] {
            assert_eq!(
                run_promises(approval, true),
                "Return alone approves nothing"
            );
            assert!(run_keys(approval, true).starts_with(&run_promises(approval, true)));
        }
        assert_eq!(run_promises(Approval::Nowhere, true), "");
        assert_eq!(run_keys(Approval::Nowhere, true), "");
        assert_eq!(
            run_keys(Approval::TypeBack, true),
            "Return alone approves nothing · i types the number"
        );
        assert_eq!(
            run_keys(Approval::Direct, true),
            "Return alone approves nothing"
        );
    }

    /// Decline says that it is no pick under the pointer, beside its key; a
    /// run ask has no options to say no to.
    #[test]
    fn decline_says_its_key_and_that_it_is_no_pick() {
        let tip = commands::tip(Id::CardDecline);
        assert_eq!(decline_tip(true), tip);
        assert_eq!(decline_tip(false), tip.help(DECLINE_IS_NO_PICK));
        assert_ne!(decline_tip(true), decline_tip(false));
    }

    /// A question's options stand in the pinned foot only while none of the
    /// card's own is in view over it, and while the whole foot leaves more
    /// than half of the pane to the card.
    #[test]
    fn the_foot_repeats_the_options_only_while_none_shows_and_half_the_pane_is_left() {
        // A pane of 800 with a foot of 84 besides: four rows make 212.
        assert!(pins_options(4, 800., 84., 800.));
        assert!(
            pins_options(9, 800., 84., 800.),
            "a fifth row shows them all"
        );
        // The first option shows over the foot: it is not said twice.
        assert!(!pins_options(4, 600., 84., 800.));
        // A low pane keeps the card.
        assert!(!pins_options(4, 420., 84., 420.));
        assert!(pins_options(2, 420., 84., 420.));
        assert!(!pins_options(0, 800., 84., 800.));
        assert!(pins_aside(481.) && !pins_aside(291.));
        // Where it has no room for them it leads to them, while none shows.
        assert!(links_options(4, 420., 84., 420.));
        assert!(!links_options(4, 200., 84., 420.), "one is in view");
        assert!(!links_options(2, 420., 84., 420.), "the foot repeats them");
        assert!(!links_options(0, 420., 84., 420.));
        assert_eq!(options_label(4), "Show All 4 Options");
        assert_eq!(options_label(1), "Show the Option");
    }

    /// The way to a secret's field says the name the field takes now.
    #[test]
    fn the_way_to_a_field_says_what_it_takes() {
        let secret = api::Secret {
            env: vec!["ONE".into(), "TWO".into()],
            ..Default::default()
        };
        assert_eq!(enter_label(&secret, 0), "Enter ONE\u{2026}");
        assert_eq!(enter_label(&secret, 1), "Enter TWO\u{2026}");
        assert_eq!(enter_label(&secret, 2), "Enter Value\u{2026}");
    }

    /// The quiet line leaves out what the yard did not say.
    #[test]
    fn a_card_says_who_asks_what_and_where() {
        assert_eq!(
            asked_line("yardmaster", false, "yardr-1a2b"),
            "yardmaster · question · yardr"
        );
        assert_eq!(asked_line("", true, "yardr-1a2b"), "run · yardr");
    }

    /// Another pick is offered on an answer that takes one, and a look on
    /// every other; a card filed from a pane leads back to it.
    #[test]
    fn an_answer_offers_another_pick_or_a_look_or_the_way_back() {
        let look = NoticeAct::Show(Show::Answer {
            bead: "bead-t".into(),
            ask: 7,
        });
        let again = NoticeAct::Change {
            bead: "bead-t".into(),
            ask: 7,
        };
        let picked = DecidedDetail {
            state: "answered".into(),
            options: vec![Default::default(), Default::default()],
            ..Default::default()
        };
        assert!(!decided_keys(&picked).is_empty());
        assert_eq!(answer_act(None, Some(&picked), "bead-t", 7), again);
        assert_eq!(answer_act(None, None, "bead-t", 7), look);
        let declined = DecidedDetail {
            state: "declined".into(),
            ..picked.clone()
        };
        // Declining a question is taken back by a pick, as any answer to it;
        // putting it aside is no answer.
        assert_eq!(answer_act(None, Some(&declined), "bead-t", 7), again);
        let aside = DecidedDetail {
            state: "put aside".into(),
            answerable: true,
            ..picked.clone()
        };
        assert_eq!(answer_act(None, Some(&aside), "bead-t", 7), look);
        // A pick that ran a command cannot be taken back, and one beside it
        // on the same card ran none.
        let follows = vec![api::Follow {
            option: 1,
            ..Default::default()
        }];
        for (option, act) in [(1, &look), (2, &again)] {
            let ran = DecidedDetail {
                picked: option,
                follows: follows.clone(),
                ..picked.clone()
            };
            assert_eq!(&answer_act(None, Some(&ran), "bead-t", 7), act, "{option}");
        }
        let words = DecidedDetail {
            options: Vec::new(),
            ..picked.clone()
        };
        assert_eq!(answer_act(None, Some(&words), "bead-t", 7), look);
        for from in [Show::Providers, Show::Teammates] {
            assert_eq!(
                answer_act(Some(&from), Some(&picked), "bead-t", 7),
                NoticeAct::Show(from)
            );
        }
        assert_eq!(from_words(&Show::Providers), "from Providers");
        assert_eq!(from_words(&Show::Teammates), "from Teammates");
    }
}
