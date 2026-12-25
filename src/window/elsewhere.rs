//! What is this person's or this yard's and stands in another yard: the asks
//! that wait there, which Decide's empty pane leads on to, and the beads this
//! yard sent there, with how far each is.

use super::chrome::fault_line;
use super::keys::{MAC, spell};
use super::ui::{button_bezel, in_row, text_measured, tip_of, tipped};
use super::words::capital;
use super::{Footplate, metrics};
use crate::model::{self, Mode, Model, Selected};
use crate::names;
use crate::setup::BeadOut;
use crate::theme::{Palette, TYPE_META};
use chrono::{DateTime, Local};
use gpui::{Context, Div, FontWeight, Task, Window, div, prelude::*, px, rems};
use std::rc::Rc;
use std::time::Duration;

/// How many yards that wait are named, before the rest are a number.
const NAMED: usize = 3;
/// How long what was read of an open bead stands before it is read again:
/// when the other yard was last heard from moves on with no event.
const READ_AGAIN: Duration = Duration::from_secs(60);
/// The widest the way of an away bead is drawn, in rems.
const TRAIL_WIDEST: f32 = 30.;
/// The stop of the way that is still ahead: the bead comes back by itself.
const BACK: &str = "Back Here";

/// What was read of the open bead that is at another yard.
pub(super) struct Stay {
    bead: String,
    /// The opening of the yard it was read in, and how often the yard had
    /// told of another by then.
    at: (u64, u64),
    /// The read on its way; none once it is back.
    asking: Option<Rc<()>>,
    /// Where it is, as last read; none where no read said.
    out: Option<BeadOut>,
    /// Why the last read failed.
    fault: Option<String>,
    /// The next read's timer, which goes with what was read.
    again: Option<Task<()>>,
}

/// What waits in the other yards, each with how many of its beads ask, in the
/// order they are gone to: "2 wait in it-hetzner, 1 in finance-mini." None
/// where none waits.
pub(crate) fn waits_words(yards: &[(String, usize)]) -> Option<String> {
    let ((first, count), rest) = yards.split_first()?;
    let waits = if *count == 1 { "waits" } else { "wait" };
    let mut words = format!("{count} {waits} in {first}");
    for (yard, count) in rest.iter().take(NAMED - 1) {
        words.push_str(&format!(", {count} in {yard}"));
    }
    match yards.len().saturating_sub(NAMED) {
        0 => {}
        1 => words.push_str(", and more in 1 other yard"),
        more => words.push_str(&format!(", and more in {more} other yards")),
    }
    Some(words + ".")
}

/// Where a stop of an away bead's way stands against where the bead is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stand {
    Past,
    Here,
    Ahead,
}

/// The way of a bead that was sent to another yard: sent, taken there, the
/// stage it is in there where that yard has said, and back here. Each stop with
/// when it was reached, empty where it was not.
pub(crate) fn way(out: &BeadOut) -> Vec<(String, &str, Stand)> {
    let taken = out.delivered_at.as_deref();
    let there = (out.said_at.as_deref()).filter(|_| !out.there_stage.is_empty());
    let mut stops = vec![
        ("Sent".to_string(), out.at.as_str()),
        ("Taken".to_string(), taken.unwrap_or_default()),
    ];
    if let Some(said) = there {
        stops.push((capital(names::alone(&out.there_stage)), said));
    }
    stops.push((BACK.to_string(), ""));
    let here = match (taken, there) {
        (_, Some(_)) => 2,
        (Some(_), None) => 1,
        (None, None) => 0,
    };
    (stops.into_iter().enumerate())
        .map(|(n, (name, at))| {
            let stand = match n.cmp(&here) {
                std::cmp::Ordering::Less => Stand::Past,
                std::cmp::Ordering::Equal => Stand::Here,
                std::cmp::Ordering::Greater => Stand::Ahead,
            };
            (name, at, stand)
        })
        .collect()
}

/// When the other yard was last heard from: "Heard 2m ago".
pub(crate) fn heard_words(heard: Option<&str>, now: &DateTime<Local>) -> String {
    match heard.map(|at| model::waits(at, now)).as_deref() {
        None | Some("") => "Not heard from yet".to_string(),
        Some("now") => "Heard just now".to_string(),
        Some(span) => format!("Heard {span} ago"),
    }
}

/// When a stop was reached: the time of today, and else the day.
pub(crate) fn stop_time(at: &str, now: &DateTime<Local>) -> String {
    let Ok(at) = DateTime::parse_from_rfc3339(at) else {
        return String::new();
    };
    let at = at.with_timezone(&Local);
    match at.date_naive() == now.date_naive() {
        true => at.format("%H:%M").to_string(),
        false => at.format("%-d %b").to_string(),
    }
}

impl Footplate {
    /// The other yards of the list whose asks wait for the person, each with
    /// how many beads they are of, from the one after the open yard on and
    /// round the list's end, so that going from one to the next comes by them
    /// all. Each is followed all along, so nothing is asked of it. One that is
    /// not reached is left out: nothing there can be answered now.
    pub(crate) fn waits_elsewhere(&self) -> Vec<(String, usize)> {
        if self.env.yard.is_some() {
            return Vec::new();
        }
        let yards = &self.settings.yards;
        let open = (yards.iter()).position(|yard| yard.name == self.yard);
        let (before, after) = yards.split_at(open.map_or(0, |at| at + 1));
        (after.iter().chain(before))
            .filter(|yard| yard.name != self.yard && !self.unreached.contains_key(&yard.name))
            .filter_map(|yard| {
                let count = self.model_of(&yard.name)?.decisions_count();
                (count > 0).then(|| (yard.name.clone(), count))
            })
            .collect()
    }

    /// Goes on to the next yard where an ask waits, in its Decide. What waits
    /// first there opens as it does in the open yard.
    pub(crate) fn next_waiting(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((yard, _)) = self.waits_elsewhere().into_iter().next() else {
            return;
        };
        self.switch_to(&yard, window, cx);
        // Not where another yard has to be waited for.
        if self.yard == yard && self.model.is_some() {
            self.decide_section = super::decide::DecideSection::Waiting;
            self.set_mode(Mode::Decisions, window, cx);
        }
    }

    /// Opens `bead` in the yard called `name`, over what that yard showed. Not
    /// where another yard has to be waited for first.
    pub(super) fn open_in_yard(
        &mut self,
        name: &str,
        bead: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.switch_to(name, window, cx);
        if let Some(bead) = bead
            && self.yard == name
            && self.model.is_some()
        {
            self.set_mode(Mode::Timetable, window, cx);
            self.select(Selected::Bead(bead), window, cx);
        }
    }

    /// The bead that is open, beside a page or as one, where another yard has
    /// it.
    fn away_bead(&self) -> Option<&str> {
        let model = self.model.as_ref()?;
        let open = self.inspected_bead().or(match model.selected() {
            Some(Selected::Bead(bead)) => Some(bead),
            _ => None,
        })?;
        let (row, _) = model.flow_bead(open)?;
        row.is_away().then_some(open)
    }

    /// Asks yardr where the open bead is as it comes to show, again as the yard
    /// tells of another, and each minute. For the operator of a yard of this
    /// machine alone: no call of the yard says it. Called as each frame starts.
    pub(super) fn sync_away(&mut self, cx: &mut Context<Self>) {
        let Some(bead) = self.away_bead().map(str::to_owned) else {
            self.stay = None;
            return;
        };
        let told = self.model.as_ref().map_or(0, Model::yards_told);
        let at = (self.opening, told);
        let before = (self.stay.take()).filter(|stay| stay.bead == bead && stay.at.0 == at.0);
        if let Some(stay) = before.as_ref()
            && (stay.asking.is_some() || stay.at == at)
        {
            self.stay = before;
            return;
        }
        let Some(cli) = self.depot_cli() else {
            return;
        };
        let request = Rc::new(());
        let (out, fault) = before.map_or((None, None), |stay| (stay.out, stay.fault));
        self.stay = Some(Stay {
            bead: bead.clone(),
            at,
            asking: Some(request.clone()),
            out,
            fault,
            again: None,
        });
        self.on_yardr(
            cx,
            move || cli.bead_out(&bead),
            move |this, read, cx| {
                let stay = this.stay.as_mut();
                let Some(stay) = stay.filter(|stay| {
                    (stay.asking.as_ref()).is_some_and(|asked| Rc::ptr_eq(asked, &request))
                }) else {
                    return;
                };
                stay.asking = None;
                match read {
                    Ok(out) => (stay.out, stay.fault) = (out, None),
                    Err(why) => stay.fault = Some(why),
                }
                cx.notify();
                stay.again = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(READ_AGAIN).await;
                    this.update(cx, |this, cx| {
                        if let Some(stay) = this.stay.as_mut() {
                            stay.at.1 = u64::MAX;
                            cx.notify();
                        }
                    })
                    .ok();
                }));
            },
        );
    }

    /// The yard of the list the open bead is at, and what it is called there:
    /// none until yardr has said, and where that yard is not in the list.
    pub(super) fn away_to(&self) -> Option<(String, String)> {
        let out = self.stay.as_ref()?.out.as_ref()?;
        let listed = self.env.yard.is_none()
            && !out.bead.is_empty()
            && self.settings.yards.iter().any(|yard| yard.name == out.peer);
        listed.then(|| (out.peer.clone(), out.bead.clone()))
    }

    /// Open There: the open bead in the yard that has it.
    pub(super) fn open_there(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((yard, bead)) = self.away_to() {
            self.open_in_yard(&yard, Some(bead), window, cx);
        }
    }

    /// Where the bead `id` is while another yard has it: that yard, when it was
    /// last heard from, how far the bead is, and the way to it there. None for a
    /// bead that is here.
    pub(super) fn away_block(
        &self,
        model: &Model,
        id: &str,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let (row, _) = model.flow_bead(id)?;
        let words = model.away_words(row)?;
        let read = self.stay.as_ref().filter(|stay| stay.bead == id);
        let out = read.and_then(|stay| stay.out.as_ref());
        let now = self.dashboard.now();
        let quiet = |part: &str, words: String| {
            let selector = format!("bead away {part} {id}");
            div()
                .text_size(rems(TYPE_META))
                .text_color(palette.faint)
                .child(text_measured(&selector, words))
        };
        let held = out.is_some_and(|out| out.there_held);
        let there = self.away_to().filter(|_| out.is_some()).map(|_| {
            let id = format!("bead open there {id}");
            let tip = tip_of("Open There", Some(spell("alt-t", MAC)));
            tipped(in_row(button_bezel(id.clone(), "Open There")), &id, tip)
                .on_click(cx.listener(|this, _, window, cx| this.open_there(window, cx)))
        });
        let line = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x_2()
            .gap_y_1()
            .child(
                quiet("at", words)
                    .text_color(palette.text)
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .when(held, |el| {
                el.child(quiet("held", "Held there".into()).text_color(palette.warn))
            })
            .children(out.map(|out| quiet("heard", heard_words(out.heard_at.as_deref(), &now))))
            .child(div().flex_1())
            .children(there);
        Some(
            div()
                .debug_selector({
                    let id = id.to_string();
                    move || format!("bead away {id}")
                })
                .w_full()
                .max_w(rems(TRAIL_WIDEST))
                .flex()
                .flex_col()
                .gap_2()
                .child(line)
                .children(out.map(|out| trail(id, out, &now, palette)))
                .children(
                    (read.and_then(|stay| stay.fault.as_ref())).map(|why| {
                        fault_line(&format!("bead away fault {id}"), why.clone(), palette)
                    }),
                ),
        )
    }
}

/// The way of an away bead ([`way`]) as a line of round stops, each over its
/// name and when it was reached.
fn trail(id: &str, out: &BeadOut, now: &DateTime<Local>, palette: Palette) -> Div {
    let stops = way(out);
    let last = stops.len() - 1;
    let dot = metrics::ROW_LAMP;
    let columns = (stops.into_iter().enumerate()).map(|(n, (name, at, stand))| {
        let link = |shown: bool, passed: bool| {
            div().flex_1().h_px().when(shown, |el| {
                el.bg(if passed { palette.faint } else { palette.line })
            })
        };
        let mark = div().flex_none().size(px(dot)).rounded_full();
        let mark = match stand {
            Stand::Past => mark.bg(palette.faint),
            Stand::Here => mark.bg(match out.there_held {
                true => palette.warn,
                false => palette.ok,
            }),
            Stand::Ahead => mark.border_1().border_color(palette.faint),
        };
        let selector = format!("bead away stop {n} {id}");
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .items_center()
            .text_size(rems(TYPE_META))
            .text_color(palette.faint)
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(link(n > 0, stand != Stand::Ahead))
                    .child(mark)
                    .child(link(n < last, stand == Stand::Past)),
            )
            .child(
                div()
                    .max_w_full()
                    .px_0p5()
                    .truncate()
                    .debug_selector(move || selector.clone())
                    .when(stand == Stand::Here, |el| {
                        el.text_color(palette.text)
                            .font_weight(FontWeight::SEMIBOLD)
                    })
                    .child(super::ui::named(
                        div().truncate().child(name.clone()),
                        format!("bead away stop {n} {id} called"),
                        &name,
                        match name == capital(names::alone(&out.there_stage)) {
                            true if names::alone(&out.there_stage) != out.there_stage => {
                                &out.there_stage
                            }
                            _ => &name,
                        },
                    )),
            )
            .child(stop_time(at, now))
    });
    div().w_full().flex().children(columns)
}
