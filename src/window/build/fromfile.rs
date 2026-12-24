//! From File… in Build's panel: a Markdown file of this machine gives the
//! picked stage its instructions, or the group that works it its prompt. The
//! file is chosen in the system's picker or dropped on the text it is for
//! (anywhere else on the panel it is for the instructions), and is read here,
//! never by the yard. Its text opens in the window's one editor, at its
//! review: Back to Edit, the gate and Save are that editor's
//! (`src/window/stagefile.rs`), and nothing is written before them. A file
//! that is no such text is refused at the section it was for.
use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};

use gpui::{BoxShadow, ExternalPaths, PathPromptOptions};

use super::*;

/// The button's words.
pub(super) const FROM_FILE: &str = "From File…";

/// What it says under the pointer: a drop has no button to be found by.
const FROM_FILE_TIP: &str = "Choose a Markdown file, or drop one here";

/// The largest file taken for a stage's instructions, or for a prompt that is
/// a repository's own file. They are a page or two; a file past this was
/// chosen by mistake.
const INSTRUCTIONS_MOST: u64 = 64 * 1024;

/// Which text of the panel a file is for: the stage's instructions, or with a
/// group the prompt of that group, which works the stage.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FileFor {
    pub(crate) stage: StageAt,
    pub(crate) group: Option<String>,
}

/// The text of the Markdown file at `path`, as the editor has it: at the most
/// `most` bytes of UTF-8 with something in it, its line breaks the window's
/// and no mark of its encoding before it. Else why it is not taken.
pub(crate) fn read_markdown(path: &Path, most: u64) -> Result<String, String> {
    let name = path.file_name().unwrap_or(path.as_os_str());
    let name = name.to_string_lossy();
    let markdown = (path.extension().and_then(|kind| kind.to_str())).is_some_and(|kind| {
        ["md", "markdown"]
            .iter()
            .any(|known| kind.eq_ignore_ascii_case(known))
    });
    if !markdown {
        return Err(format!("{name} is no Markdown file (.md)."));
    }
    let unread = |err: std::io::Error| format!("{name} could not be read: {err}.");
    // Asked before it is opened: opening a pipe waits for its writer.
    if !fs::metadata(path).map_err(unread)?.is_file() {
        return Err(format!("{name} is no file."));
    }
    let mut bytes = Vec::new();
    // One byte past the bound tells a file that is too large, however large.
    fs::File::open(path)
        .and_then(|file| file.take(most + 1).read_to_end(&mut bytes))
        .map_err(unread)?;
    if bytes.len() as u64 > most {
        return Err(format!(
            "{name} is larger than {} KB, the most this text may have.",
            most / 1024
        ));
    }
    let text = String::from_utf8(bytes).map_err(|_| format!("{name} is not UTF-8 text."))?;
    let text = model::line_breaks(text.strip_prefix('\u{feff}').unwrap_or(&text));
    if model::holds_controls(&text) {
        return Err(format!("{name} holds control characters."));
    }
    if text.trim().is_empty() {
        return Err(format!("{name} is empty."));
    }
    Ok(text)
}

impl Footplate {
    /// From File… beside the text `to`: off while nothing may be opened over
    /// the line on screen.
    pub(super) fn file_button(
        &self,
        selector: &str,
        to: FileFor,
        cx: &mut Context<Self>,
    ) -> Button {
        let id = format!("{selector} file");
        let button = ui::button_bezel(id.clone(), FROM_FILE)
            .disabled(self.line_stale() || self.repo_reading(&to.stage))
            .on_click(
                cx.listener(move |this, _, window, cx| this.choose_file(to.clone(), window, cx)),
            );
        ui::tipped(button, &id, ui::tip_words(FROM_FILE_TIP))
    }

    /// `read`, a text of the panel, taking a file dropped on it, which it
    /// says by lighting up while one is held over it; and under it why the
    /// last one was not taken.
    pub(super) fn takes_file(
        &self,
        read: Div,
        selector: &str,
        to: FileFor,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let said = (self.build_file_said.as_ref())
            .filter(|(of, _)| *of == to)
            .map(|(_, why)| fault_line(&format!("{selector} file said"), why.clone(), palette));
        read.children(said)
            .rounded(px(RADIUS_CONTROL))
            .drag_over::<ExternalPaths>(move |style, _, _, _| {
                style.bg(palette.tint).shadow(vec![
                    BoxShadow::new(px(0.), px(0.), palette.accent.into()).spread_radius(px(2.)),
                ])
            })
            .on_drop(cx.listener(move |this, files: &ExternalPaths, window, cx| {
                this.take_files(to.clone(), files.paths().to_vec(), window, cx)
            }))
    }

    /// Asks the system for the file. One left without a choice does nothing,
    /// and so does one chosen once another yard is open, which may have a
    /// flow and a stage of the same names.
    fn choose_file(&mut self, to: FileFor, window: &mut Window, cx: &mut Context<Self>) {
        self.build_file_said = None;
        cx.notify();
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Open".into()),
        });
        let session = self.session;
        cx.spawn_in(window, async move |this, cx| {
            let Ok(chosen) = chosen.await else {
                return;
            };
            this.update_in(cx, |this, window, cx| match chosen {
                _ if this.session != session => {}
                Ok(Some(paths)) => this.take_files(to, paths, window, cx),
                Ok(None) => {}
                // A Linux desktop with no portal has no picker.
                Err(err) => this.file_refused(to, format!("No file could be chosen: {err}."), cx),
            })
            .ok();
        })
        .detach();
    }

    /// The files chosen or dropped for `to`: the one there is is read off the
    /// window's thread, and its text opens in the editor's review, where the
    /// person is still at the flow it is for.
    pub(super) fn take_files(
        &mut self,
        to: FileFor,
        paths: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.build_file_said = None;
        cx.notify();
        let [path] = paths.as_slice() else {
            return self.file_refused(to, "Give one Markdown file at a time.".into(), cx);
        };
        let most = match self.file_most(&to) {
            Ok(most) => most,
            Err(why) => return self.file_refused(to, why, cx),
        };
        let (path, session) = (path.clone(), self.session);
        cx.spawn_in(window, async move |this, cx| {
            let read = cx
                .background_executor()
                .spawn(async move { read_markdown(&path, most) })
                .await;
            this.update_in(cx, |this, window, cx| {
                if this.session != session || !this.opens_in_view(&to.stage) {
                    return;
                }
                // The line may have been read again meanwhile: what the text
                // is held to is what stands now.
                let opened = read.and_then(|text| {
                    this.file_most(&to)?;
                    match &to.group {
                        None => this.propose_stage_file(to.stage.clone(), text, window, cx),
                        Some(group) => {
                            this.propose_prompt(&to.stage.depot, group, text, window, cx)
                        }
                    }
                    Ok(())
                });
                if let Err(why) = opened {
                    this.file_refused(to, why, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    fn file_refused(&mut self, to: FileFor, why: String, cx: &mut Context<Self>) {
        self.build_file_said = Some((to, why));
        cx.notify();
    }

    /// How large a file may be for `to`, or why that text takes none now.
    fn file_most(&self, to: &FileFor) -> Result<u64, String> {
        let reading = || "The line is being read again. Give the file again in a moment.";
        if self.line_stale() {
            return Err(reading().into());
        }
        let (flow, stage) = (self
            .stage_flow_read(&to.stage)
            .zip(self.stage_read(&to.stage)))
        .ok_or_else(reading)?;
        let Some(name) = &to.group else {
            // An Edit of it is on its way, or the file given before this one.
            if self.repo_reading(&to.stage) {
                return Err(
                    "The stage file is being read. Give the file again in a moment.".into(),
                );
            }
            let source = model::line_stage_source(flow);
            return match source.editable() {
                true => Ok(INSTRUCTIONS_MOST),
                false => Err("This flow’s files are not changed here.".into()),
            };
        };
        let group = (stage.route.as_ref())
            .and_then(|route| route.chain.first())
            .filter(|group| group.name == *name)
            .ok_or_else(|| format!("{name} does not work this stage now."))?;
        match &group.prompt {
            Some(prompt) if model::prompt_is_role_file(prompt) => Ok(INSTRUCTIONS_MOST),
            Some(prompt) if model::prompt_editable(prompt) => Ok(model::PROMPT_MOST as u64),
            Some(_) => Err("This prompt is not changed here.".into()),
            None if self.adds_prompts() => Ok(model::PROMPT_MOST as u64),
            None => Err("A first prompt is set on the yard’s machine.".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file is taken by what it is and not by its name alone: Markdown of
    /// UTF-8 with something in it, up to the bound and no byte past it.
    #[test]
    fn a_markdown_file_is_read_and_anything_else_refused() {
        let dir = tempfile::tempdir().unwrap();
        let read = |name: &str, bytes: &[u8]| {
            let path = dir.path().join(name);
            fs::write(&path, bytes).unwrap();
            read_markdown(&path, 1024)
        };
        let full = "x".repeat(1024);
        for (name, bytes, text) in [
            ("a.md", "Build it.\n".as_bytes(), "Build it.\n"),
            ("B.MD", "Größe\tzählt".as_bytes(), "Größe\tzählt"),
            ("c.markdown", b"\xef\xbb\xbfOne\r\ntwo\r", "One\ntwo\n"),
            ("full.md", full.as_bytes(), &full),
        ] {
            assert_eq!(read(name, bytes).as_deref(), Ok(text), "{name}");
        }
        let over = "x".repeat(1025);
        for (name, bytes, why) in [
            (
                "a.txt",
                b"text".as_slice(),
                "a.txt is no Markdown file (.md).",
            ),
            ("md", b"text", "md is no Markdown file (.md)."),
            (
                "over.md",
                over.as_bytes(),
                "over.md is larger than 1 KB, the most this text may have.",
            ),
            ("latin.md", b"Gr\xf6sse", "latin.md is not UTF-8 text."),
            ("nul.md", b"a\0b", "nul.md holds control characters."),
            ("blank.md", b" \n\n", "blank.md is empty."),
        ] {
            assert_eq!(read(name, bytes), Err(why.to_string()), "{name}");
        }
        fs::create_dir(dir.path().join("folder.md")).unwrap();
        assert_eq!(
            read_markdown(&dir.path().join("folder.md"), 1024),
            Err("folder.md is no file.".to_string())
        );
        let gone = read_markdown(&dir.path().join("gone.md"), 1024).unwrap_err();
        assert!(gone.starts_with("gone.md could not be read: "), "{gone}");
    }
}
