//! What Work's Recently Done lists beside the landings: a bead that closed in
//! a final stage of its flow without landing, as a picked deliverable does.
//! `Flows` tells neither of it nor when it closed, so it is read from the
//! yard's `closed` events of the last day, and one `Bead` read each for its
//! title and the stage it ended in. Read here as plain functions.
//!
//! A bead is done work where the stage it ended in is a final one of a flow
//! of its depot and is not [`DROPPED`]. One closed short of a final stage, a
//! card or a duplicate, is left out, and so is one the yard tells no stage of.

use std::collections::HashMap;

use chrono::{DateTime, Duration, Utc};

use crate::api::{Bead, Event, Flow, FlowDepot};

/// The final stage of work that was given up, and so is not done.
pub const DROPPED: &str = "dropped";

/// How far back the events are read for the last day's closes. A yard that
/// logs more than this in a day has its oldest closes left out.
pub const LOOK_BACK: u64 = 20_000;

/// How many beads are read at most for one refresh: the newest closes first,
/// and the rest at the next.
pub const BATCH: usize = 50;

/// One finished bead as Work lists it, under a flow of the depots it was
/// matched against, by their places there.
#[derive(Debug, Clone, PartialEq)]
pub struct Done {
    pub depot: usize,
    pub flow: usize,
    pub bead: String,
    pub title: String,
    /// When it closed, as an RFC 3339 time.
    pub at: String,
}

/// The closes heard and what was read of their beads, which is kept so that a
/// refresh reads the new ones alone.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Finished {
    beads: HashMap<String, Heard>,
    /// The events still to read, after the first seq through the second.
    gap: Option<(u64, u64)>,
    /// This refresh has had its reads.
    asked: bool,
}

/// The newest word of a bead: that it closed, or was opened again.
#[derive(Debug, Clone, PartialEq)]
struct Heard {
    seq: u64,
    at: String,
    read: Read,
}

#[derive(Debug, Clone, PartialEq)]
enum Read {
    /// Open again, whatever an older event says.
    Reopened,
    Unread,
    Asked,
    Told {
        title: String,
        stage: String,
        /// The stages it moved through, which tell its flow from another
        /// that ends in the same stage.
        path: Vec<String>,
    },
}

/// What the events and beads are to be read for.
#[derive(Debug, PartialEq)]
pub enum Wanted {
    Events { from: u64, until: u64 },
    Beads(Vec<String>),
}

/// Whether an event of this kind closes a bead or takes that back.
pub fn tells(kind: &str) -> bool {
    matches!(kind, "closed" | "reopened")
}

fn within_a_day(at: &str, now: DateTime<Utc>) -> bool {
    DateTime::parse_from_rfc3339(at)
        .is_ok_and(|at| now.signed_duration_since(at) < Duration::hours(24))
}

/// The flow of `depot` that ends in `stage`: of several, the first that has
/// every stage of the bead's `path`.
fn flow_of(depot: &FlowDepot, stage: &str, path: &[String]) -> Option<usize> {
    let ends = |flow: &Flow| (flow.stages.iter()).any(|s| s.terminal && s.stage == stage);
    let walked =
        |flow: &Flow| (path.iter()).all(|p| flow.stages.iter().any(|stage| stage.stage == *p));
    let flows = || depot.flows.iter().enumerate().filter(|(_, f)| ends(f));
    (flows().find(|(_, f)| walked(f)))
        .or_else(|| flows().next())
        .map(|(i, _)| i)
}

impl Finished {
    /// Of a yard read up to the event `head`.
    pub fn from_head(head: u64) -> Self {
        Self {
            gap: (head > 0).then(|| (head.saturating_sub(LOOK_BACK), head)),
            ..Self::default()
        }
    }

    /// What stands as a yard is found again at `head`, `seen` being the last
    /// event taken in before it was lost: what was read, and what happened
    /// meanwhile still to read.
    pub fn resumed(&self, seen: u64, head: u64) -> Self {
        let mut found = self.clone();
        found.gap = match self.gap {
            Some((from, _)) => Some((from, head)),
            None => (head > seen).then_some((seen, head)),
        };
        found.asked = false;
        for heard in found.beads.values_mut() {
            if heard.read == Read::Asked {
                heard.read = Read::Unread;
            }
        }
        found
    }

    /// Takes in an event of the yard, in whatever order they are read: a
    /// newer one of its bead stands.
    pub fn hear(&mut self, event: &Event) {
        if event.bead.is_empty() || !tells(&event.kind) {
            return;
        }
        if (self.beads.get(&event.bead)).is_some_and(|heard| heard.seq >= event.seq) {
            return;
        }
        let read = match event.kind.as_str() {
            "closed" => Read::Unread,
            _ => Read::Reopened,
        };
        let heard = Heard {
            seq: event.seq,
            at: event.at.clone(),
            read,
        };
        self.beads.insert(event.bead.clone(), heard);
    }

    /// Lets the next [`Finished::wanted`] read again.
    pub fn refresh(&mut self) {
        self.asked = false;
    }

    /// What to read now, once a refresh: the events not yet read, and after
    /// them the day's newest closes whose bead is not known, but for those
    /// `landed` says `Flows` lists already.
    pub fn wanted(&mut self, landed: impl Fn(&str) -> bool, now: DateTime<Utc>) -> Option<Wanted> {
        if self.asked {
            return None;
        }
        if let Some((from, until)) = self.gap.take() {
            self.asked = true;
            return Some(Wanted::Events { from, until });
        }
        let mut unread: Vec<(u64, &String)> = (self.beads.iter())
            .filter(|(bead, heard)| {
                heard.read == Read::Unread && within_a_day(&heard.at, now) && !landed(bead)
            })
            .map(|(bead, heard)| (heard.seq, bead))
            .collect();
        unread.sort_unstable_by(|a, b| b.cmp(a));
        let beads: Vec<String> = (unread.into_iter().take(BATCH))
            .map(|(_, bead)| bead.clone())
            .collect();
        if beads.is_empty() {
            return None;
        }
        for bead in &beads {
            if let Some(heard) = self.beads.get_mut(bead) {
                heard.read = Read::Asked;
            }
        }
        self.asked = true;
        Some(Wanted::Beads(beads))
    }

    /// The events asked for, whose beads are read next.
    pub fn events_told(&mut self, events: &[Event]) {
        for event in events {
            self.hear(event);
        }
        self.asked = false;
    }

    /// The events could not be read: they are asked for again at the next
    /// refresh.
    pub fn events_failed(&mut self, from: u64, until: u64) {
        let until = self.gap.map_or(until, |(_, later)| later.max(until));
        self.gap = Some((from, until));
    }

    /// The read of a bead, `None` where it failed, which is made again at
    /// the next refresh.
    pub fn bead_told(&mut self, bead: &str, told: Option<&Bead>) {
        let Some(heard) = self.beads.get_mut(bead) else {
            return;
        };
        // Closed or opened again since it was asked: this answer is old.
        if heard.read != Read::Asked {
            return;
        }
        heard.read = match told {
            None => Read::Unread,
            Some(bead) if bead.status == "open" => Read::Reopened,
            Some(bead) => Read::Told {
                title: bead.title.clone(),
                stage: bead.stage.clone(),
                path: (bead.moves.iter())
                    .flat_map(|m| [m.from.clone(), m.to.clone()])
                    .collect(),
            },
        };
    }

    /// The finished work of the last day that no flow lists as landed,
    /// under the flows of `depots`.
    pub fn done(&self, depots: &[FlowDepot], now: DateTime<Utc>) -> Vec<Done> {
        let landed: std::collections::HashSet<&str> = (depots.iter())
            .flat_map(|depot| &depot.flows)
            .flat_map(|flow| &flow.landings)
            .map(|landing| landing.bead.as_str())
            .collect();
        let mut done: Vec<Done> = (self.beads.iter())
            .filter_map(|(bead, heard)| {
                let Read::Told { title, stage, path } = &heard.read else {
                    return None;
                };
                if stage == DROPPED
                    || landed.contains(bead.as_str())
                    || !within_a_day(&heard.at, now)
                {
                    return None;
                }
                // A bead's handle begins with its depot's name. One depot's
                // name may begin another's, so the longest is the bead's.
                let (depot, found) = (depots.iter().enumerate())
                    .filter(|(_, d)| {
                        bead.strip_prefix(&d.name)
                            .is_some_and(|rest| rest.starts_with('-'))
                    })
                    .max_by_key(|(_, d)| d.name.len())?;
                Some(Done {
                    depot,
                    flow: flow_of(found, stage, path)?,
                    bead: bead.clone(),
                    title: title.clone(),
                    at: heard.at.clone(),
                })
            })
            .collect();
        // Beads of one instant keep one order from frame to frame.
        done.sort_by(|a, b| a.bead.cmp(&b.bead));
        done
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn now() -> DateTime<Utc> {
        "2026-12-27T17:00:00Z".parse().unwrap()
    }

    fn event(seq: u64, kind: &str, bead: &str, at: &str) -> Event {
        serde_json::from_value(json!({"seq": seq, "kind": kind, "bead": bead, "at": at})).unwrap()
    }

    fn closed(seq: u64, bead: &str) -> Event {
        event(seq, "closed", bead, "2026-12-27T15:00:00Z")
    }

    fn bead(stage: &str) -> Bead {
        serde_json::from_value(json!({"title": "A title", "stage": stage, "status": "closed"}))
            .unwrap()
    }

    fn depots() -> Vec<FlowDepot> {
        let stage = |name: &str, terminal: bool| json!({"stage": name, "terminal": terminal});
        let flows: Value = json!([
            {"name": "code", "stages": [stage("new", false), stage("merged", true)],
             "landings": [{"bead": "demo-work-land", "landed_at": "2026-12-27T14:00:00Z"}]},
            {"name": "deliverable", "type": "deliverable",
             "stages": [stage("new", false), stage("picked", true), stage("dropped", true)]}
        ]);
        serde_json::from_value(json!([
            {"name": "demo"},
            {"name": "demo-work", "flows": flows}
        ]))
        .unwrap()
    }

    /// Hears the closes and reads every bead at the stage given.
    fn read(beads: &[(&str, &str)]) -> Finished {
        let mut finished = Finished::default();
        for (seq, (id, _)) in (1..).zip(beads) {
            finished.hear(&closed(seq, id));
        }
        finished.wanted(|_| false, now());
        for (id, stage) in beads {
            finished.bead_told(id, Some(&bead(stage)));
        }
        finished
    }

    fn listed(finished: &Finished) -> Vec<String> {
        (finished.done(&depots(), now()).into_iter())
            .map(|done| done.bead)
            .collect()
    }

    #[test]
    fn a_picked_deliverable_is_done_and_a_dropped_one_is_not() {
        let finished = read(&[
            ("demo-work-pick", "picked"),
            ("demo-work-drop", "dropped"),
            ("demo-work-dupe", "new"),
            ("demo-work-none", ""),
        ]);
        let done = finished.done(&depots(), now());
        assert_eq!(
            done,
            [Done {
                depot: 1,
                flow: 1,
                bead: "demo-work-pick".into(),
                title: "A title".into(),
                at: "2026-12-27T15:00:00Z".into(),
            }]
        );
    }

    #[test]
    fn a_landed_bead_is_listed_by_the_flows_alone() {
        let mut finished = read(&[("demo-work-land", "merged")]);
        assert!(listed(&finished).is_empty());
        // Nor is it read where the flows list it already.
        finished.hear(&closed(9, "demo-work-land"));
        finished.refresh();
        assert_eq!(finished.wanted(|id| id == "demo-work-land", now()), None);
        // One the flows no longer list, past their cap, is read here.
        let read = read(&[("demo-work-more", "merged")]);
        assert_eq!(listed(&read), ["demo-work-more"]);
    }

    #[test]
    fn an_old_close_and_a_reopened_bead_are_not_listed() {
        let mut finished = read(&[("demo-work-pick", "picked")]);
        assert!(
            (finished.done(&depots(), now() + Duration::hours(23))).is_empty(),
            "a close of yesterday stayed"
        );
        finished.hear(&event(9, "reopened", "demo-work-pick", ""));
        // An older close read afterwards does not bring it back.
        finished.hear(&closed(1, "demo-work-pick"));
        assert!(listed(&finished).is_empty());
    }

    #[test]
    fn a_refresh_reads_the_newest_new_closes_up_to_its_limit() {
        let mut finished = Finished::from_head(30_000);
        let gap = Wanted::Events {
            from: 10_000,
            until: 30_000,
        };
        assert_eq!(finished.wanted(|_| false, now()), Some(gap));
        assert_eq!(finished.wanted(|_| false, now()), None);
        let events: Vec<Event> = (1..=BATCH as u64 + 2)
            .map(|seq| closed(seq, &format!("demo-work-{seq}")))
            .collect();
        finished.events_told(&events);
        let Some(Wanted::Beads(first)) = finished.wanted(|_| false, now()) else {
            panic!("no beads were asked for");
        };
        assert_eq!(first.len(), BATCH);
        assert_eq!(first[0], format!("demo-work-{}", BATCH + 2));
        assert_eq!(finished.wanted(|_| false, now()), None);
        for id in &first[1..] {
            finished.bead_told(id, Some(&bead("picked")));
        }
        finished.bead_told(&first[0], None);
        finished.refresh();
        assert_eq!(
            finished.wanted(|_| false, now()),
            Some(Wanted::Beads(vec![
                first[0].clone(),
                "demo-work-2".into(),
                "demo-work-1".into()
            ]))
        );
    }

    #[test]
    fn a_yard_found_again_reads_what_happened_meanwhile() {
        let finished = read(&[("demo-work-pick", "picked")]);
        let mut found = finished.resumed(5, 8);
        assert_eq!(
            found.wanted(|_| false, now()),
            Some(Wanted::Events { from: 5, until: 8 })
        );
        found.events_failed(5, 8);
        found.refresh();
        assert_eq!(
            found.wanted(|_| false, now()),
            Some(Wanted::Events { from: 5, until: 8 })
        );
        assert_eq!(listed(&found), ["demo-work-pick"]);
    }
}
