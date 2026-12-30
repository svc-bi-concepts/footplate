//! Whether a newer footplate is out: what yardr.dev names newest, how that
//! compares with the footplate that runs, and when to ask again. One small
//! file of the site is read, and one field of it; nothing is downloaded or
//! installed. The section, the dot and the hour's timer are
//! `src/window/updates.rs`'s.

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use semver::Version;
use serde::{Deserialize, Serialize};

use crate::api::Address;
use crate::fetch::{self, SITE};

/// Where the site says which release is newest, and the most that is read of
/// it: a file of some 2 kB.
const LATEST_AT: &str = "/releases/footplate/latest.json";
const LATEST_MOST: u64 = 64 * 1024;

/// How long an answer stands before the window asks again by itself, and how
/// often it looks whether that has passed. The look is hourly and not one
/// long wait, so that a machine that slept checks soon after it wakes.
pub const EVERY: Duration = Duration::from_secs(24 * 60 * 60);
pub const WAKE: Duration = Duration::from_secs(60 * 60);

/// The last answer: the version the site named, with no `v`, and when, in
/// seconds since 1970. It is kept, so that the dot stands from the first
/// frame of a start with no network.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Seen {
    pub version: String,
    pub at: u64,
}

/// What a check reaches outside the window with. A test stands in for each.
#[derive(Clone)]
pub struct Checks {
    /// Whether the window checks by itself and keeps the answer in its
    /// settings. A debug build does neither: it asks when a person presses,
    /// and has the answer for that run.
    pub by_itself: bool,
    /// Asks which version is newest, or says in a sentence why it cannot. It
    /// waits for the network, so it is no call for the window's thread.
    pub ask: Arc<dyn Fn() -> Result<Version, String> + Send + Sync>,
    /// The time, in seconds since 1970: an answer's age outlives a run.
    pub now: Rc<dyn Fn() -> u64>,
}

impl Checks {
    /// This machine's.
    pub fn real() -> Checks {
        Checks {
            by_itself: !cfg!(debug_assertions),
            // Tests reach no site: one that checks gives the answer.
            ask: Arc::new(|| match cfg!(test) {
                true => Err("no network in a test".to_string()),
                false => latest(),
            }),
            now: Rc::new(|| chrono::Utc::now().timestamp().max(0) as u64),
        }
    }
}

/// The footplate that runs.
pub fn installed() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).expect("Cargo holds the version to semver")
}

/// The newest release, as the site names it now.
fn latest() -> Result<Version, String> {
    let site = Address::parse(SITE).map_err(|why| why.to_string())?;
    let bytes = fetch::get(&site, LATEST_AT, LATEST_MOST)
        .map_err(|refusal| format!("{}.", refusal.cause()))?;
    named(&bytes)
}

/// The version `latest` names. The refusal quotes nothing of the file.
fn named(latest: &[u8]) -> Result<Version, String> {
    #[derive(Deserialize)]
    struct Latest {
        version: String,
    }
    serde_json::from_slice::<Latest>(latest)
        .ok()
        .and_then(|latest| plain(latest.version.strip_prefix('v')?))
        .ok_or_else(|| format!("{SITE}{LATEST_AT} names no version footplate can read."))
}

/// `text` as `<major>.<minor>.<patch>` and nothing more: a release has no
/// suffix, so one with a suffix is none.
fn plain(text: &str) -> Option<Version> {
    Version::parse(text)
        .ok()
        .filter(|version| version.pre.is_empty() && version.build.is_empty())
}

/// The version `seen` names where it is newer than `installed`. An older or
/// equal one is none: there is nothing to go to.
pub fn newer(seen: Option<&Seen>, installed: &Version) -> Option<Version> {
    plain(&seen?.version).filter(|version| version > installed)
}

/// Whether to ask again at `now`: nothing was ever answered, or the last
/// answer is [`EVERY`] old. An answer from ahead of the clock says the clock
/// was moved, and its age is not known, so that is asked again as well.
pub fn due(seen: Option<&Seen>, now: u64) -> bool {
    seen.and_then(|seen| now.checked_sub(seen.at))
        .is_none_or(|age| age >= EVERY.as_secs())
}

/// The page with the release notes of `version`.
pub fn notes(version: &Version) -> String {
    format!("https://github.com/yardr-dev/footplate/releases/tag/v{version}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(version: &str, at: u64) -> Seen {
        Seen {
            version: version.to_string(),
            at,
        }
    }

    #[test]
    fn the_version_is_read_as_a_release_names_it_and_only_a_newer_one_counts() {
        let installed = Version::new(0, 12, 0);
        // What the file says, the version read, and whether it is newer.
        for (file, read, counts) in [
            (r#"{"version": "v0.13.0"}"#, Some("0.13.0"), true),
            (r#"{"version": "v0.12.1", "at": 3}"#, Some("0.12.1"), true),
            // Numbers and not letters are compared.
            (r#"{"version": "v0.100.0"}"#, Some("0.100.0"), true),
            (r#"{"version": "v0.12.0"}"#, Some("0.12.0"), false),
            (r#"{"version": "v0.9.0"}"#, Some("0.9.0"), false),
            (r#"{"version": "0.13.0"}"#, None, false),
            (r#"{"version": "v0.13"}"#, None, false),
            (r#"{"version": "v0.13.0-rc.1"}"#, None, false),
            (r#"{"version": "v0.13.0+1"}"#, None, false),
            (r#"{"version": "v0.13.0/../x"}"#, None, false),
            (r#"{"version": "newest"}"#, None, false),
            (r#"{"version": 13}"#, None, false),
            (r#"{}"#, None, false),
            ("<html>", None, false),
            ("", None, false),
        ] {
            let version = named(file.as_bytes());
            assert_eq!(
                version.as_ref().ok().map(Version::to_string).as_deref(),
                read,
                "{file}"
            );
            match version {
                Ok(version) => {
                    let kept = seen(&version.to_string(), 0);
                    assert_eq!(
                        newer(Some(&kept), &installed),
                        counts.then_some(version),
                        "{file}"
                    );
                }
                Err(why) => assert_eq!(
                    why,
                    "https://yardr.dev/releases/footplate/latest.json names no version footplate can read."
                ),
            }
        }
        // Nothing answered yet, and a settings file edited by hand.
        assert_eq!(newer(None, &installed), None);
        assert_eq!(newer(Some(&seen("v0.13.0", 0)), &installed), None);
        assert_eq!(newer(Some(&seen("soon", 0)), &installed), None);
        assert_eq!(
            notes(&Version::new(0, 13, 0)),
            "https://github.com/yardr-dev/footplate/releases/tag/v0.13.0"
        );
    }

    #[test]
    fn an_answer_stands_for_a_day() {
        let day = EVERY.as_secs();
        let last = seen("0.12.0", 1_000_000);
        assert!(due(None, 0));
        assert!(!due(Some(&last), last.at));
        assert!(!due(Some(&last), last.at + day - 1));
        assert!(due(Some(&last), last.at + day));
        // The clock was moved back.
        assert!(due(Some(&last), last.at - 1));
    }
}
