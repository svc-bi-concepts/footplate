//! The switcher's search and order, for a list of yards too long to read at a
//! glance: from [`SEARCH_FROM`] yards on it has a field, which has the keys as
//! it opens, and a choice of what the yards stand by. What is typed finds a
//! yard by its name, by its machine or by a bead in it, whatever the bead's
//! words, stage, worker or remark say, and such a row opens the yard on that
//! bead. What a yard is found and ordered by are plain functions of what the
//! window holds of it: nothing is asked of a yard here. The rows stand as they
//! were when the list opened, until something is typed or another order is
//! picked, so that none moves under the person's hand.

use chrono::{DateTime, Utc};
use gpui::{
    AnyElement, Context, Entity, Focusable, ScrollHandle, Subscription, Window, div, prelude::*,
    px, rems,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{Icon, Sizable as _};

use super::Footplate;
use super::state::Counts;
use super::ui;
use super::words::{capital, count_words};
use crate::model::{self, BeadTold, Mode, Model, Selected};
use crate::settings::{self, YardOrder};
use crate::theme::{Palette, TYPE_BODY, TYPE_META};

/// The key context while the list has its field: the arrows, Return, Tab and
/// Esc are the list's own, and every letter is the field's.
pub(crate) const CONTEXT: &str = "FootplateSwitchFind";

/// How many yards the list has before it is searched and ordered: fewer are
/// read at a glance, in the order they were added.
pub(crate) const SEARCH_FROM: usize = 6;

/// How many letters find a bead: one alone begins a word of most of them.
const BEAD_FROM: usize = 2;

/// The head over the yards of this machine.
const HERE: &str = "This Machine";

/// The list's field and rows while they stand.
pub(crate) struct Finder {
    pub(crate) field: Entity<InputState>,
    pub(crate) shown: Vec<Found>,
    pub(crate) scroll: ScrollHandle,
    /// How many yards had been read as the rows were made.
    read: usize,
    _typed: Subscription,
}

/// A row of the list: a yard by its name, the head that stands over it where
/// it is the first of its machine, and the bead it was found by.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Found {
    pub(crate) yard: String,
    pub(crate) head: Option<String>,
    pub(crate) bead: Option<(String, String)>,
}

/// What a yard of the list is found and ordered by, as it stands.
#[derive(Clone, Debug, Default, PartialEq)]
struct Facts {
    name: String,
    machine: String,
    /// The host its address names and the account signed in to it.
    reach: String,
    /// The questions that wait for the person, and the beads that are parked
    /// for their move.
    to_decide: usize,
    to_move: usize,
    travelling: usize,
    working: usize,
    last: Option<DateTime<Utc>>,
}

/// The words of `text`, small letters alone, without what stands between.
fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect()
}

/// Whether each word asked for begins one of `told`, in any order.
fn all_begin(asked: &[String], told: &[String]) -> bool {
    (asked.iter()).all(|a| told.iter().any(|word| word.starts_with(a.as_str())))
}

/// The last word of a name of several (`mini` of `bi-data-mini`), by which
/// people name the machine a yard is on; none of a name of one word.
fn ending(name: &str) -> Option<String> {
    let mut words = words(name);
    (words.len() > 1).then(|| words.pop()).flatten()
}

/// The machine each yard is on, as the list heads it. A yard reached directly
/// is on the host its address names. The names of its yards may say what the
/// person calls that host: the word that most of them end in, where another
/// yard ends in it too and no other host has it. Behind an edge the address
/// is the edge's and says no machine: such a yard is with those whose names
/// end as its own does, or else under the edge.
fn machines(yards: &[settings::Yard]) -> Vec<String> {
    let endings: Vec<Option<String>> = yards.iter().map(|yard| ending(&yard.name)).collect();
    let shared = |word: &String| endings.iter().flatten().filter(|e| *e == word).count() > 1;
    let direct = |yard: &settings::Yard| yard.is_far() && !yard.is_hosted();
    // The word most of a host's yards end in, the first of those as many.
    let called = |host: &str| {
        let of_host = (yards.iter().zip(&endings))
            .filter(|(yard, _)| direct(yard) && settings::host_of(&yard.address) == host)
            .filter_map(|(_, ending)| ending.as_ref())
            .filter(|word| shared(word))
            .collect::<Vec<_>>();
        let often = |word: &String| of_host.iter().filter(|other| **other == word).count();
        let most = of_host.iter().map(|word| often(word)).max()?;
        of_host.iter().find(|word| often(word) == most).copied()
    };
    (yards.iter().zip(&endings))
        .map(|(yard, ending)| {
            if !yard.is_far() {
                return HERE.to_string();
            }
            let host = settings::host_of(&yard.address);
            if yard.is_hosted() {
                let own = ending.clone().filter(|word| shared(word));
                return own.unwrap_or(host);
            }
            let alone = |word: &&String| {
                !(yards.iter().filter(|other| direct(other)))
                    .map(|other| settings::host_of(&other.address))
                    .any(|other| other != host && called(&other) == Some(*word))
            };
            called(&host).filter(alone).cloned().unwrap_or(host)
        })
        .collect()
}

/// The yards by `order`, as their places in `facts`. Those that are alike in
/// it stand by their names, and in the order they were added they stand as
/// the settings have them.
fn ordered(facts: &[Facts], order: YardOrder) -> Vec<usize> {
    let mut at: Vec<usize> = (0..facts.len()).collect();
    let name = |n: &usize| facts[*n].name.to_lowercase();
    match order {
        YardOrder::Added => {}
        YardOrder::Name => at.sort_by_key(name),
        YardOrder::Beads => at.sort_by_key(|n| {
            let of = &facts[*n];
            let most = (of.to_decide, of.to_move, of.travelling);
            (std::cmp::Reverse(most), name(n))
        }),
        // Where something is worked on now, then by the latest news.
        YardOrder::Activity => at.sort_by_key(|n| {
            let of = &facts[*n];
            (std::cmp::Reverse((of.working > 0, of.last)), name(n))
        }),
        YardOrder::Machine => at.sort_by_key(|n| {
            let machine = &facts[*n].machine;
            (machine != HERE, machine.to_lowercase(), name(n))
        }),
    }
    at
}

/// How well what is typed names a yard, best first, or none where it does
/// not: its name begins so; the name has it, or each word of it; or the
/// machine and the account say the rest.
fn named(of: &Facts, typed: &str) -> Option<u8> {
    let typed = typed.trim().to_lowercase();
    let asked = words(&typed);
    let name = of.name.to_lowercase();
    let mut told = words(&name);
    if name.starts_with(&typed) {
        return Some(0);
    }
    if asked.is_empty() {
        return None;
    }
    if all_begin(&asked, &told) || name.contains(&typed) {
        return Some(1);
    }
    told.extend(words(&of.machine));
    told.extend(words(&of.reach));
    all_begin(&asked, &told).then_some(2)
}

/// The bead of `beads` that what is typed finds, by its id, its words, its
/// depot, its stage, who works it or what the yard remarks of it.
fn bead_of(beads: &[BeadTold], typed: &str) -> Option<(String, String)> {
    let asked = words(typed);
    if typed.trim().chars().count() < BEAD_FROM || asked.is_empty() {
        return None;
    }
    let found = beads.iter().find(|bead| {
        let told = [bead.bead, bead.title].into_iter().chain(bead.about);
        all_begin(&asked, &told.flat_map(words).collect::<Vec<_>>())
    })?;
    Some((found.bead.to_string(), found.title.to_string()))
}

/// The rows of the list: every yard by `order` where nothing is typed, under
/// a head for each machine where they stand by it. Else those that what is
/// typed names, the best first, and after them those that have a bead it
/// finds (`bead`, asked by the yard's place in `facts`).
fn rows(
    facts: &[Facts],
    order: YardOrder,
    typed: &str,
    bead: impl Fn(usize) -> Option<(String, String)>,
) -> Vec<Found> {
    let at = ordered(facts, order);
    if typed.trim().is_empty() {
        let mut last = None;
        return (at.into_iter())
            .map(|n| {
                let machine = &facts[n].machine;
                let heads = order == YardOrder::Machine && last.replace(machine) != Some(machine);
                Found {
                    yard: facts[n].name.clone(),
                    head: heads.then(|| machine.clone()),
                    bead: None,
                }
            })
            .collect();
    }
    let mut found: Vec<(u8, Found)> = (at.into_iter())
        .filter_map(|n| {
            let yard = facts[n].name.clone();
            let (class, bead) = match named(&facts[n], typed) {
                Some(class) => (class, None),
                None => (u8::MAX, Some(bead(n)?)),
            };
            let head = None;
            Some((class, Found { yard, head, bead }))
        })
        .collect();
    found.sort_by_key(|(class, _)| *class);
    found.into_iter().map(|(_, row)| row).collect()
}

/// What a yard's row says of its activity: how many beads are worked on, and
/// how long ago the window last heard of anything in it.
fn active_words(working: usize, last: Option<DateTime<Utc>>, now: &DateTime<Utc>) -> String {
    let working = (working > 0).then(|| format!("{working} being worked on"));
    let last = last.map(|at| match model::waits(&at.to_rfc3339(), now) {
        age if age == "now" => "active now".to_string(),
        age => format!("active {age} ago"),
    });
    let told: Vec<String> = working.into_iter().chain(last).collect();
    match told.is_empty() {
        true => "nothing heard yet".to_string(),
        false => told.join(" \u{b7} "),
    }
}

/// What a yard's row says of its beads: those the person is asked of and
/// those that are theirs to move, as the rail's tooltips say them, and those
/// in transit.
fn beads_words(to_decide: usize, to_move: usize, travelling: usize) -> String {
    let told: Vec<String> = [
        count_words(to_decide, "to decide", "to decide"),
        count_words(to_move, "to move", "to move"),
        count_words(travelling, "in transit", "in transit"),
    ]
    .into_iter()
    .flatten()
    .collect();
    match told.is_empty() {
        true => "no beads in transit".to_string(),
        false => told.join(" \u{b7} "),
    }
}

impl Footplate {
    /// The model of the yard called `name`, the open one's or a held one's.
    pub(crate) fn model_of(&self, name: &str) -> Option<&Model> {
        match name == self.yard {
            true => self.model.as_ref(),
            false => self.held.get(name).and_then(|held| held.model.as_ref()),
        }
    }

    /// Gives the switcher's list its field as it opens, where it is long
    /// enough to be searched.
    pub(crate) fn stand_finder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.finder = None;
        if self.settings.yards.len() < SEARCH_FROM {
            return;
        }
        let field = cx.new(|cx| InputState::new(window, cx).placeholder("Search yards and beads"));
        let typed = cx.subscribe_in(&field, window, |this, _, event, window, cx| match event {
            InputEvent::Change => this.find_yards(cx),
            InputEvent::PressEnter {
                secondary: false, ..
            } => {
                if let Some(at) = this.switching {
                    this.open_found(at, window, cx);
                }
                if this.switching.is_none() {
                    this.hold_key(cx);
                }
            }
            _ => {}
        });
        window.focus(&field.focus_handle(cx), cx);
        self.finder = Some(Finder {
            field,
            shown: Vec::new(),
            scroll: ScrollHandle::new(),
            read: 0,
            _typed: typed,
        });
        self.find_yards(cx);
    }

    /// How many of the yards were read once, and can be ordered.
    fn yards_read(&self) -> usize {
        let yards = self.settings.yards.iter();
        yards
            .filter(|yard| self.model_of(&yard.name).is_some())
            .count()
    }

    /// At the start of each frame: the field goes with the list, whatever
    /// shut it. A yard that is read only now, as the window starts, takes its
    /// place among the others, and the arrows stay on the yard they were on.
    pub(crate) fn sync_finder(&mut self, cx: &mut Context<Self>) {
        let (Some(at), Some(finder)) = (self.switching, &self.finder) else {
            self.finder = None;
            return;
        };
        if finder.read == self.yards_read() {
            return;
        }
        let on = finder.shown.get(at).map(|row| row.yard.clone());
        self.find_yards(cx);
        let shown = self.finder.iter().flat_map(|finder| &finder.shown);
        if let Some(at) = shown
            .map(|row| &row.yard)
            .position(|yard| Some(yard) == on.as_ref())
        {
            self.switching = Some(at);
            self.show_found();
        }
    }

    /// Makes the rows anew, by what is typed and the order picked: on the
    /// best of what was found, or on the open yard where nothing is typed.
    fn find_yards(&mut self, cx: &mut Context<Self>) {
        // The field tells of a change once more as Return leaves it: a list
        // that is shut stays so.
        let (Some(finder), true) = (&self.finder, self.switching.is_some()) else {
            return;
        };
        let typed = finder.field.read(cx).value().to_string();
        let yards = &self.settings.yards;
        let facts: Vec<Facts> = (yards.iter().zip(machines(yards)))
            .map(|(yard, machine)| {
                let model = self.model_of(&yard.name);
                let counts = model.map(Counts::of).unwrap_or_default();
                Facts {
                    name: yard.name.clone(),
                    machine,
                    reach: format!("{} {}", settings::host_of(&yard.address), yard.account),
                    to_decide: counts.decisions,
                    to_move: counts.parked,
                    travelling: model.map_or(0, Model::travelling),
                    working: model.map_or(0, Model::working),
                    last: model.and_then(Model::last_heard),
                }
            })
            .collect();
        let shown = rows(&facts, self.settings.yard_order, &typed, |n| {
            bead_of(&self.model_of(&facts[n].name)?.beads_told(), &typed)
        });
        let typed = !typed.trim().is_empty();
        let open = (shown.iter()).position(|row| row.yard == self.yard && !typed);
        self.switching = Some(open.unwrap_or(0));
        let read = self.yards_read();
        if let Some(finder) = &mut self.finder {
            finder.read = read;
            finder.shown = shown;
        }
        self.show_found();
        cx.notify();
    }

    /// Brings the row the arrows are on into view.
    fn show_found(&self) {
        if let (Some(finder), Some(at)) = (&self.finder, self.switching) {
            finder.scroll.scroll_to_item(finder.child(at));
        }
    }

    /// Walks the switcher's rows by `by`, and stops at either end.
    pub(crate) fn step_switcher(&mut self, at: usize, by: isize, cx: &mut Context<Self>) {
        let rows = match &self.finder {
            Some(finder) => finder.shown.len(),
            None => self.settings.yards.len(),
        };
        let last = rows.saturating_sub(1);
        self.switching = Some(at.saturating_add_signed(by).min(last));
        self.show_found();
        cx.notify();
    }

    /// Stands the yards by `order`, now and the next time.
    /// The field has the keys still, for what is typed next.
    pub(crate) fn pick_yard_order(
        &mut self,
        order: YardOrder,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(finder) = &self.finder {
            window.focus(&finder.field.focus_handle(cx), cx);
        }
        let mut settings = self.settings.clone();
        settings.yard_order = order;
        self.set(settings, cx);
        self.find_yards(cx);
    }

    /// The next order of the row, or the one before it, around the ends.
    pub(crate) fn step_yard_order(
        &mut self,
        back: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let all = YardOrder::ALL;
        let at = (all.iter()).position(|order| *order == self.settings.yard_order);
        let by = if back { all.len() - 1 } else { 1 };
        self.pick_yard_order(all[(at.unwrap_or(0) + by) % all.len()], window, cx);
    }

    /// Opens the yard of the row at `at`, on the bead it was found by.
    pub(crate) fn open_found(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let row = self.finder.as_ref().and_then(|find| find.shown.get(at));
        let Some(Found { yard, bead, .. }) = row.cloned() else {
            return;
        };
        self.switch_to(&yard, window, cx);
        // Not where another yard has to be waited for, or this one is away.
        if let Some((bead, _)) = bead
            && self.yard == yard
            && self.model.is_some()
        {
            self.set_mode(Mode::Timetable, window, cx);
            self.select(Selected::Bead(bead), window, cx);
        }
    }

    /// The field and the choice of an order, over the rows.
    pub(crate) fn finder_head(
        &self,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Div> {
        let finder = self.finder.as_ref()?;
        let orders = YardOrder::ALL.map(|order| {
            let code = format!("switch by {}", order.title().to_lowercase());
            (code, order.title(), Some(ui::tip_words(order.about())))
        });
        let segments: Vec<_> = (orders.iter())
            .map(|(code, title, tip)| (code.as_str(), *title, tip.clone()))
            .collect();
        let chosen = (YardOrder::ALL.iter()).position(|order| *order == self.settings.yard_order);
        let pick = cx.listener(|this, at: &usize, window, cx| {
            if let Some(order) = YardOrder::ALL.get(*at) {
                this.pick_yard_order(*order, window, cx);
            }
        });
        let field = div()
            .px_2()
            .flex()
            .items_center()
            .gap_2()
            .text_size(rems(TYPE_BODY))
            .child(
                Icon::new(IconName::Search)
                    .xsmall()
                    .text_color(palette.faint),
            )
            .child(
                div()
                    .debug_selector(|| "switch find".to_string())
                    .flex_1()
                    .min_w_0()
                    .child(ui::input(&finder.field).appearance(false).px_0()),
            );
        Some(
            div()
                .flex_none()
                .border_b_1()
                .border_color(palette.line)
                .p_1()
                .pb_2()
                .flex()
                .flex_col()
                .gap_1()
                .child(field)
                .child(div().px_1().flex().justify_center().child(ui::segmented(
                    "switch order",
                    &segments,
                    chosen.unwrap_or(0),
                    pick,
                ))),
        )
    }

    /// The words of the row's second line that say why it stands where it
    /// does: the bead it was found by, or while the yards stand by their beads
    /// or by what happened, how many there are or how long ago it was.
    pub(crate) fn found_words(&self, row: &Found) -> Option<String> {
        if let Some((bead, title)) = &row.bead {
            return Some(format!("{bead} \u{b7} {title}"));
        }
        let model = self.model_of(&row.yard)?;
        let words = match self.settings.yard_order {
            YardOrder::Beads => {
                let counts = Counts::of(model);
                beads_words(counts.decisions, counts.parked, model.travelling())
            }
            YardOrder::Activity => active_words(model.working(), model.last_heard(), &Utc::now()),
            YardOrder::Added | YardOrder::Name | YardOrder::Machine => return None,
        };
        Some(capital(&words))
    }
}

impl Finder {
    /// The place among the list's children of the row at `at`: the heads
    /// stand between the rows, and the first one comes into view with its
    /// row.
    fn child(&self, at: usize) -> usize {
        let heads = |to: usize| self.shown.iter().take(to).filter(|row| row.head.is_some());
        match at {
            0 => 0,
            at => at + heads(at + 1).count(),
        }
    }
}

/// The head over the yards of one machine.
pub(crate) fn machine_head(machine: &str, first: bool, palette: Palette) -> AnyElement {
    let selector = format!("switch machine {machine}");
    div()
        .debug_selector(move || selector.clone())
        .flex_none()
        .px_2()
        .pt(px(if first { 4. } else { 12. }))
        .pb(px(4.))
        .text_size(rems(TYPE_META))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(palette.faint)
        .child(machine.to_string())
        .into_any_element()
}

/// What stands for the rows where what is typed finds none.
pub(crate) fn none_found(palette: Palette) -> AnyElement {
    div()
        .debug_selector(|| "switch none".to_string())
        .px_2()
        .py_3()
        .text_size(rems(TYPE_BODY))
        .text_color(palette.faint)
        .child("No Matches")
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Yard;

    fn direct(name: &str, host: &str) -> Yard {
        Yard::far(name, &format!("https://{host}.tail.ts.net"), "")
    }

    fn edge(name: &str) -> Yard {
        Yard::hosted(name, "https://my.example.dev/", "", "a.session")
    }

    fn facts(name: &str) -> Facts {
        Facts {
            name: name.into(),
            machine: ending(name).unwrap_or(HERE.into()),
            ..Facts::default()
        }
    }

    fn names(facts: &[Facts], order: YardOrder) -> Vec<&str> {
        let at = ordered(facts, order);
        at.into_iter().map(|n| facts[n].name.as_str()).collect()
    }

    /// A host has the name its yards end in, and a yard behind the edge is
    /// with the yards that end as it does. A word that one yard alone ends in
    /// names no machine, and one that two hosts would have names neither.
    #[test]
    fn a_yard_s_machine_is_told_by_its_host_and_its_name() {
        let yards = [
            Yard::near("this machine", ""),
            direct("it-chris", "mac-mini-1"),
            direct("viz-mini", "mac-mini-1"),
            direct("hr-mini", "mac-mini-1"),
            direct("yardr-big", "yard"),
            edge("data-big"),
            edge("sales-mini"),
            edge("lonely"),
            edge("home-lab"),
            direct("nas", "nas"),
        ];
        assert_eq!(
            machines(&yards),
            [
                HERE, "mini", "mini", "mini", "big", "big", "mini", "my", "my", "nas"
            ]
        );
        let twice = [direct("a-prod", "one"), direct("b-prod", "two")];
        assert_eq!(machines(&twice), ["one", "two"]);
        assert_eq!(machines(&[]), Vec::<String>::new());
    }

    #[test]
    fn the_yards_stand_by_the_order_picked() {
        let at = |hour| DateTime::parse_from_rfc3339(&format!("2026-10-08T{hour:02}:00:00Z"));
        let yards = [
            Facts {
                to_decide: 3,
                last: at(9).ok().map(Into::into),
                ..facts("web-mini")
            },
            Facts {
                travelling: 4,
                last: at(11).ok().map(Into::into),
                ..facts("Data-big")
            },
            Facts {
                to_decide: 2,
                to_move: 20,
                travelling: 9,
                working: 1,
                last: at(8).ok().map(Into::into),
                ..facts("art-mini")
            },
            facts("yard"),
        ];
        let by = |order| names(&yards, order);
        assert_eq!(
            by(YardOrder::Added),
            ["web-mini", "Data-big", "art-mini", "yard"]
        );
        assert_eq!(
            by(YardOrder::Name),
            ["art-mini", "Data-big", "web-mini", "yard"]
        );
        assert_eq!(
            by(YardOrder::Beads),
            ["web-mini", "art-mini", "Data-big", "yard"]
        );
        // The one that is worked in now, then the latest; one that nothing
        // was heard of is last.
        assert_eq!(
            by(YardOrder::Activity),
            ["art-mini", "Data-big", "web-mini", "yard"]
        );
        assert_eq!(
            by(YardOrder::Machine),
            ["yard", "Data-big", "art-mini", "web-mini"]
        );
        let heads: Vec<_> = rows(&yards, YardOrder::Machine, " ", |_| None)
            .into_iter()
            .map(|row| row.head)
            .collect();
        let head = |of: &str| Some(of.to_string());
        assert_eq!(heads, [head(HERE), head("big"), head("mini"), None]);
    }

    #[test]
    fn what_is_typed_finds_a_yard_by_name_machine_or_bead() {
        let yards = [
            Facts {
                machine: "mini".into(),
                reach: "mac-mini-1 ".into(),
                ..facts("it-chris")
            },
            facts("sales-mini"),
            facts("data-big"),
        ];
        let told = |typed: &str| {
            let beads = |n: usize| {
                let bead = BeadTold {
                    bead: ["it-4k2a", "sa-77", "da-1b"][n],
                    title: ["Fix the login", "Quote for data", "Clean the rows"][n],
                    about: ["web", "review", "waits for you", "", ""],
                };
                bead_of(&[bead], typed)
            };
            (rows(&yards, YardOrder::Added, typed, beads).into_iter())
                .map(|row| (row.yard, row.bead.map(|(bead, _)| bead)))
                .collect::<Vec<_>>()
        };
        let yard = |name: &str| (name.to_string(), None);
        let by = |name: &str, bead: &str| (name.to_string(), Some(bead.to_string()));
        assert_eq!(told("sal"), [yard("sales-mini")]);
        // Its own name before its machine's.
        assert_eq!(told("mini"), [yard("sales-mini"), yard("it-chris")]);
        assert_eq!(told("mini sales"), [yard("sales-mini")]);
        // A yard's name before a bead's words.
        assert_eq!(told("data"), [yard("data-big"), by("sales-mini", "sa-77")]);
        assert_eq!(told("IT-4K"), [by("it-chris", "it-4k2a")]);
        assert_eq!(told("login fix"), [by("it-chris", "it-4k2a")]);
        assert_eq!(told("review").len(), 3, "by its stage");
        assert_eq!(told("nothing here"), []);
        // One letter finds yards alone.
        assert_eq!(told("f"), []);
        assert_eq!(told("-"), []);
    }

    #[test]
    fn a_row_says_how_many_beads_there_are() {
        assert_eq!(beads_words(0, 0, 0), "no beads in transit");
        assert_eq!(beads_words(1, 0, 0), "1 to decide");
        assert_eq!(beads_words(0, 0, 4), "4 in transit");
        assert_eq!(
            beads_words(3, 30, 12),
            "3 to decide \u{b7} 30 to move \u{b7} 12 in transit"
        );
    }

    #[test]
    fn a_row_says_how_lately_something_happened() {
        let now = DateTime::parse_from_rfc3339("2026-10-08T12:00:00Z").unwrap();
        let now = now.with_timezone(&Utc);
        let ago = |minutes| Some(now - chrono::Duration::minutes(minutes));
        assert_eq!(active_words(0, None, &now), "nothing heard yet");
        assert_eq!(active_words(0, ago(0), &now), "active now");
        assert_eq!(active_words(0, ago(5), &now), "active 5m ago");
        assert_eq!(
            active_words(2, ago(180), &now),
            "2 being worked on \u{b7} active 3h ago"
        );
    }
}
