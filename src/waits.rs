//! Why a bead stands still, as the yard's events tell it: the dispatcher logs
//! one for a bead that it could not start, and another as it starts it. Read
//! here as plain functions; what the yard does not say is no reason. What the
//! `Flows` view remarks of a bead (held, blocked, a person's turn) is not
//! here: that is said as it was sent.

use std::collections::HashMap;

use chrono::{DateTime, Local, TimeZone};
use serde_json::Value;

use crate::api::Event;
use crate::model;

/// How far back the events are read as a yard comes up: a wait is logged once,
/// and its bead may have stood since before the window was opened.
pub const LOOK_BACK: u64 = 2000;

/// What a bead waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    /// No route takes it at its stage.
    NoRoute,
    /// Its route's groups could not start it: full, paused, or their runtime
    /// or model is out. Which it is now, the groups say.
    Group,
    /// The yard is paused: it starts nothing until its operator lets it.
    YardPaused,
    /// The yard runs as many sessions as it may, over all its groups.
    YardFull,
    /// A route's condition on how far a provider is used.
    Usage,
    /// A route's condition on how busy the yard's machine is.
    Machine,
    /// A route's condition, and the yard did not say on what.
    Condition,
    /// The usage limits, which the yard is reading.
    Limits,
}

/// A wait as the yard logged it.
#[derive(Debug, Clone, PartialEq)]
pub struct Wait {
    pub cause: Cause,
    /// The stage the bead stood at. One that has moved on waits no more.
    pub stage: String,
    /// The groups that could not start it.
    pub groups: Vec<String>,
    /// The yard's own words of what is not met, empty where it sent none.
    pub why: String,
    /// When the limit it waits for resets, where the yard says.
    pub resets_at: String,
}

/// The newest word of each bead: that it waits, or that it does so no more.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Waits(HashMap<String, (u64, Option<Wait>)>);

/// Whether an event of this kind says that a bead waits, or ends its wait.
pub fn tells(kind: &str) -> bool {
    waits(kind) || ends(kind)
}

fn waits(kind: &str) -> bool {
    matches!(
        kind,
        "unrouted" | "capped" | "group_wait" | "quota_wait" | "limits_wait"
    )
}

fn ends(kind: &str) -> bool {
    matches!(kind, "claimed" | "advanced" | "closed")
}

impl Waits {
    /// Takes in an event of the yard, in whatever order they are read: a
    /// newer one of its bead stands.
    pub fn hear(&mut self, event: &Event) {
        if event.bead.is_empty() || !tells(&event.kind) {
            return;
        }
        let known = self.0.get(&event.bead);
        if known.is_some_and(|(seq, _)| *seq >= event.seq) {
            return;
        }
        let told = waits(&event.kind).then(|| Wait::of(event));
        self.0.insert(event.bead.clone(), (event.seq, told));
    }

    /// What the bead waits for at `stage`, where it was told of that stage.
    pub fn at(&self, bead: &str, stage: &str) -> Option<&Wait> {
        let (_, wait) = self.0.get(bead)?;
        wait.as_ref().filter(|wait| wait.stage == stage)
    }
}

impl Wait {
    /// Whether it is still what the bead waits for where the `group` of its
    /// stage is paused now. A pause of the one group it waited for came after
    /// the wait was told; no group is waited for where no route takes the
    /// bead, or where the yard itself starts nothing.
    pub fn outlasts_pause(&self, group: &str) -> bool {
        match self.cause {
            Cause::NoRoute | Cause::YardPaused | Cause::YardFull => true,
            _ => self.groups.iter().any(|of| of != group),
        }
    }

    fn of(event: &Event) -> Wait {
        let list = |field: &str| -> Vec<(String, String)> {
            let text = |of: &Value, field: &str| {
                (of.get(field).and_then(Value::as_str).unwrap_or_default()).to_string()
            };
            (event.data.get(field).and_then(Value::as_array))
                .into_iter()
                .flatten()
                .map(|of| (text(of, "group"), text(of, "reason")))
                .collect()
        };
        let (cause, groups) = match event.kind.as_str() {
            "unrouted" => (Cause::NoRoute, Vec::new()),
            "group_wait" => (Cause::Group, list("groups")),
            "limits_wait" => (Cause::Limits, Vec::new()),
            // Its one field that tells the two apart is the reason's words.
            "capped" => match event.text("reason").contains("(paused)") {
                true => (Cause::YardPaused, Vec::new()),
                false => (Cause::YardFull, Vec::new()),
            },
            _ => {
                let cause = match event.text("cause") {
                    "quota" => Cause::Usage,
                    "machine" | "machine_held" => Cause::Machine,
                    _ => Cause::Condition,
                };
                (cause, list("passed"))
            }
        };
        // Each group with its own reason; else the one of the whole event.
        let each: Vec<String> = (groups.iter())
            .filter(|(_, reason)| !reason.is_empty())
            .map(|(group, reason)| match reason.contains(group.as_str()) {
                true => reason.clone(),
                false => format!("{group}: {reason}"),
            })
            .collect();
        Wait {
            cause,
            stage: event.text("stage").to_string(),
            why: match each.is_empty() {
                true => event.text("reason").to_string(),
                false => each.join("; "),
            },
            groups: (groups.into_iter().map(|(group, _)| group))
                .filter(|group| !group.is_empty())
                .collect(),
            resets_at: event.text("resets_at").to_string(),
        }
    }
}

/// How a group's seats stand: its limit, 0 for a paused one, and how many are
/// taken where the yard says.
pub type Seats = (usize, Option<usize>);

/// The time a wait's end is told against.
pub fn now() -> DateTime<Local> {
    #[cfg(test)]
    if let Some(held) = HELD.get() {
        return held;
    }
    Local::now()
}

#[cfg(test)]
thread_local! {
    static HELD: std::cell::Cell<Option<DateTime<Local>>> = const { std::cell::Cell::new(None) };
}

/// Holds [`now`] of this test's thread at `at`, so that what a test reads does
/// not go by the hour it runs at.
#[cfg(test)]
pub fn hold_now(at: DateTime<Local>) {
    HELD.set(Some(at));
}

/// When a limit resets, as a row says it at `now`: the time of day alone where
/// it is today, else after its day, with no year, since no limit is that far
/// off. Empty where that is past or was not told.
pub fn reset<Tz: TimeZone>(at: &str, now: &DateTime<Tz>) -> String
where
    Tz::Offset: std::fmt::Display,
{
    let zone = now.timezone();
    match DateTime::parse_from_rfc3339(at).map(|at| at.with_timezone(&zone)) {
        Ok(end) if end <= *now => String::new(),
        Ok(end) if end.date_naive() == now.date_naive() => model::clock_time(at, &zone),
        Ok(_) => model::clock(at, &zone),
        Err(_) => String::new(),
    }
}

/// What is said of a wait that ends with nobody's doing, so that nobody
/// nudges it.
pub const BY_ITSELF: &str = "starts by itself";

/// What a bead waits for where its stage's group has no seat free.
pub fn seat_words() -> String {
    format!("waits for a seat, {BY_ITSELF}")
}

pub fn paused_words(group: &str) -> String {
    format!("group {group} is paused")
}

/// A wait in words. A group's goes by how its seats stand now, since the yard
/// logs the wait once, and names the group where they say nothing. `reset` is
/// when a limit resets, empty where that is past or was not told.
pub fn words(wait: &Wait, seats: impl Fn(&str) -> Option<Seats>, reset: &str) -> String {
    match wait.cause {
        Cause::NoRoute => "no route takes it".to_string(),
        Cause::YardPaused => "the yard is paused".to_string(),
        Cause::YardFull => format!("waits for a session to end, {BY_ITSELF}"),
        Cause::Machine => format!("waits for the machine, {BY_ITSELF}"),
        Cause::Condition => format!("waits for its route’s condition, {BY_ITSELF}"),
        Cause::Limits => format!("waits for the usage limits to be read, {BY_ITSELF}"),
        Cause::Usage => match reset.is_empty() {
            true => format!("waits for a usage limit, {BY_ITSELF}"),
            false => format!("waits for a usage limit until {reset}, {BY_ITSELF}"),
        },
        Cause::Group => {
            let now = || wait.groups.iter().map(|group| (group, seats(group)));
            let full = |at: Option<Seats>| matches!(at, Some((limit, Some(taken))) if limit > 0 && taken >= limit);
            if now().any(|(_, at)| full(at)) {
                return seat_words();
            }
            if let Some((group, _)) = now().find(|(_, at)| matches!(at, Some((0, _)))) {
                return paused_words(group);
            }
            match wait.groups.first() {
                Some(group) => format!("waits for group {group}"),
                None => "waits for a group".to_string(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn event(seq: u64, kind: &str, data: Value) -> Event {
        serde_json::from_value(json!({
            "seq": seq, "kind": kind, "bead": "a-1", "actor": "yard", "data": data
        }))
        .unwrap()
    }

    fn said(event: Event, seats: Option<Seats>, reset: &str) -> (String, String) {
        let wait = Wait::of(&event);
        (words(&wait, |_| seats, reset), wait.why)
    }

    /// Each as yardr v0.24.4 logged it.
    #[test]
    fn each_wait_is_said_with_the_yard_s_own_why() {
        let quota = |cause: &str| {
            json!({"cause": cause, "stage": "gate", "reason": "gated passed over (…)",
                "passed": [{"group": "gated", "machine": true,
                    "reason": "machine's load window is 12.3% used, the route asks under 1"}]})
        };
        let load = "gated: machine's load window is 12.3% used, the route asks under 1";
        for cause in ["machine", "machine_held"] {
            assert_eq!(
                said(event(1, "quota_wait", quota(cause)), None, ""),
                (
                    "waits for the machine, starts by itself".into(),
                    load.into()
                )
            );
        }
        let usage = || event(1, "quota_wait", quota("quota"));
        assert_eq!(
            said(usage(), None, "").0,
            "waits for a usage limit, starts by itself"
        );
        assert_eq!(
            said(usage(), None, "14:30").0,
            "waits for a usage limit until 14:30, starts by itself"
        );
        // A device that is not the operator's is told less, and a kind of
        // condition that is not known is not guessed at.
        assert_eq!(
            said(event(1, "quota_wait", json!({"stage": "gate"})), None, ""),
            (
                "waits for its route’s condition, starts by itself".into(),
                String::new()
            )
        );
        let reason = "the limits of gated were not known";
        assert_eq!(
            said(event(1, "limits_wait", json!({"reason": reason})), None, ""),
            (
                "waits for the usage limits to be read, starts by itself".into(),
                reason.into()
            )
        );
        let reason = "no route for stage \"gate\" type \"task\" originator \"ada\"";
        assert_eq!(
            said(event(1, "unrouted", json!({"reason": reason})), None, ""),
            ("no route takes it".into(), reason.into())
        );
    }

    /// The yard's own limit, whose pause nobody but its operator ends. It is
    /// logged after a route was found or a condition met, so the older wait is
    /// over.
    #[test]
    fn a_paused_yard_and_a_full_one_are_two_reasons() {
        let paused = "max_sessions is 0 (paused); the bead starts when the setting is raised";
        let full = "the yard runs as many sessions as max_sessions (1) allows";
        for (reason, words) in [
            (paused, "the yard is paused"),
            (full, "waits for a session to end, starts by itself"),
        ] {
            let capped = event(2, "capped", json!({"stage": "gate", "reason": reason}));
            let mut waits = Waits::default();
            waits.hear(&event(1, "unrouted", json!({"stage": "gate"})));
            waits.hear(&capped);
            assert_eq!(waits.at("a-1", "gate").unwrap().why, reason);
            assert_eq!(said(capped, None, "").0, words);
        }
    }

    #[test]
    fn a_pause_of_the_group_hides_no_wait_that_is_not_for_it() {
        let outlasts =
            |kind: &str, data: Value| Wait::of(&event(1, kind, data)).outlasts_pause("builders");
        assert!(outlasts("unrouted", json!({})));
        assert!(outlasts(
            "capped",
            json!({"reason": "max_sessions is 0 (paused)"})
        ));
        let passed = |group: &str| json!({"cause": "machine", "passed": [{"group": group}]});
        assert!(!outlasts("quota_wait", passed("builders")));
        assert!(outlasts("quota_wait", passed("spares")));
        assert!(!outlasts("limits_wait", json!({})));
    }

    #[test]
    fn a_reset_has_its_day_where_it_is_not_today() {
        let now = |at: &str| DateTime::parse_from_rfc3339(at).unwrap();
        for (at, end, said) in [
            ("2026-12-26T12:00:00Z", "2026-12-26T23:59:00Z", "23:59"),
            (
                "2026-12-26T23:55:00Z",
                "2026-12-27T00:13:00Z",
                "27 Dec 00:13",
            ),
            ("2026-12-27T00:05:00Z", "2026-12-27T00:13:00Z", "00:13"),
            // The day is the reader's own, and a new year is not named.
            (
                "2026-12-26T23:30:00+01:00",
                "2026-12-26T23:13:00Z",
                "27 Dec 00:13",
            ),
            (
                "2026-12-30T12:00:00Z",
                "2027-01-02T09:00:00Z",
                "2 Jan 09:00",
            ),
            ("2026-12-26T12:00:00Z", "2026-12-26T12:00:00Z", ""),
            ("2026-12-26T12:00:00Z", "", ""),
        ] {
            assert_eq!(reset(end, &now(at)), said, "{end} at {at}");
        }
    }

    /// The wait was logged once, and what the group is now may be another.
    #[test]
    fn a_group_s_wait_goes_by_how_its_seats_stand_now() {
        let why = "group script runs as many sessions as its limit (1) allows";
        let of = |seats| {
            let data = json!({"groups": [{"group": "script", "reason": why}], "reason": why});
            said(event(1, "group_wait", data), seats, "")
        };
        let words = |words: &str| (words.to_string(), why.to_string());
        assert_eq!(
            of(Some((1, Some(1)))),
            words("waits for a seat, starts by itself")
        );
        assert_eq!(of(Some((0, None))), words("group script is paused"));
        assert_eq!(of(Some((2, Some(1)))), words("waits for group script"));
        assert_eq!(of(None), words("waits for group script"));
    }

    #[test]
    fn the_newest_word_of_a_bead_stands_and_only_at_its_stage() {
        let wait = |seq| event(seq, "unrouted", json!({"stage": "gate"}));
        let mut waits = Waits::default();
        waits.hear(&wait(5));
        assert!(waits.at("a-1", "gate").is_some());
        assert!(waits.at("a-1", "review").is_none());
        assert!(waits.at("a-2", "gate").is_none());
        // What is read of the past does not stand over what came since.
        waits.hear(&event(9, "claimed", json!({"stage": "gate"})));
        waits.hear(&wait(7));
        assert!(waits.at("a-1", "gate").is_none());
        waits.hear(&wait(12));
        assert!(waits.at("a-1", "gate").is_some());
        // No other event ends it.
        waits.hear(&event(13, "noted", json!({})));
        assert!(waits.at("a-1", "gate").is_some());
        for kind in ["advanced", "closed"] {
            let mut waits = waits.clone();
            waits.hear(&event(14, kind, json!({})));
            assert!(waits.at("a-1", "gate").is_none(), "{kind}");
        }
    }
}
