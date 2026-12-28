//! The rail's bits and what leaves the window: the images a mail
//! names, the web view's probes, and the calls that post a draft or
//! a note.

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::{FocusHandle, Image, ImageFormat, Pixels, Point, Task};

use super::state::YardIdentity;
use crate::api::{self, BlobFile, BlobRef, Client, Reach};
use crate::draft::{self, Answering, Attachment};
use crate::model::{self, Target};

/// An image a mail or a note names, by its hash.
pub(crate) enum Picture {
    /// The yard is asked for it.
    Asked,
    Here(Arc<Image>),
    /// Why there is none to show, in a line, and the wait to ask again
    /// where what failed passes. The wait is the failure's own: it ends
    /// with this entry, so an image that is dropped or asked for anew has
    /// no older wait that asks beside it.
    Not {
        why: String,
        again: Option<Task<()>>,
    },
}

/// What became of a file that Play or Open hands to the system, by its hash,
/// once one of them or Save was pressed on its row.
#[derive(Debug, PartialEq)]
pub(crate) enum SavedCopy {
    /// The yard is asked for it, or it is being written.
    Fetching,
    /// Where it was written, under a name the system may be asked to open
    /// (`save::is_mp4` for a film, `save::opens` for a mail's file).
    Saved(PathBuf),
    /// Where it was written, but not to be opened: its bytes are not of its
    /// type (`save::holds`). Kept so that a second press says so again and
    /// writes no second copy.
    NotOpened(PathBuf),
}

impl Picture {
    /// What the yard answered for the image `hash`.
    pub(crate) fn of(hash: &str, answer: api::Result<Option<Vec<u8>>>) -> Picture {
        let short = hash.get(..8).unwrap_or(hash);
        let not = |why: String| Picture::Not { why, again: None };
        match answer {
            Ok(Some(bytes)) => {
                match model::image_type(&bytes).and_then(ImageFormat::from_mime_type) {
                    Some(format) => Picture::Here(Arc::new(Image::from_bytes(format, bytes))),
                    None => not(format!(
                        "image {short}: neither a PNG nor a JPEG, and not shown"
                    )),
                }
            }
            Ok(None) => not(format!("image {short}: the yard no longer has it")),
            Err(err) => not(format!("image {short}: {err}")),
        }
    }
}

/// A text an ask's card shows in place, by its hash.
pub(crate) enum AskText {
    /// The yard is asked for it.
    Asked,
    /// Its first [`model::ASK_TEXT_MAX`] bytes as letters, and whether
    /// the file has more.
    Here { text: String, cut: bool },
    /// The yard answered no text: the card offers the file as a link.
    Not,
}

impl AskText {
    /// What the yard answered for a text.
    pub(crate) fn of(answer: api::Result<Option<Vec<u8>>>) -> AskText {
        match answer {
            Ok(Some(bytes)) => {
                let (text, cut) = model::ask_text(&bytes);
                AskText::Here { text, cut }
            }
            _ => AskText::Not,
        }
    }
}

/// The image shown full size over the window: its hash, its bytes for
/// the line while they are not there yet, the name its file was sent with
/// (empty where it had none) for a save, what a save from this view last
/// said, and the focus to give back when it shuts.
pub(crate) struct ImageOpen {
    pub(crate) hash: String,
    pub(crate) bytes: u64,
    pub(crate) name: String,
    /// The line a save from this view left, which the view draws itself:
    /// it stands over the panes where the window's `notice` is drawn, and
    /// dims them past reading. Empty before a save.
    pub(crate) said: String,
    pub(crate) back: Option<FocusHandle>,
    /// The pictures of the ask it is one of, in the card's order
    /// ([`model::ask_pictures`]), which the arrows step through, and its
    /// place in them. Empty for a mail's and a note's, which open alone.
    pub(crate) among: Rc<[BlobRef]>,
    pub(crate) at: usize,
}

impl ImageOpen {
    /// Whether there is another picture to step to.
    pub(crate) fn steps(&self) -> bool {
        self.among.len() > 1
    }

    /// Shows the picture after this one, or before it, and says whether one
    /// stands there: at either end it stays. What a save said was of the
    /// picture that goes.
    pub(crate) fn step(&mut self, forward: bool) -> bool {
        let at = match forward {
            true => Some(self.at + 1),
            false => self.at.checked_sub(1),
        };
        let Some((at, file)) = at.and_then(|at| Some((at, self.among.get(at)?))) else {
            return false;
        };
        self.at = at;
        self.hash = file.hash.clone();
        self.bytes = file.bytes;
        self.name = file.name.clone();
        self.said.clear();
        true
    }
}

/// The menu a right press on a picture opens, which offers to save it: the
/// picture's hash and the name its file was sent with, and where the pointer
/// stood, in the window's pixels.
pub(crate) struct PictureMenu {
    pub(crate) hash: String,
    pub(crate) name: String,
    pub(crate) at: Point<Pixels>,
}

/// What a probe of the web view or the sandbox origin was asked of: the
/// yard it was asked for, and the address it was asked at. Asked once per
/// yard and address; the answer stands until the yard or the address
/// changes.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Probe {
    pub(crate) yard: YardIdentity,
    pub(crate) base: String,
}

/// Whether the web view answers at the shown yard's base address: a page
/// carries Open when it does, how to start it when it does not, and that
/// it is behind a login when it answers one the browser cannot pass.
/// Asked once per yard and address while it answers; a "no" is asked
/// again on a timer while a file's or page's row is drawn. Switching
/// yards asks again.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ViewUp {
    /// No probe has gone for the yard's address.
    Unknown,
    /// A probe is underway for the yard and the address.
    Asked(Probe),
    /// The address answered, was refused a login, or did not answer.
    Answered(Probe, Reach),
}

/// How long a "no" from the web view or the sandbox origin, a refusal
/// included, stands before it is asked again: a view started after the
/// first probe is found without a restart.
pub(crate) const PROBE_AGAIN: Duration = Duration::from_secs(10);

/// The sandbox origin's base address for the settings: the run base
/// where one is set, else the web view's host on the sandbox port.
/// None where neither reads as an address.
pub(crate) fn run_address_of(run_base: &str, web_view: &str) -> Option<api::Address> {
    if run_base.trim().is_empty() {
        api::Address::parse_view(web_view)
            .ok()
            .map(|view| view.run_base())
    } else {
        api::Address::parse_run(run_base).ok()
    }
}

/// How the web view or the sandbox origin answers at `address`. The origin
/// is asked as the view is, so one on this machine that answers the edge's
/// login is as little the browser's to open. A test asks none of the usual
/// ones, the web view's and the sandbox origin's on this machine: the
/// person's own may be running there, and where none is, Windows refuses
/// the connection only after two seconds (it sends the first packet
/// again). A test's executor runs the probe on the test's own thread, and a
/// window that lists this machine's yard with no view of its own, as
/// `Footplate::new` makes every one, asks both: four seconds. What a test
/// stands up itself is asked as ever.
pub(crate) fn reaches(address: &api::Address) -> Reach {
    reaches_with(address, api::Address::answers)
}

fn reaches_with(address: &api::Address, answer: impl FnOnce(&api::Address) -> Reach) -> Reach {
    #[cfg(test)]
    if let Ok(view) = api::Address::parse_view(crate::settings::WEB_VIEW)
        && (address.is(&view) || address.is(&view.run_base()))
    {
        return Reach::Down;
    }
    answer(address)
}

/// Who the web view at `address` acts as ([`api::Address::view_as`]),
/// with the usual view on this machine asked by no test, as [`reaches`]
/// asks none.
pub(crate) fn acts_as(address: &api::Address) -> Option<String> {
    #[cfg(test)]
    if let Ok(view) = api::Address::parse_view(crate::settings::WEB_VIEW)
        && address.is(&view)
    {
        return None;
    }
    address.view_as()
}

/// A draft that did not go: all of it, to be put back, the letter it
/// answered with it, the attachment that kept it, if it was one, and why.
/// `no_replies` where the yard has no call for a reply: the letter is then
/// not named again, and what is back goes as a letter.
pub(crate) struct Unsent {
    pub(crate) text: String,
    pub(crate) files: Vec<Attachment>,
    pub(crate) answering: Option<Answering>,
    pub(crate) at: Option<u64>,
    pub(crate) why: String,
    pub(crate) no_replies: bool,
}

/// A note that did not go: the words and the files, to be put back, with
/// the file that kept it, if it was one, and why. `lost` where the call
/// that carried it ended with no answer, so the yard may have taken it all
/// the same.
pub(crate) struct UnsentNote {
    pub(crate) words: String,
    pub(crate) files: Vec<Attachment>,
    pub(crate) at: Option<u64>,
    pub(crate) why: String,
    pub(crate) lost: bool,
}

/// Why a file did not reach the yard, in the words the draft marks it with:
/// the yard's own, or, for a whole file that the edge would not carry (a
/// yard from before `PutBlobPart`), footplate's, which name the file's size.
fn put_refused(err: &api::Error, bytes: usize) -> String {
    if err.too_large() {
        model::over_edge(bytes)
    } else {
        err.to_string()
    }
}

/// Sends a draft as one mail from `me`: `PutBlob` for each file in the
/// order attached, then `Mail` with the text and the hashes they answered,
/// each with its base name, `MailPeer` to one of a linked yard, `ReplyMail`
/// to a letter that is answered. The cap
/// and the count are asked for first, so that a file over the cap is
/// refused in footplate's words and none travels, and more than the letter
/// carries is refused whole. Whether the link carries a file is the yard's
/// to say: it refuses the mail when not, in its words. `on` is the line of
/// what the window showed as the mail was written (`Footplate::rail_on`),
/// which `Mail` carries and the other two do not; empty where no window
/// wrote it, as a spoken request. Answers the files as the yard has them,
/// or the attachment that kept the mail, if it was one, why, and whether
/// the yard is one from before `ReplyMail`.
pub(crate) fn post(
    client: &Client,
    me: &str,
    target: &Target,
    text: &str,
    files: &[Attachment],
    on: &str,
) -> Result<Vec<BlobRef>, (Option<u64>, String, bool)> {
    let said = |err: api::Error| (None, err.to_string(), false);
    let mut blobs = Vec::with_capacity(files.len());
    if !files.is_empty() {
        let settings = client.settings().map_err(said)?;
        if files.len() as u64 > settings.files_cap() {
            let why = draft::over_count(files.len(), settings.files_cap());
            return Err((None, why, false));
        }
        let cap = settings.blob_cap();
        if let Some((file, why)) = files
            .iter()
            .find_map(|a| Some((a, model::over_cap_for(&a.bytes, a.bytes.len(), cap)?)))
        {
            return Err((Some(file.id), why, false));
        }
        for file in files {
            let blob = client
                .put_blob(&file.bytes)
                .map_err(|err| (Some(file.id), put_refused(&err, file.bytes.len()), false))?;
            blobs.push(blob);
        }
    }
    let carried: Vec<BlobFile> = files
        .iter()
        .zip(&blobs)
        .map(|(file, blob)| BlobFile {
            hash: blob.hash.clone(),
            name: file.name.clone(),
        })
        .collect();
    match target {
        Target::Crew(name) => client.mail(name, text, me, &carried, on).map_err(said)?,
        Target::Peer { name, peer } => {
            client
                .mail_peer(name, peer, text, me, &carried)
                .map_err(said)?;
        }
        Target::Reply { seq, .. } => client.reply_mail(*seq, text, me, &carried).map_err(
            |err| match model::reply_too_old(&err) {
                true => (None, model::REPLY_TOO_OLD.to_string(), true),
                false => said(err),
            },
        )?,
    }
    Ok(blobs)
}

/// Sends the words as one note on `bead` from `me`: `PutBlob` for each
/// file in the order attached, then `AddNote` with the text and the hashes
/// they answered, each with its base name. The cap and the count are asked
/// for first, so that a file over the cap is refused in footplate's words
/// and none travels, and more than the note carries is refused whole. A
/// yard from before notes carried files takes the blobs and refuses the
/// note: that is said as what it is. Answers the attachment that kept the
/// note, if it was one, why, and whether the call that carried the note
/// ended with no answer (which only `AddNote` itself can: a blob alone is
/// no note).
pub(crate) fn post_note(
    client: &Client,
    me: &str,
    bead: &str,
    words: &str,
    files: &[Attachment],
) -> Result<(), (Option<u64>, String, bool)> {
    let said = |err: api::Error| (None, err.to_string(), false);
    let mut carried = Vec::with_capacity(files.len());
    if !files.is_empty() {
        let settings = client.settings().map_err(said)?;
        if files.len() as u64 > settings.files_cap() {
            return Err((
                None,
                draft::note_over_count(files.len(), settings.files_cap()),
                false,
            ));
        }
        let cap = settings.blob_cap();
        if let Some((file, why)) = files
            .iter()
            .find_map(|a| Some((a, model::over_cap_for(&a.bytes, a.bytes.len(), cap)?)))
        {
            return Err((Some(file.id), why, false));
        }
        for file in files {
            let blob = client
                .put_blob(&file.bytes)
                .map_err(|err| (Some(file.id), put_refused(&err, file.bytes.len()), false))?;
            carried.push(BlobFile {
                hash: blob.hash,
                name: file.name.clone(),
            });
        }
    }
    client.add_note(bead, words, me, &carried).map_err(|err| {
        if model::note_files_too_old(&err) {
            (
                None,
                "this yard's yardr is too old for a note with a file".to_string(),
                false,
            )
        } else {
            (None, err.to_string(), model::answer_lost(&err))
        }
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_only_the_usual_test_addresses() {
        let view = api::Address::parse_view(crate::settings::WEB_VIEW).unwrap();
        for address in [view.clone(), view.run_base()] {
            let mut asked = false;
            assert_eq!(
                reaches_with(&address, |_| {
                    asked = true;
                    Reach::Up
                }),
                Reach::Down
            );
            assert!(!asked);
        }

        let other = api::Address::parse_view("http://127.0.0.1:8792/").unwrap();
        let mut asked = false;
        assert_eq!(
            reaches_with(&other, |_| {
                asked = true;
                Reach::Up
            }),
            Reach::Up
        );
        assert!(asked);
    }
}
