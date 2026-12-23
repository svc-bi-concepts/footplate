//! Which yard the window opens: one of this machine, by its socket, or one
//! at an address, as a device of its user. The environment names the one
//! yard of a run, else the settings list several and say which is open. A
//! device's token is kept in a file only its user reads, one for each yard
//! and never in the settings; the yard gives it for a pairing code. Windows
//! has no yard of this machine: it opens a yard at an address alone.

use std::fs;
use std::io::{self, Write};
#[cfg(unix)]
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::api::{self, Address, Client};
use crate::e2e;
use crate::settings::{self, Settings};

/// The file beside the settings that holds the token of the device of the
/// yard the environment names, and of the one yard of a settings file from
/// before there were several.
pub const TOKEN_FILE: &str = "yard.token";

/// The file beside the settings that holds the voice key: the person's
/// own OpenAI key, typed in the settings' Voice section. Never in the
/// settings file, as a device's token never is.
pub const VOICE_KEY_FILE: &str = "voice.key";

/// What is said where a token's file would be beside the settings and
/// there are none.
const NO_HOME: &str = "There is no home directory to keep this device's token in. Name a file for it: FOOTPLATE_TOKEN_FILE";

/// What is said of a yard of this machine where this system has none.
#[cfg(not(unix))]
const NO_NEAR_YARD: &str = "This system has no yard of its own, and footplate reaches a yard of this machine by a socket on a Mac or on Linux only. Pair with a yard at an address: its operator opens a code with yardr user device pair <user> <device>.";

/// Marks a token file that footplate wrote after a pairing. A token from
/// elsewhere may have the same first line, but removing a yard must not
/// remove that file.
const FOOTPLATE_TOKEN: &str = "!footplate-token-v1";

/// Marks a session file that footplate wrote after signing in: a token
/// file's marker never stands in one, and this one never in a token's.
const FOOTPLATE_SESSION: &str = "!footplate-session-v1";

/// Marks a voice key file that footplate wrote from the settings: a
/// token or session file's marker never stands in one, and this one
/// never in a token's or a session's, so neither is ever taken for the
/// voice key.
const FOOTPLATE_VOICE: &str = "!footplate-voice-v1";

/// Marks a channel key file that footplate wrote at a sealed pairing:
/// the device's channel private key for one yard, with the yard's
/// channel public key it pinned under it.
const FOOTPLATE_CHANNEL: &str = "!footplate-channel-v1";

/// What the environment says of the yard, read once when footplate starts.
#[derive(Debug, Clone, Default)]
pub struct Env {
    /// `FOOTPLATE_YARD`: the address of a yard. The window is of that one
    /// yard then, whatever the settings list.
    pub yard: Option<String>,
    /// `FOOTPLATE_TOKEN_FILE`: the file the token of the device of
    /// `FOOTPLATE_YARD`'s yard is read from, and written to by a pairing.
    /// It wins over the file beside the settings, and without
    /// `FOOTPLATE_YARD` it says nothing: a yard of the settings has its
    /// own file, and the environment's is never lent to one.
    pub token_file: Option<PathBuf>,
    /// The socket of this machine's yard.
    pub socket: PathBuf,
}

impl Env {
    pub fn read() -> Env {
        let set = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty());
        Env {
            yard: set("FOOTPLATE_YARD").map(|yard| yard.to_string_lossy().into_owned()),
            token_file: set("FOOTPLATE_TOKEN_FILE").map(PathBuf::from),
            socket: api::socket_path(),
        }
    }

    /// The address of the yard at an address that is opened: the
    /// environment's, else that of the yard the settings open, where that
    /// is a far one. None is a yard of this machine.
    pub fn address<'a>(&'a self, set: &'a Settings) -> Option<&'a str> {
        let opened = set.opened();
        let far = opened.is_far().then_some(opened.address.as_str());
        self.yard.as_deref().or(far)
    }

    /// The file the token of the yard the environment names is in: the
    /// environment's, else the one beside the settings, where there are
    /// settings.
    pub fn token_file(&self, settings: Option<&Path>) -> Option<PathBuf> {
        self.token_file
            .clone()
            .or_else(|| Some(settings?.with_file_name(TOKEN_FILE)))
    }

    /// The file the token of the far yard called `name` is in, or of the
    /// yard the environment names where it names one: where it is read
    /// from, and where a pairing writes it. Two yards of a list edited by
    /// hand that have one file between them are refused, both, until their
    /// files differ.
    pub fn token_of(
        &self,
        set: &Settings,
        name: &str,
        settings: Option<&Path>,
    ) -> Result<PathBuf, String> {
        if let Some(env_yard) = self.yard.as_deref() {
            let file = self.token_file(settings).ok_or(NO_HOME.to_string())?;
            let address = Address::parse(env_yard)?;
            if let Some(settings_file) = settings {
                if same_file(&file, settings_file) {
                    return Err(format!(
                        "The environment's token file {} is the file the settings are kept in, and cannot be used for a token.",
                        file.display()
                    ));
                }
                for listed in set.yards.iter().filter(|yard| yard.is_far()) {
                    let Ok(listed_file) = token_path(&listed.token_file, Some(settings_file))
                    else {
                        continue;
                    };
                    let listed_address_differs = Address::parse(&listed.address)
                        .map_or(true, |listed_address| !listed_address.is(&address));
                    if same_file(&file, &listed_file) && listed_address_differs {
                        return Err(format!(
                            "The environment's yard at {address} and the listed yard {} at {} share one token file, {}, and neither may use it for the other: set FOOTPLATE_TOKEN_FILE to a different file.",
                            listed.name,
                            listed.address,
                            file.display()
                        ));
                    }
                }
            }
            check_token_file_target(&file)?;
            return Ok(file);
        }
        if let Some((other, shared)) = set.shares(name, settings) {
            return Err(format!(
                "The yards {name} and {} have one token file between them, {}, and neither is opened or paired until their files differ: name another for one of them where the settings are kept.",
                other.name,
                shared.display()
            ));
        }
        let yard = set
            .yard(name)
            .ok_or_else(|| format!("The settings list no yard called {name}."))?;
        let file = token_path(&yard.token_file, settings)?;
        check_token_file_target(&file)?;
        Ok(file)
    }

    /// A client of the yard to show, or why there is none: an address that
    /// is refused, or a token that is missing or open to others. It is the
    /// yard the environment names, else the one `set` opens; `settings` is
    /// the file they are kept in. The environment's yard is reached direct;
    /// a hosted yard is opened from the settings, with its session beside
    /// its device token, and where neither is there signing in is what is
    /// said first.
    pub fn open(&self, set: &Settings, settings: Option<&Path>) -> Result<Client, String> {
        let opened = set.opened();
        let Some(address) = self.address(set) else {
            return self.open_near(opened);
        };
        let address = Address::parse(address)?;
        let session = match self.session_of(set, &opened.name, settings)? {
            Some(file) => Some(session_for(&file, &address)?),
            None => None,
        };
        let file = self.token_of(set, &opened.name, settings)?;
        let token = token_for(&file, &address)?;
        Ok(match session {
            // A hosted yard the device paired with sealed is opened
            // sealed, with the channel key kept beside its token; one
            // paired plainly is opened as it was. A key file that
            // stands but may not be read for this yard refuses here,
            // and no plain call is made for it.
            Some(session) => match channel_for(&file, &address)? {
                Some(channel) => Client::remote_sealed(
                    address,
                    token,
                    session,
                    opened.edge_yard.trim(),
                    channel.private,
                    channel.yard_public,
                ),
                None => Client::remote_hosted(address, token, session, opened.edge_yard.trim()),
            },
            None => Client::remote(address, token),
        })
    }

    /// A client of the yard of this machine `opened` is, by its socket.
    #[cfg(unix)]
    fn open_near(&self, opened: &settings::Yard) -> Result<Client, String> {
        let socket = Path::new(&opened.socket);
        if opened.socket.is_empty() {
            return Ok(Client::new(&self.socket));
        }
        // The settings take no such socket where one is typed, and a
        // list edited by hand is held to the same: a path from
        // wherever footplate was started would be whoever's socket
        // lies there.
        if !socket.is_absolute() {
            return Err(format!(
                "{:?} is no path of a socket: the yard {} wants it whole, from /, where the settings are kept.",
                opened.socket, opened.name
            ));
        }
        Ok(Client::new(socket))
    }

    /// Windows has no socket to reach a yard of this machine by, and no
    /// yard of its own: the yard is another machine's, at its address.
    #[cfg(not(unix))]
    fn open_near(&self, _: &settings::Yard) -> Result<Client, String> {
        Err(NO_NEAR_YARD.to_string())
    }

    /// The file the session token of the far yard called `name` is in,
    /// where that yard is a hosted one: where it is read from, and where
    /// signing in writes it. `None` is a yard reached direct, and the one
    /// yard the environment names, which is direct too. A file another
    /// yard's token or session is in, and the yard's own token file, are
    /// refused as a session file.
    pub fn session_of(
        &self,
        set: &Settings,
        name: &str,
        settings: Option<&Path>,
    ) -> Result<Option<PathBuf>, String> {
        if self.yard.is_some() {
            return Ok(None);
        }
        let Some(yard) = set.yard(name) else {
            return Err(format!("The settings list no yard called {name}."));
        };
        if !yard.is_hosted() {
            return Ok(None);
        }
        if let Some((other, shared)) = set.session_shares(name, settings) {
            return Err(format!(
                "The yard {name} keeps its session in the file the yard {} keeps a token in, {}, and is not opened until they differ: name another for one of them where the settings are kept.",
                other.name,
                shared.display()
            ));
        }
        let file = token_path(&yard.session_file, settings)?;
        if token_path(&yard.token_file, settings).is_ok_and(|token| same_file(&file, &token)) {
            return Err(format!(
                "The yard {name} keeps its session in its device token's file, {}, and is not opened until they differ: name another for one of them where the settings are kept.",
                file.display()
            ));
        }
        check_token_file_target(&file)?;
        Ok(Some(file))
    }
}

/// Whether a yard's token file is named by a bare name, which is a file
/// beside the settings: footplate's own to make and to delete.
pub fn is_bare(token_file: &str) -> bool {
    let name = token_file.trim();
    !name.is_empty() && !name.contains(std::path::is_separator) && name != "." && name != ".."
}

/// Where the token file a yard of the settings names is: beside the
/// settings for a bare name, and where it says for a whole path. Anything
/// else is refused with its reason: a path from wherever footplate was
/// started would be another file the next time.
pub fn token_path(token_file: &str, settings: Option<&Path>) -> Result<PathBuf, String> {
    let name = token_file.trim();
    let path = if Path::new(name).is_absolute() && !name.ends_with(std::path::is_separator) {
        PathBuf::from(name)
    } else if is_bare(name) {
        settings.ok_or(NO_HOME)?.with_file_name(name)
    } else {
        return Err(format!(
            "{name:?} names no token file: one is a bare name, for a file beside the settings, or a whole path from /."
        ));
    };
    // A pairing writes this file and removing the yard deletes it: the
    // settings' own is neither's to take.
    if settings.is_some_and(|settings| same_file(&path, settings)) {
        return Err(format!(
            "{name:?} names no token file: it is the file the settings are kept in."
        ));
    }
    Ok(path)
}

/// A pairing must not spend its one-time code on a target that cannot be a
/// token file. A link is allowed here because pairing replaces the link
/// itself atomically; reading follows it and checks the target's type.
fn check_token_file_target(file: &Path) -> Result<(), String> {
    match fs::symlink_metadata(file) {
        Ok(meta) if meta.file_type().is_file() || meta.file_type().is_symlink() => Ok(()),
        Ok(_) => Err(format!(
            "The token file {} is not a regular file, and is refused.",
            file.display()
        )),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(format!(
            "The token file {} cannot be checked: {err}",
            file.display()
        )),
    }
}

/// Whether two paths are one file, by whichever way its directory is
/// named: a link to the directory is the directory.
pub fn same_file(a: &Path, b: &Path) -> bool {
    // std reads no inode on Windows, so there a file is told by its resolved
    // path alone, as one that is not there yet is: a hard link to a file is
    // another file to it.
    #[cfg(unix)]
    if let (Ok(a_meta), Ok(b_meta)) = (fs::metadata(a), fs::metadata(b)) {
        return a_meta.dev() == b_meta.dev() && a_meta.ino() == b_meta.ino();
    }
    resolved_path(a) == resolved_path(b)
}

/// The canonical path when it exists; otherwise, the longest existing
/// prefix resolved through links, with the rest normalized and appended.
/// Token files may not exist yet when two settings entries are compared.
fn resolved_path(path: &Path) -> PathBuf {
    if let Ok(path) = fs::canonicalize(path) {
        return path;
    }

    let mut prefix = path.to_path_buf();
    let mut suffix = Vec::new();
    while !prefix.exists() {
        let Some(name) = prefix.file_name() else {
            return normalize_path(path);
        };
        suffix.push(name.to_os_string());
        let Some(parent) = prefix.parent() else {
            return normalize_path(path);
        };
        prefix = parent.to_path_buf();
    }

    let Ok(mut resolved) = fs::canonicalize(&prefix) else {
        return normalize_path(path);
    };
    for name in suffix.into_iter().rev() {
        resolved.push(name);
    }
    normalize_path(&resolved)
}

fn normalize_path(path: &Path) -> PathBuf {
    use std::path::Component;

    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if normalized.file_name().is_some_and(|name| name != "..") {
                    normalized.pop();
                } else if !normalized.is_absolute() {
                    normalized.push(component.as_os_str());
                }
            }
            _ => normalized.push(component.as_os_str()),
        }
    }
    normalized
}

/// A credential kept in a file of its own: a device's token, a hosted
/// yard's session token, or the voice key. All are read the same way;
/// only the marker and the words differ.
#[derive(Clone, Copy)]
pub(crate) struct KeptKind {
    /// The marker footplate writes under a token it kept.
    marker: &'static str,
    /// Whether a marker must be present. Older yard credentials can be
    /// read without one; a voice key has no such legacy form.
    marker_required: bool,
    /// Whether the file may name the yard or edge the credential is for.
    /// A voice key is for OpenAI and has no address.
    has_address: bool,
    /// `token`, `session` or `voice key`, as a refusal names the file and
    /// what it holds.
    noun: &'static str,
    /// Why the file may not be read by others, past the mode. Said where a
    /// mode is read, which Windows has none to.
    #[cfg_attr(not(unix), allow(dead_code))]
    open: &'static str,
    /// What gave the token: `the yard`, `signing in` or `OpenAI`.
    giver: &'static str,
}

pub(crate) const TOKEN_KIND: KeptKind = KeptKind {
    marker: FOOTPLATE_TOKEN,
    marker_required: false,
    has_address: true,
    noun: "token",
    open: "whoever reads it calls the yard as you",
    giver: "the yard",
};

pub(crate) const SESSION_KIND: KeptKind = KeptKind {
    marker: FOOTPLATE_SESSION,
    marker_required: false,
    has_address: true,
    noun: "session",
    open: "whoever reads it is signed in as this yard's user",
    giver: "signing in",
};

pub(crate) const VOICE_KIND: KeptKind = KeptKind {
    marker: FOOTPLATE_VOICE,
    marker_required: true,
    has_address: false,
    noun: "voice key",
    open: "whoever reads it calls OpenAI as you",
    giver: "OpenAI",
};

impl KeptKind {
    /// The token `file` holds, and the address it is for where the file
    /// says.
    fn read(&self, file: &Path) -> Result<KeptToken, String> {
        kept_as(file, *self)
    }

    /// Why there is no token where the file is not there: pairing for a
    /// device, signing in for a session, the settings for the voice key.
    fn missing(&self, at: &std::path::Display<'_>) -> String {
        match self.noun {
            "session" => {
                format!("Not signed in: {at} is not there. Sign in to this hosted yard again.")
            }
            "voice key" => format!(
                "There is no voice key: {at} is not there. Type your OpenAI key in the settings' Voice section, or set FOOTPLATE_OPENAI_KEY."
            ),
            _ => format!(
                "This device has no token: {at} is not there. Pair it in the settings, with a code the yard's operator opens: yardr user device pair <user> <device>"
            ),
        }
    }
}

/// Reads a device's token from its file, and the address of the yard it
/// is for where the file says. A file others can read is refused, as every
/// file of a secret is in yardr: the token is all that says who a request
/// is.
struct KeptToken {
    token: String,
    address: Option<Address>,
    ends_newline: bool,
    managed: bool,
}

fn kept(file: &Path) -> Result<KeptToken, String> {
    TOKEN_KIND.read(file)
}

fn kept_session(file: &Path) -> Result<KeptToken, String> {
    SESSION_KIND.read(file)
}

fn kept_as(file: &Path, kind: KeptKind) -> Result<KeptToken, String> {
    let at = file.display();
    let noun = kind.noun;
    let meta = match fs::metadata(file) {
        Ok(meta) => meta,
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            return Err(kind.missing(&at));
        }
        Err(err) => return Err(format!("The {noun} file {at} cannot be read: {err}")),
    };
    if !meta.file_type().is_file() {
        return Err(format!(
            "The {noun} file {at} is not a regular file, and is refused."
        ));
    }
    // No mode is read on Windows, and none is set when a pairing writes the
    // file (`token_place`): it lies in the person's profile (%APPDATA%),
    // which other users cannot read by default.
    #[cfg(unix)]
    {
        let mode = meta.permissions().mode() & 0o777;
        if mode & 0o077 != 0 {
            return Err(format!(
                "The {noun} file {at} is open to others (mode {mode:04o}), and is refused: {}. Make it yours alone: chmod 600 {at}",
                kind.open
            ));
        }
    }
    let text = fs::read_to_string(file)
        .map_err(|err| format!("The {noun} file {at} cannot be read: {err}"))?;
    let ends_newline = text.ends_with('\n');
    // A voice key stands with the marker under it and no address: it is
    // for OpenAI, not for one yard.
    let none = || match noun {
        "voice key" => format!(
            "The voice key file {at} holds no voice key: one is a line, as OpenAI gave it, with footplate's marker under it."
        ),
        _ => format!(
            "The {noun} file {at} holds no {noun}: one is a line, as {} gave it, with footplate's marker and the address of its {} where it wrote them.",
            kind.giver,
            match noun {
                "session" => "edge",
                _ => "yard",
            }
        ),
    };
    let lines: Vec<&str> = text.trim().lines().collect();
    let token = lines.first().copied().unwrap_or_default().trim();
    let (managed, address_line) = match lines.get(1) {
        Some(line) if line.trim() == kind.marker => (true, lines.get(2).copied()),
        Some(line) => (false, Some(*line)),
        None => (false, None),
    };
    if (kind.marker_required && !managed) || (!kind.has_address && address_line.is_some()) {
        return Err(none());
    }
    let line_count = match managed {
        true if address_line.is_some() => 3,
        true => 2,
        false if address_line.is_some() => 2,
        false => 1,
    };
    if !api::is_token(token) || lines.len() != line_count {
        return Err(none());
    }
    match address_line.map(Address::parse).transpose() {
        Ok(address) => Ok(KeptToken {
            token: token.to_string(),
            address,
            ends_newline,
            managed,
        }),
        Err(_) => Err(none()),
    }
}

/// The token `file` holds, whichever yard it is for: what a test reads
/// back. A request takes its token from [`token_for`].
#[cfg(test)]
pub fn read_token(file: &Path) -> Result<String, String> {
    kept(file).map(|kept| kept.token)
}

/// The session `file` holds, whichever edge it is for: what a test reads
/// back. A request takes its session from [`session_for`].
#[cfg(test)]
pub fn read_session(file: &Path) -> Result<String, String> {
    kept_session(file).map(|kept| kept.token)
}

/// Whether the tests run as root, which no file mode holds: a test of a
/// refusal a mode carries says so and returns instead of trying it.
#[cfg(all(test, unix))]
pub fn running_as_root() -> bool {
    // SAFETY: geteuid takes nothing, touches nothing, and fails nowhere.
    unsafe { libc::geteuid() == 0 }
}

/// Whether this is a regular token file that a pairing wrote. A settings
/// entry may name an existing token from another program; removing that
/// entry must leave it there.
pub(crate) fn is_managed_token_file(file: &Path) -> bool {
    if !fs::symlink_metadata(file).is_ok_and(|meta| meta.file_type().is_file()) {
        return false;
    }
    kept(file).is_ok_and(|kept| kept.managed)
}

/// Whether this is a regular session file that signing in wrote. A
/// settings entry may name an existing session from another program;
/// removing that entry must leave it there.
pub(crate) fn is_managed_session_file(file: &Path) -> bool {
    if !fs::symlink_metadata(file).is_ok_and(|meta| meta.file_type().is_file()) {
        return false;
    }
    kept_session(file).is_ok_and(|kept| kept.managed)
}

/// The token `file` holds, to call the yard at `address` with. A token is
/// for the yard that gave it and for no other: the file names that yard's
/// address under the token, and with another address the token is refused
/// and sent nowhere, until the device is paired there. So an address
/// changed where the settings are kept, or a file two yards came to name,
/// gives one yard's token to nobody else. A pairing writes the address
/// with the token. A file that names no address, as every file was before
/// this and as one from another program is, is bound
/// to the first yard it is opened for only when that address can be saved;
/// otherwise no request is sent.
pub fn token_for(file: &Path, address: &Address) -> Result<String, String> {
    kept_for(file, address, TOKEN_KIND, |at, given, address| {
        format!(
            "The token in {at} is of this device at {given}, and is not sent to {address}: whoever answers there would call that yard as you. Pair this device with the yard at {address} in the settings, with a code its operator opens: yardr user device pair <user> <device>"
        )
    })
}

/// The session `file` holds, to call the hosted yard at `address` with. A
/// session is for the edge that signed it and for no other: the file names
/// that edge's address under the session, and with another address the
/// session is refused and sent nowhere, until signed in there. Signing in
/// writes the address with the session. A file that names no address, as
/// one from another program is, is bound to the first edge it is opened
/// for only when that address can be saved; otherwise no request is sent.
pub fn session_for(file: &Path, address: &Address) -> Result<String, String> {
    kept_for(file, address, SESSION_KIND, |at, given, address| {
        format!(
            "The session in {at} is this yard's sign-in at {given}, and is not sent to {address}: whoever answers there could sign in as you. Sign in to the yard at {address}."
        )
    })
}

/// The voice key: `FOOTPLATE_OPENAI_KEY` where set, else the key kept in
/// `voice.key` beside the settings. The environment's is read first and
/// the file is not read then, as `FOOTPLATE_TOKEN_FILE` wins over the
/// file beside the settings. The secret is read here, at its use, and
/// held nowhere: neither the settings nor the environment's struct keeps
/// it. Why there is none is said in words.
// Read by the voice session (voice::start_session), at its start alone: while
// voice is off the session is never made and this is never called.
pub fn voice_key(settings: Option<&Path>) -> Result<String, String> {
    voice_key_as(std::env::var("FOOTPLATE_OPENAI_KEY").ok(), settings)
}

/// The voice key the environment's value `env` holds, else the file's:
/// what a test holds the environment to without setting it.
pub(crate) fn voice_key_as(env: Option<String>, settings: Option<&Path>) -> Result<String, String> {
    if let Some(key) = env
        .map(|key| key.trim().to_string())
        .filter(|key| !key.is_empty())
    {
        if !api::is_token(&key) {
            return Err(
                "FOOTPLATE_OPENAI_KEY is no voice key: one is a line, as OpenAI gave it."
                    .to_string(),
            );
        }
        return Ok(key);
    }
    let Some(settings) = settings else {
        return Err(
            "There is no home directory to keep the voice key in. Set FOOTPLATE_OPENAI_KEY."
                .to_string(),
        );
    };
    VOICE_KIND
        .read(&settings.with_file_name(VOICE_KEY_FILE))
        .map(|kept| kept.token)
}

/// Whether there is a voice key to start a session with: the environment's,
/// or the file beside the settings. Nothing of either is read here: whether
/// the key is one is said when a session is started with it.
pub fn voice_key_stands(settings: Option<&Path>) -> bool {
    // A test's machine may have a key of its own set.
    let env = std::env::var("FOOTPLATE_OPENAI_KEY").ok();
    voice_key_stands_as(env.filter(|_| !cfg!(test)), settings)
}

/// [`voice_key_stands`] with the environment's value `env`.
fn voice_key_stands_as(env: Option<String>, settings: Option<&Path>) -> bool {
    env.is_some_and(|key| !key.trim().is_empty())
        || settings.is_some_and(|settings| {
            fs::symlink_metadata(settings.with_file_name(VOICE_KEY_FILE))
                .is_ok_and(|meta| meta.file_type().is_file())
        })
}

/// The token `file` holds for the yard at `address`: refused and sent
/// nowhere with another address than the one the file names, and bound
/// to `address` where the file names none. `wrong` says a token of
/// another address, with what to do instead.
fn kept_for(
    file: &Path,
    address: &Address,
    kind: KeptKind,
    wrong: impl FnOnce(&std::path::Display<'_>, &Address, &Address) -> String,
) -> Result<String, String> {
    let saved = kind.read(file)?;
    let mut token = saved.token;
    let at = file.display();
    let noun = kind.noun;
    let edge = match noun {
        "session" => "edge",
        _ => "yard",
    };
    let instead = match noun {
        "session" => "Sign in to that yard.",
        _ => "Pair this device with that yard.",
    };
    match saved.address {
        Some(given) if given.is(address) => {}
        Some(given) => {
            return Err(wrong(&at, &given, address));
        }
        // A token without a recorded address is not safe to send until the
        // address is durably bound to it.
        None => {
            let line = match saved.ends_newline {
                true => format!("{address}\n"),
                false => format!("\n{address}\n"),
            };
            let bound = fs::OpenOptions::new()
                .append(true)
                .open(file)
                .and_then(|mut out| out.write_all(line.as_bytes()));
            if bound.is_err() {
                return Err(format!(
                    "The {noun} file {at} has no saved {edge} address and cannot be safely bound to {address}; no request was sent. {instead}",
                ));
            }
            let verified = kind.read(file).map_err(|_| {
                format!(
                    "The {noun} file {at} could not be safely bound to {address}; no request was sent. {instead}",
                )
            })?;
            if !verified
                .address
                .as_ref()
                .is_some_and(|given| given.is(address))
            {
                return Err(format!(
                    "The {noun} file {at} could not be safely bound to {address}; no request was sent. {instead}",
                ));
            }
            token = verified.token;
        }
    }
    Ok(token)
}

/// Where a pairing's token will go: the private sibling of its file (mode
/// 0600) that is renamed into place once the yard has given the token. It
/// is made before the code is sent, since a code is used up by the yard it
/// is sent to: a file that cannot be written is found while the code is
/// still good. Dropped without a token, it leaves nothing behind.
pub struct TokenPlace {
    file: PathBuf,
    new: PathBuf,
    out: fs::File,
    kept: bool,
}

/// A channel key's already-open place and the device's half it must keep:
/// prepared before a pairing code is sent, then written before its token
/// with the yard's half, which a pairing by QR has from the QR and a typed
/// code's has only from the yard's answer.
pub(crate) struct ChannelPlace {
    place: TokenPlace,
    private: [u8; 32],
}

impl ChannelPlace {
    fn keep(self, yard_public: &[u8; 32], address: &Address) -> io::Result<()> {
        let Self { place, private } = self;
        place.keep_channel(&private, yard_public, address)
    }
}

/// Which of a pairing's two credentials could not be kept.
pub(crate) enum PairingKeepError {
    Channel(io::Error),
    Token(io::Error),
}

/// Makes the place a token is written to before it becomes `file`, or says
/// why `file` cannot be written: something other than a file is there, or
/// its directory cannot be made or written to.
pub fn token_place(file: &Path) -> io::Result<TokenPlace> {
    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);
    match fs::symlink_metadata(file) {
        Ok(meta) if meta.file_type().is_file() || meta.file_type().is_symlink() => {}
        Ok(_) => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "token path is not a regular file",
            ));
        }
        Err(err) if err.kind() == io::ErrorKind::NotFound => {}
        Err(err) => return Err(err),
    }
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut name = std::ffi::OsString::from(".footplate-token-");
    name.push(std::process::id().to_string());
    name.push("-");
    name.push(file.file_name().unwrap_or_default());

    // Never clear a fixed sibling: a settings entry may name that path as
    // its own token file. Create a private candidate and leave collisions
    // untouched, including leftovers from an interrupted write.
    loop {
        let sequence = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
        let mut candidate = name.clone();
        candidate.push(format!("-{sequence}.new"));
        let new = file.with_file_name(candidate);
        let mut open = fs::OpenOptions::new();
        open.write(true).create_new(true);
        // Windows sets no mode: the file is made in the person's profile,
        // which is private to them by default.
        #[cfg(unix)]
        open.mode(0o600);
        match open.open(&new) {
            Ok(out) => {
                return Ok(TokenPlace {
                    file: file.to_path_buf(),
                    new,
                    out,
                    kept: false,
                });
            }
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(err),
        }
    }
}

impl TokenPlace {
    /// Keeps a device's token in the file, for its user alone, in place of
    /// the one that was there, with the address of the yard that gave it
    /// under it: a token is never on disk without its yard. The file is
    /// whole or not there: it is written beside itself and renamed.
    pub fn keep(self, token: &str, address: &Address) -> io::Result<()> {
        self.keep_as(token, Some(address), TOKEN_KIND)
    }

    /// The same private, atomic write for a device token or hosted yard's
    /// session. The marker distinguishes the two files; an addressed
    /// session can be written by the hosted sign-in flow without ever
    /// putting its value in settings.
    pub(crate) fn keep_as(
        mut self,
        token: &str,
        address: Option<&Address>,
        kind: KeptKind,
    ) -> io::Result<()> {
        let mut text = format!("{token}\n{}\n", kind.marker);
        if let Some(address) = address {
            text.push_str(&format!("{address}\n"));
        }
        self.out.write_all(text.as_bytes())?;
        self.out.sync_all()?;
        fs::rename(&self.new, &self.file)?;
        self.kept = true;
        Ok(())
    }

    /// The same private, atomic write for a channel key file: the
    /// device's private key, footplate's marker, the yard's pinned
    /// public key and its address, each on its own line, as
    /// [`channel_for`] reads them.
    pub(crate) fn keep_channel(
        mut self,
        private: &[u8; 32],
        yard_public: &[u8; 32],
        address: &Address,
    ) -> io::Result<()> {
        let text = format!(
            "{}\n{FOOTPLATE_CHANNEL}\n{}\n{address}\n",
            e2e::channel_public(private),
            e2e::channel_public(yard_public)
        );
        self.out.write_all(text.as_bytes())?;
        self.out.sync_all()?;
        fs::rename(&self.new, &self.file)?;
        self.kept = true;
        Ok(())
    }
}

/// Reserves a channel key's file before a pairing code is sent. The
/// prepared place is kept so a late write error cannot leave a new token
/// with no key, which would make the next open look like a plain pairing.
pub(crate) fn channel_place(token_file: &Path, private: &[u8; 32]) -> io::Result<ChannelPlace> {
    Ok(ChannelPlace {
        place: token_place(&key_path(token_file))?,
        private: *private,
    })
}

/// Keeps a sealed pairing's channel key before its token, with the yard's
/// public key it pins (the QR's, or the one a typed code's run answered).
/// If the first write fails, the reserved token place drops without
/// becoming a file.
pub(crate) fn keep_pair(
    token: TokenPlace,
    channel: Option<(ChannelPlace, [u8; 32])>,
    token_value: &str,
    address: &Address,
) -> std::result::Result<(), PairingKeepError> {
    if let Some((channel, yard_public)) = channel {
        channel
            .keep(&yard_public, address)
            .map_err(PairingKeepError::Channel)?;
    }
    token
        .keep(token_value, address)
        .map_err(PairingKeepError::Token)
}

impl Drop for TokenPlace {
    /// What was not renamed into place is removed: no pairing, or a write
    /// that failed. Once it is the token file its old name is not touched,
    /// which may by then be another's.
    fn drop(&mut self) {
        if !self.kept {
            let _ = fs::remove_file(&self.new);
        }
    }
}

/// Keeps a session token in `file`, for its user alone, with the
/// address of the edge that signed it under it: a session is never on
/// disk without its edge. The file is whole or not there: it is written
/// beside itself and renamed.
pub fn keep_session(file: &Path, token: &str, address: &Address) -> io::Result<()> {
    token_place(file)?.keep_as(token, Some(address), SESSION_KIND)
}

/// Where the channel key of the yard whose token is in `token_file`
/// is kept: beside the token file itself, its name with `.key` after
/// it (`yard-mac.token` keeps `yard-mac.token.key`). A yard's key pair
/// stands and falls with its token file, so no setting names it.
pub fn key_path(token_file: &Path) -> PathBuf {
    let mut name = token_file.file_name().unwrap_or_default().to_os_string();
    name.push(".key");
    token_file.with_file_name(name)
}

/// What a sealed pairing kept for one yard: this device's channel
/// private key, and the yard's channel public key pinned beside it.
/// The private half authenticates every sealed call; the pinned half
/// is what a handshake is opened to, and what a later answer is
/// checked against.
pub struct KeptChannel {
    pub private: [u8; 32],
    pub yard_public: [u8; 32],
}

impl std::fmt::Debug for KeptChannel {
    /// Without the private key: a channel key is printed where a test
    /// fails, as a token is not.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "KeptChannel(sealed to {})",
            e2e::channel_public(&self.yard_public)
        )
    }
}

/// Keeps a device's channel key beside its token file, for its user
/// alone, with the yard's pinned public key and the yard's address
/// under footplate's marker: a key is never on disk without its yard.
/// The file is whole or not there: it is written beside itself and
/// renamed, as a token is ([`TokenPlace`]).
#[cfg(test)]
pub fn keep_channel(
    token_file: &Path,
    private: &[u8; 32],
    yard_public: &[u8; 32],
    address: &Address,
) -> io::Result<()> {
    token_place(&key_path(token_file))?.keep_channel(private, yard_public, address)
}

/// The channel key kept beside `token_file` for the yard at
/// `address`: none where no sealed pairing ever kept one — the yard
/// is then called plainly, as before there was a channel — and a
/// refusal, with nothing sent, where a file stands but may not be
/// read for this yard (open to others, no channel key in it, or of
/// another yard's): a device that has pinned a yard's key never falls
/// back to a plain call for it.
pub fn channel_for(token_file: &Path, address: &Address) -> Result<Option<KeptChannel>, String> {
    let file = key_path(token_file);
    let at = file.display();
    let meta = match fs::metadata(&file) {
        Ok(meta) => meta,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(err) => {
            return Err(format!("The channel key file {at} cannot be read: {err}"));
        }
    };
    if !meta.file_type().is_file() {
        return Err(format!(
            "The channel key file {at} is not a regular file, and is refused."
        ));
    }
    #[cfg(unix)]
    {
        let mode = meta.permissions().mode() & 0o777;
        if mode & 0o077 != 0 {
            return Err(format!(
                "The channel key file {at} is open to others (mode {mode:04o}), and is refused: whoever reads it calls the yard as you, sealed. Make it yours alone: chmod 600 {at}"
            ));
        }
    }
    let text = fs::read_to_string(&file)
        .map_err(|err| format!("The channel key file {at} cannot be read: {err}"))?;
    let lines: Vec<&str> = text.trim().lines().collect();
    let none = || {
        format!(
            "The channel key file {at} holds no channel key: a private key, as a sealed pairing kept it, with footplate's marker, the yard's key and its address under it. Pair this device with the yard again."
        )
    };
    if lines.len() != 4 || lines[1].trim() != FOOTPLATE_CHANNEL {
        return Err(none());
    }
    let private = e2e::parse_channel_public(lines[0].trim()).map_err(|_| none())?;
    let yard_public = e2e::parse_channel_public(lines[2].trim()).map_err(|_| none())?;
    let given = Address::parse(lines[3].trim()).map_err(|_| none())?;
    if !given.is(address) {
        return Err(format!(
            "The channel key in {at} is of this device at {given}, and is not used at {address}: whoever answers there would be taken for that yard. Pair this device with the yard at {address} in the settings, with a code its operator opens: yardr user device pair <user> <device>"
        ));
    }
    Ok(Some(KeptChannel {
        private,
        yard_public,
    }))
}

/// Whether the file beside `token_file` is a channel key file that a
/// sealed pairing wrote: what removing a yard deletes with its
/// token's file, and nothing else is deleted for it.
pub(crate) fn is_managed_channel_file(token_file: &Path) -> bool {
    let file = key_path(token_file);
    if !fs::symlink_metadata(&file).is_ok_and(|meta| meta.file_type().is_file()) {
        return false;
    }
    fs::read_to_string(&file).is_ok_and(|text| {
        let lines: Vec<&str> = text.trim().lines().collect();
        lines.len() == 4
            && lines[1].trim() == FOOTPLATE_CHANNEL
            && e2e::parse_channel_public(lines[0].trim()).is_ok()
    })
}

/// Keeps the voice key typed in the settings in `file`, for its user
/// alone, with footplate's marker under it and no address: a key is for
/// OpenAI, not for one yard. The file is whole or not there: it is
/// written beside itself and renamed. What is no key is refused with
/// why, and nothing written.
pub fn keep_voice_key(file: &Path, key: &str) -> Result<(), String> {
    let key = key.trim();
    if !api::is_token(key) {
        return Err("That is no voice key: one is a line, as OpenAI gave it.".to_string());
    }
    token_place(file)
        .and_then(|place| place.keep_as(key, None, VOICE_KIND))
        .map_err(|err| {
            format!(
                "The voice key file {} cannot be written: {err}",
                file.display()
            )
        })
}

/// A legacy token alone in `file`, for tests that need a file before its
/// address has been bound by [`token_for`].
#[cfg(test)]
pub fn keep_token(file: &Path, token: &str) -> io::Result<()> {
    token_place(file)?.keep_as(token, None, TOKEN_KIND)
}

/// A session token alone in `file`, for tests that need a file before its
/// address has been bound by [`session_for`].
#[cfg(test)]
pub fn keep_session_token(file: &Path, token: &str) -> io::Result<()> {
    token_place(file)?.keep_as(token, None, SESSION_KIND)
}

/// What a pairing's words name, as they were typed: the yard's
/// address, its code, which of the account's yards it is for where
/// the edge names one, and the yard's channel public key where the
/// pairing is a sealed one. Any of the last three may be missing: a
/// code typed by hand names none of them.
pub struct PairingText {
    pub address: String,
    pub code: String,
    /// The yard's channel public key as the QR's fourth field holds
    /// it, still as text: [`e2e::parse_channel_public`] is what
    /// refuses one that is none.
    pub channel: Option<String>,
}

/// The fields of one QR string (or of words typed as one): split at
/// each `#`, each trimmed, by their place — address, code, yard,
/// channel. A fifth field and more are no QR's: they stay part of
/// the channel's, which then parses as none.
fn qr_fields(text: &str) -> Vec<String> {
    text.trim()
        .split('#')
        .map(|field| field.trim().to_string())
        .collect()
}

/// What a pairing's QR code holds, as it was typed: `<address>#<code>`
/// at a yard reached direct, `<address>#<code>#<yard>` through the
/// edge, and a fourth field, the yard's channel public key, where
/// the yard has one. It may be pasted into the address or into the
/// code field as it is; a code typed beside it, in the code field of
/// its own, wins over the one it holds.
pub fn pairing_text(address: &str, code: &str) -> PairingText {
    let held = qr_fields(address);
    let typed = qr_fields(code);
    // A whole QR pasted for the code: its fields stand in the code's
    // place. A bare code is one field and names nothing else.
    let (typed_code, typed_channel) = match typed.as_slice() {
        [_, code, rest @ ..] => (code.clone(), rest.get(1).cloned()),
        [code] => (code.clone(), None),
        [] => (String::new(), None),
    };
    let field = |fields: &[String], at: usize| fields.get(at).cloned().unwrap_or_default();
    let code = match typed_code.is_empty() {
        false => typed_code,
        true => field(&held, 1),
    };
    let channel = typed_channel
        .or_else(|| held.get(3).cloned())
        .filter(|channel| !channel.is_empty());
    PairingText {
        address: field(&held, 0).trim_end_matches('/').to_string(),
        code,
        channel,
    }
}

/// The address and the code as they were typed. What a pairing's QR code
/// holds may be given as the address, and a code typed beside it wins.
pub fn typed(address: &str, code: &str) -> (String, String) {
    let text = pairing_text(address, code);
    (text.address, text.code)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::{TOKEN, Yard};
    use crate::session;
    use crate::settings;

    /// A file of `text` with the mode: on Windows there is none to set, and
    /// the file is private to the profile it lies in.
    #[cfg_attr(not(unix), allow(unused_variables))]
    fn file_of_mode(dir: &Path, name: &str, mode: u32, text: &str) -> PathBuf {
        let file = dir.join(name);
        fs::write(&file, text).unwrap();
        #[cfg(unix)]
        fs::set_permissions(&file, fs::Permissions::from_mode(mode)).unwrap();
        file
    }

    fn a_yard_of_jo(yard: &Yard) {
        yard.answer("Head", r#"{"result": 20}"#);
        yard.answer("Crew", r#"{"result": []}"#);
        yard.answer("Peers", r#"{"result": []}"#);
        yard.answer(
            "Users",
            r#"{"result": [{"name": "jo", "cursor": 5, "notification_cursor": 0}]}"#,
        );
        yard.answer(
            "GetUser",
            r#"{"result": {"name": "jo", "cursor": 5, "notification_cursor": 0}}"#,
        );
        yard.answer(
            "UserInbox",
            r#"{"result": {"mail": [], "unread": 0, "last": 0, "from": []}}"#,
        );
        yard.answer(
            "UserNotifications",
            r#"{"result": {"notifications": [], "unread": 0, "last": 0}}"#,
        );
        yard.answer("UserAsks", r#"{"result": {"open": [], "decided": []}}"#);
        yard.answer("Arrivals", r#"{"result": []}"#);
        yard.answer(
            "Flows",
            r#"{"result": {"travelling": 0, "depots": [], "unassigned": []}}"#,
        );
        yard.answer("Settings", r#"{"result": {"operator": "jo"}}"#);
        yard.answer("SourceGrants", r#"{"result": []}"#);
        yard.answer("Teammates", r#"{"result": []}"#);
    }

    #[test]
    fn an_address_and_a_token_file_of_mode_0600_open_that_yard_as_the_user_it_names() {
        let dir = tempfile::tempdir().unwrap();
        let far = Yard::start_tcp();
        a_yard_of_jo(&far);
        let env = Env {
            yard: Some(far.address().to_string()),
            token_file: Some(file_of_mode(
                dir.path(),
                "mac.token",
                0o600,
                &format!("{TOKEN}\n"),
            )),
            socket: dir.path().join("yard.sock"),
        };
        let client = env.open(&Settings::default(), None).unwrap();
        assert!(client.is_remote());
        assert_eq!(client.place(), format!("The yard: {}", far.address()));
        // The name of this machine's login is not asked after: the token's
        // user is.
        let state = session::load(&client, "mac-login").unwrap();
        assert_eq!(state.me, "jo");
        let me = state.yard.unwrap();
        assert_eq!((me.said_by.as_str(), me.yard.as_str()), ("laptop", "south"));
        assert_eq!(
            far.asked("GetUser"),
            vec![serde_json::json!({"name": "jo"})]
        );
        // Whose window it is is read, with the grants where it is the
        // operator's.
        assert_eq!(far.asked("Settings"), vec![serde_json::json!({})]);
        assert_eq!(state.operator, "jo");
        assert!(state.grants.is_empty());
        assert_eq!(far.asked("SourceGrants"), vec![serde_json::json!({})]);
    }

    #[cfg(unix)]
    #[test]
    fn without_them_it_is_this_machine_s_socket_as_before() {
        let near = Yard::start();
        a_yard_of_jo(&near);
        let env = Env {
            socket: near.socket().to_path_buf(),
            ..Env::default()
        };
        let client = env.open(&Settings::default(), None).unwrap();
        assert!(!client.is_remote());
        assert_eq!(
            client.place(),
            format!("The socket: {}", near.socket().display())
        );
        let state = session::load(&client, "jo").unwrap();
        assert_eq!((state.me.as_str(), state.yard), ("jo", None));
        // A token file alone names no yard.
        let env = Env {
            token_file: Some("/nowhere/mac.token".into()),
            ..env
        };
        assert!(!env.open(&Settings::default(), None).unwrap().is_remote());
    }

    #[test]
    fn the_environment_s_yard_is_the_one_yard_whatever_the_settings_list() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("settings.json");
        let beside = file_of_mode(dir.path(), "yard.token", 0o600, "yardr-dev-kept\n");
        let kept = Settings::default()
            .with_yard(
                None,
                settings::Yard::far("kept", "https://kept.example.net", "yard-kept.token"),
                Some(&settings),
            )
            .unwrap()
            .opening("kept");
        file_of_mode(dir.path(), "yard-kept.token", 0o600, "yardr-dev-kept\n");
        let env = Env::default();
        assert_eq!(env.address(&Settings::default()), None);
        assert_eq!(env.address(&kept), Some("https://kept.example.net"));
        let client = env.open(&kept, Some(&settings)).unwrap();
        assert_eq!(client.place(), "The yard: https://kept.example.net");

        // With FOOTPLATE_YARD the token is the file beside the settings,
        // as it was, or FOOTPLATE_TOKEN_FILE's.
        let env = Env {
            yard: Some("https://mac.example.net".into()),
            ..Env::default()
        };
        assert_eq!(env.token_file(Some(&settings)), Some(beside.clone()));
        assert_eq!(env.token_file(None), None);
        assert_eq!(env.token_of(&kept, "kept", Some(&settings)), Ok(beside));
        let named = file_of_mode(dir.path(), "mac.token", 0o600, "yardr-dev-named");
        let env = Env {
            token_file: Some(named.clone()),
            ..env
        };
        assert_eq!(env.token_of(&kept, "kept", Some(&settings)), Ok(named));
        let client = env.open(&kept, Some(&settings)).unwrap();
        assert_eq!(client.place(), "The yard: https://mac.example.net");
    }

    #[cfg(unix)]
    #[test]
    fn each_yard_of_the_settings_is_opened_by_its_own_socket_or_token_file() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("settings.json");
        let near = Yard::start();
        let second = Yard::start();
        let far = Yard::start_tcp();
        let set = Settings::default()
            .with_yard(
                None,
                settings::Yard::near("second home", second.socket().to_str().unwrap()),
                None,
            )
            .unwrap()
            .with_yard(
                None,
                settings::Yard::far("far", far.address(), "yard-far.token"),
                Some(&settings),
            )
            .unwrap();
        let env = Env {
            socket: near.socket().to_path_buf(),
            ..Env::default()
        };
        let place = |open: &str| {
            env.open(&set.clone().opening(open), Some(&settings))
                .map(|client| client.place())
        };
        // No socket named is this run's; a path is another home's yard.
        assert_eq!(
            place(settings::HERE).unwrap(),
            format!("The socket: {}", near.socket().display())
        );
        assert_eq!(
            place("second home").unwrap(),
            format!("The socket: {}", second.socket().display())
        );
        // The far one has no token yet, and says where one is looked for.
        let why = place("far").unwrap_err();
        assert!(
            why.starts_with(&format!(
                "This device has no token: {} is not there.",
                dir.path().join("yard-far.token").display()
            )),
            "{why}"
        );
        file_of_mode(dir.path(), "yard-far.token", 0o600, TOKEN);
        assert_eq!(
            place("far").unwrap(),
            format!("The yard: {}", far.address())
        );

        // FOOTPLATE_TOKEN_FILE without FOOTPLATE_YARD says nothing: a yard
        // of the settings is never called with the environment's token.
        let elsewhere = file_of_mode(dir.path(), "env.token", 0o600, "yardr-dev-env");
        let lent = Env {
            token_file: Some(elsewhere),
            ..env.clone()
        };
        assert_eq!(
            lent.token_of(&set, "far", Some(&settings)),
            Ok(dir.path().join("yard-far.token"))
        );
        fs::remove_file(dir.path().join("yard-far.token")).unwrap();
        assert!(
            lent.open(&set.clone().opening("far"), Some(&settings))
                .is_err()
        );
        // With no home there is nowhere beside the settings.
        let why = env.token_of(&set, "far", None).unwrap_err();
        assert!(why.starts_with("There is no home directory"), "{why}");
        assert!(env.token_of(&set, "nobody", Some(&settings)).is_err());
    }

    #[test]
    fn two_yards_on_one_token_file_are_refused_both_until_they_differ() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("settings.json");
        file_of_mode(dir.path(), "yard.token", 0o600, TOKEN);
        // Only a list edited by hand comes to this.
        fs::write(
            &settings,
            r#"{"yards": [{"name": "mac", "address": "https://mac.example.net", "token_file": "yard.token"},
                          {"name": "twin", "address": "https://twin.example.net", "token_file": "yard.token"},
                          {"name": "shop", "address": "https://shop.example.net", "token_file": "shop.token"}]}"#,
        )
        .unwrap();
        let set = Settings::read(&settings);
        let env = Env::default();
        for (name, other) in [("mac", "twin"), ("twin", "mac")] {
            let why = env
                .open(&set.clone().opening(name), Some(&settings))
                .unwrap_err();
            assert!(
                why.starts_with(&format!(
                    "The yards {name} and {other} have one token file between them, {}",
                    dir.path().join("yard.token").display()
                )),
                "{why}"
            );
            assert_eq!(env.token_of(&set, name, Some(&settings)), Err(why));
        }
        assert_eq!(
            env.token_of(&set, "shop", Some(&settings)),
            Ok(dir.path().join("shop.token"))
        );
    }

    #[test]
    fn the_environment_cannot_use_the_settings_or_a_special_file_as_its_token_file() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("settings.json");
        fs::write(&settings, "{}").unwrap();
        let set = Settings::default();
        let env = |token_file| Env {
            yard: Some("https://mac.example.net".into()),
            token_file: Some(token_file),
            ..Env::default()
        };

        let why = env(settings.clone())
            .token_of(&set, "", Some(&settings))
            .unwrap_err();
        assert!(why.contains("file the settings are kept in"), "{why}");

        // The special file is a socket, which only a unix system has.
        #[cfg(unix)]
        {
            use std::os::unix::fs::FileTypeExt;
            use std::os::unix::net::UnixListener;

            let socket = dir.path().join("token.socket");
            let listener = UnixListener::bind(&socket).unwrap();
            drop(listener);
            let why = env(socket.clone())
                .token_of(&set, "", Some(&settings))
                .unwrap_err();
            assert!(why.contains("not a regular file"), "{why}");
            assert!(
                fs::symlink_metadata(socket)
                    .unwrap()
                    .file_type()
                    .is_socket()
            );
        }
    }

    #[test]
    fn only_a_well_formed_paired_token_file_is_managed() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("yard.token");
        keep_token(&file, TOKEN).unwrap();
        assert!(is_managed_token_file(&file));

        fs::write(
            &file,
            format!("{TOKEN}\n{FOOTPLATE_TOKEN}\nnot-an-address\nextra\n"),
        )
        .unwrap();
        assert!(!is_managed_token_file(&file));
    }

    #[test]
    fn a_token_file_is_a_bare_name_beside_the_settings_or_a_whole_path() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("settings.json");
        assert_eq!(
            token_path(" yard-mac.token ", Some(&settings)),
            Ok(dir.path().join("yard-mac.token"))
        );
        let whole = match cfg!(windows) {
            true => r"C:\Users\jo\secrets\mac.token",
            false => "/home/jo/secrets/mac.token",
        };
        assert_eq!(token_path(whole, None), Ok(PathBuf::from(whole)));
        for none in [
            "",
            "a/b.token",
            "../b.token",
            "./b.token",
            ".",
            "..",
            "/home/jo/",
        ] {
            let why = token_path(none, Some(&settings)).unwrap_err();
            assert!(why.contains("names no token file"), "{none:?}: {why}");
        }
        assert!(is_bare("yard.token") && !is_bare("/home/jo/yard.token"));
        // On Windows a backslash parts a folder from a name too.
        #[cfg(windows)]
        {
            assert!(!is_bare(r"keys\yard.token"));
            let why = token_path(r"C:\Users\jo\", Some(&settings)).unwrap_err();
            assert!(why.contains("names no token file"), "{why}");
        }
        // One file by two ways to its directory is one file.
        #[cfg(unix)]
        {
            let link = dir.path().join("link");
            std::os::unix::fs::symlink(dir.path(), &link).unwrap();
            assert!(same_file(
                &dir.path().join("yard.token"),
                &link.join("yard.token")
            ));
        }
        assert!(!same_file(
            &dir.path().join("yard.token"),
            &dir.path().join("yard-2.token")
        ));
    }

    // A link is a file's name that std makes only on a unix system, and a
    // hard link is told from its file there by the inode alone.
    #[cfg(unix)]
    #[test]
    fn token_paths_that_are_file_links_or_hard_links_are_one_file() {
        let dir = tempfile::tempdir().unwrap();
        let token = file_of_mode(dir.path(), "yard.token", 0o600, TOKEN);
        let symbolic = dir.path().join("symbolic.token");
        let hard = dir.path().join("hard.token");
        std::os::unix::fs::symlink(&token, &symbolic).unwrap();
        std::fs::hard_link(&token, &hard).unwrap();

        assert!(same_file(&token, &symbolic));
        assert!(same_file(&token, &hard));

        let settings = dir.path().join("settings.json");
        let set = Settings::default()
            .with_yard(
                None,
                settings::Yard::far("mac", "https://mac.example.net", "yard.token"),
                Some(&settings),
            )
            .unwrap();
        for alias in ["symbolic.token", "hard.token"] {
            let why = set
                .clone()
                .with_yard(
                    None,
                    settings::Yard::far("plantime", "https://plantime.example.net", alias),
                    Some(&settings),
                )
                .unwrap_err();
            assert!(why.contains("two yards may not share one"), "{why}");
        }
    }

    #[test]
    fn keeping_a_token_does_not_remove_a_neighboring_yard_s_token_file() {
        let dir = tempfile::tempdir().unwrap();
        let token = dir.path().join("yard-mac.token");
        let other = dir.path().join("yard-mac.token.new");
        fs::write(&other, "yardr-dev-other\n").unwrap();
        #[cfg(unix)]
        fs::set_permissions(&other, fs::Permissions::from_mode(0o600)).unwrap();

        keep_token(&token, "yardr-dev-mac").unwrap();

        assert_eq!(read_token(&token).unwrap(), "yardr-dev-mac");
        assert_eq!(read_token(&other).unwrap(), "yardr-dev-other");
    }

    #[test]
    fn a_settings_file_from_before_with_yard_token_beside_it_opens_paired_as_it_was() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("settings.json");
        let far = Yard::start_tcp();
        a_yard_of_jo(&far);
        fs::write(
            &settings,
            format!(
                "{{\n  \"text\": 14,\n  \"look\": \"auto\",\n  \"remote\": true,\n  \"address\": \"{}\"\n}}\n",
                far.address()
            ),
        )
        .unwrap();
        file_of_mode(dir.path(), "yard.token", 0o600, &format!("{TOKEN}\n"));
        let set = Settings::read(&settings);
        // This machine's yard is listed after it, and it is the one opened.
        assert_eq!(set.yards.len(), 2);
        assert_eq!(set.opened().name, "127.0.0.1");
        let client = Env::default().open(&set, Some(&settings)).unwrap();
        assert_eq!(client.place(), format!("The yard: {}", far.address()));
        let state = session::load(&client, "mac-login").unwrap();
        let me = state.yard.unwrap();
        assert_eq!(
            (state.me.as_str(), me.said_by.as_str(), me.yard.as_str()),
            ("jo", "laptop", "south")
        );
        // The environment's token file is not this yard's: with it alone
        // the yard is as it was.
        let env = Env {
            token_file: Some("/nowhere/env.token".into()),
            ..Env::default()
        };
        assert!(env.open(&set, Some(&settings)).is_ok());
    }

    #[test]
    fn plain_http_off_this_machine_is_refused_with_the_reason() {
        let dir = tempfile::tempdir().unwrap();
        // A token as a pairing left it, of no yard yet, for each address.
        let env = |yard: &str| Env {
            yard: Some(yard.into()),
            token_file: Some(file_of_mode(dir.path(), "mac.token", 0o600, TOKEN)),
            ..Env::default()
        };
        let why = env("http://mac.example.net:8790")
            .open(&Settings::default(), None)
            .unwrap_err();
        assert!(
            why.starts_with("http://mac.example.net:8790 is refused: plain http is for a yard on this machine alone"),
            "{why}"
        );
        assert!(why.contains("https://"), "{why}");
        assert!(
            env("http://192.168.1.20")
                .open(&Settings::default(), None)
                .is_err()
        );
        // This machine by any of its names, and anything with TLS.
        for here in [
            "http://127.0.0.1:8790",
            "http://localhost:8790",
            "http://[::1]:8790",
            "https://mac.example.net",
            "https://mac.example.net/yard/",
        ] {
            assert!(env(here).open(&Settings::default(), None).is_ok(), "{here}");
        }
        assert!(
            env("mac.example.net")
                .open(&Settings::default(), None)
                .is_err()
        );
    }

    #[test]
    fn a_token_goes_to_the_yard_it_was_first_opened_for_and_to_no_other_address() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("settings.json");
        let token = dir.path().join("yard-mac.token");
        keep_token(&token, TOKEN).unwrap();
        let at = |address: &str| {
            Settings::default()
                .with_yard(
                    None,
                    settings::Yard::far("mac", address, "yard-mac.token"),
                    Some(&settings),
                )
                .unwrap()
                .opening("mac")
        };
        let env = Env::default();
        let open = |address: &str| env.open(&at(address), Some(&settings));

        // Opened once, the file says whose the token is, and it is the
        // same yard by another spelling of its address.
        assert!(open("https://mac.example.net").is_ok());
        assert_eq!(
            fs::read_to_string(&token).unwrap(),
            format!("{TOKEN}\n{FOOTPLATE_TOKEN}\nhttps://mac.example.net\n")
        );
        assert_eq!(read_token(&token).unwrap(), TOKEN);
        assert!(open("https://MAC.example.net:443/").is_ok());

        // The address changed where the settings are kept: the token is
        // of the yard that gave it, and is not read out for another host,
        // port, path or scheme, nor named in the refusal.
        for other in [
            "https://plantime.example.net",
            "https://mac.example.net:8443",
            "https://mac.example.net/yard",
        ] {
            let why = open(other).unwrap_err();
            assert!(
                why.contains(&format!(
                    "is of this device at https://mac.example.net, and is not sent to {other}"
                )),
                "{why}"
            );
            assert!(!why.contains(TOKEN), "{why}");
            assert_eq!(token_for(&token, &Address::parse(other).unwrap()), Err(why));
        }
        // Nor for the one yard the environment names, whose token file
        // without FOOTPLATE_TOKEN_FILE is the one beside the settings: a
        // yard of the settings may keep its token there.
        let beside = dir.path().join(TOKEN_FILE);
        keep_token(&beside, TOKEN).unwrap();
        let listed = Settings::default()
            .with_yard(
                None,
                settings::Yard::far("mac", "https://mac.example.net", TOKEN_FILE),
                Some(&settings),
            )
            .unwrap()
            .opening("mac");
        assert!(env.open(&listed, Some(&settings)).is_ok());
        let named = Env {
            yard: Some("https://trial.example.net".into()),
            ..Env::default()
        };
        let trial = Yard::start_tcp();
        a_yard_of_jo(&trial);
        let named = Env {
            yard: Some(trial.address().to_string()),
            ..named
        };
        // Before the old yard has ever been opened by this version, its
        // one-line token has no recorded address. An environment override
        // must not claim it for another yard just because it opens first.
        let result = named.open(&listed, Some(&settings));
        if let Ok(client) = &result {
            let _ = client.head();
        }
        let why = result.unwrap_err();
        assert!(
            why.contains("share one token file") && why.contains("listed yard mac"),
            "{why}"
        );
        assert!(trial.asked("Head").is_empty());

        // Paired again, the token is the new yard's.
        keep_token(&token, "yardr-dev-plantime").unwrap();
        assert!(open("https://plantime.example.net").is_ok());
        assert!(open("https://mac.example.net").is_err());

        // A file from before ends as it was written, and is told the same.
        let old = file_of_mode(dir.path(), "old.token", 0o600, TOKEN);
        let mac = Address::parse("https://mac.example.net").unwrap();
        assert_eq!(token_for(&old, &mac).unwrap(), TOKEN);
        assert_eq!(
            fs::read_to_string(&old).unwrap(),
            format!("{TOKEN}\nhttps://mac.example.net\n")
        );
        // What stands under a token and is no address is no token file.
        for none in [format!("{TOKEN}\nmac"), format!("{TOKEN}\n{mac}\n{mac}")] {
            let file = file_of_mode(dir.path(), "none.token", 0o600, &none);
            let why = token_for(&file, &mac).unwrap_err();
            assert!(why.contains("holds no token"), "{why}");
        }
    }

    #[test]
    fn a_hosted_yard_opens_with_its_session_beside_its_token() {
        use crate::fake::{Router, SESSION};

        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("settings.json");
        let yard = Yard::start_tcp();
        a_yard_of_jo(&yard);
        let edge = Router::start(&yard, SESSION);
        let set = Settings::default()
            .with_yard(
                None,
                settings::Yard::hosted(
                    "south",
                    edge.address(),
                    "yard-south.token",
                    "yard-south.session",
                ),
                Some(&settings),
            )
            .unwrap()
            .opening("south");
        let env = Env::default();
        // Neither file there: signing in is said first.
        let why = env.open(&set, Some(&settings)).unwrap_err();
        assert!(why.starts_with("Not signed in: "), "{why}");
        assert!(why.contains("yard-south.session"), "{why}");
        // The session alone: the device is still to pair.
        keep_session_token(&dir.path().join("yard-south.session"), SESSION).unwrap();
        let why = env.open(&set, Some(&settings)).unwrap_err();
        assert!(why.starts_with("This device has no token"), "{why}");
        // Both: every call carries both.
        keep_token(&dir.path().join("yard-south.token"), TOKEN).unwrap();
        let client = env.open(&set, Some(&settings)).unwrap();
        let state = session::load(&client, "mac-login").unwrap();
        assert_eq!(state.me, "jo");
        let request = edge.last_request();
        assert!(
            request.contains(&format!("X-Edge-Token: {SESSION}\r\n")),
            "{request}"
        );
        assert!(
            request.contains(&format!("Authorization: Bearer {TOKEN}\r\n")),
            "{request}"
        );
        // Unnamed: no yard rides beside the session.
        assert!(
            !request.to_ascii_lowercase().contains("x-edge-yard"),
            "{request}"
        );
        // Which of the account's yards the entry names rides beside it.
        let mut south = settings::Yard::hosted(
            "south",
            edge.address(),
            "yard-south.token",
            "yard-south.session",
        );
        south.edge_yard = "airy".to_string();
        let named = Settings::default()
            .with_yard(None, south, Some(&settings))
            .unwrap()
            .opening("south");
        env.open(&named, Some(&settings)).unwrap().head().unwrap();
        let request = edge.last_request();
        assert!(request.contains("X-Edge-Yard: airy\r\n"), "{request}");
        // A bare session is bound to the edge on its first opening, and
        // the settings hold neither token.
        assert_eq!(
            fs::read_to_string(dir.path().join("yard-south.session")).unwrap(),
            format!("{SESSION}\n{FOOTPLATE_SESSION}\n{}\n", edge.address())
        );
        set.write(&settings).unwrap();
        let kept = fs::read_to_string(&settings).unwrap();
        assert!(!kept.contains(TOKEN) && !kept.contains(SESSION));

        // The environment names a direct yard: no session rides along,
        // and the edge says to sign in.
        let direct = Env {
            yard: Some(edge.address().to_string()),
            token_file: Some(dir.path().join("yard-south.token")),
            ..Env::default()
        };
        let client = direct.open(&set, Some(&settings)).unwrap();
        assert!(matches!(client.head(), Err(api::Error::NotSignedIn)));
    }

    #[test]
    fn a_session_goes_to_the_edge_it_was_first_opened_for_and_to_no_other() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("settings.json");
        keep_session_token(&dir.path().join("yard-south.session"), "kratos-dev-south").unwrap();
        keep_token(&dir.path().join("yard-south.token"), TOKEN).unwrap();
        let at = |address: &str| {
            Settings::default()
                .with_yard(
                    None,
                    settings::Yard::hosted(
                        "south",
                        address,
                        "yard-south.token",
                        "yard-south.session",
                    ),
                    Some(&settings),
                )
                .unwrap()
                .opening("south")
        };
        let env = Env::default();
        let open = |address: &str| env.open(&at(address), Some(&settings));

        // Opened once, the file says whose the session is.
        assert!(open("https://south.example.net").is_ok());
        assert_eq!(
            read_session(&dir.path().join("yard-south.session")).unwrap(),
            "kratos-dev-south"
        );
        // The address changed where the settings are kept: the session is
        // of the edge that signed it, and is not read out for another,
        // nor named in the refusal.
        for other in [
            "https://plantime.example.net",
            "https://south.example.net:8443",
        ] {
            let why = open(other).unwrap_err();
            assert!(
                why.contains(
                    "is this yard's sign-in at https://south.example.net, and is not sent to"
                ),
                "{why}"
            );
            assert!(why.contains("Sign in to the yard at"), "{why}");
            assert!(!why.contains("kratos-dev-south"), "{why}");
            assert_eq!(
                session_for(
                    &dir.path().join("yard-south.session"),
                    &Address::parse(other).unwrap()
                ),
                Err(why)
            );
        }
    }

    #[test]
    fn a_kept_session_is_private_and_bound_to_its_edge() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("yard.session");
        let address = Address::parse("https://south.example.net").unwrap();
        let session = "kratos-dev-south";

        token_place(&file)
            .unwrap()
            .keep_as(session, Some(&address), SESSION_KIND)
            .unwrap();

        #[cfg(unix)]
        assert_eq!(
            fs::metadata(&file).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            format!("{session}\n{FOOTPLATE_SESSION}\n{address}\n")
        );
        assert_eq!(session_for(&file, &address).unwrap(), session);
        assert!(is_managed_session_file(&file));
    }

    #[test]
    fn a_session_file_open_to_others_or_holding_none_is_refused() {
        // No file mode holds root: what is refused below for another
        // user is let through here. Nor is there a mode on Windows, and
        // a file holding none is the one case left there.
        #[cfg(unix)]
        if running_as_root() {
            eprintln!("skipped: root (euid 0) is not held by a file's mode");
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("settings.json");
        let at = |session: &str| {
            Settings::default()
                .with_yard(
                    None,
                    settings::Yard::hosted(
                        "south",
                        "https://south.example.net",
                        "yard-south.token",
                        session,
                    ),
                    Some(&settings),
                )
                .unwrap()
                .opening("south")
        };
        let env = Env::default();
        #[cfg(unix)]
        for mode in [0o644, 0o640] {
            let file = file_of_mode(dir.path(), "open.session", mode, "kratos-dev-south\n");
            let why = env.open(&at("open.session"), Some(&settings)).unwrap_err();
            assert!(
                why.contains(&format!("is open to others (mode {mode:04o})")),
                "{why}"
            );
            assert!(
                why.ends_with(&format!("chmod 600 {}", file.display())),
                "{why}"
            );
        }
        for none in ["", "\n", "two words"] {
            let file = file_of_mode(dir.path(), "none.session", 0o600, none);
            let why = env.open(&at("none.session"), Some(&settings)).unwrap_err();
            assert!(why.contains("holds no session"), "{none:?}: {why}");
            assert!(
                session_for(&file, &Address::parse("https://south.example.net").unwrap()).is_err()
            );
        }
    }

    #[test]
    fn a_session_file_shared_or_the_token_s_is_refused_until_they_differ() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("settings.json");
        file_of_mode(dir.path(), "yard.token", 0o600, TOKEN);
        // Only a list edited by hand comes to this.
        fs::write(
            &settings,
            r#"{"yards": [{"name": "mac", "address": "https://mac.example.net", "token_file": "yard.token"},
                          {"name": "south", "address": "https://south.example.net", "token_file": "yard-south.token", "session_file": "yard.token"},
                          {"name": "twin", "address": "https://twin.example.net", "token_file": "yard-twin.token", "session_file": "yard-twin.token"}]}"#,
        )
        .unwrap();
        let set = Settings::read(&settings);
        let env = Env::default();
        let why = env
            .open(&set.clone().opening("south"), Some(&settings))
            .unwrap_err();
        assert!(
            why.starts_with(&format!(
                "The yard south keeps its session in the file the yard mac keeps a token in, {}",
                dir.path().join("yard.token").display()
            )),
            "{why}"
        );
        let why = env
            .open(&set.clone().opening("twin"), Some(&settings))
            .unwrap_err();
        assert!(
            why.starts_with(&format!(
                "The yard twin keeps its session in its device token's file, {}",
                dir.path().join("yard-twin.token").display()
            )),
            "{why}"
        );
        // The direct yard opens as ever: the sharing is the hosted one's
        // to answer.
        assert_eq!(env.session_of(&set, "mac", Some(&settings)), Ok(None));
    }

    #[test]
    fn only_a_well_formed_session_file_is_managed() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("yard.session");
        keep_session_token(&file, "kratos-dev-south").unwrap();
        assert!(is_managed_session_file(&file));
        // The markers do not cross: neither file is the other's kind.
        assert!(!is_managed_token_file(&file));
        let token = dir.path().join("yard.token");
        keep_token(&token, TOKEN).unwrap();
        assert!(is_managed_token_file(&token));
        assert!(!is_managed_session_file(&token));

        fs::write(
            &file,
            format!("kratos-dev-south\n{FOOTPLATE_SESSION}\nnot-an-address\nextra\n"),
        )
        .unwrap();
        assert!(!is_managed_session_file(&file));
    }

    #[test]
    fn signing_in_keeps_the_session_with_its_edge_for_its_user_alone() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("yard-south.session");
        let address = Address::parse("https://south.example.net").unwrap();
        keep_session(&file, "kratos-dev-south", &address).unwrap();
        // Mode 0600 (on unix), the session's marker, the edge's address,
        // and the session reads back for that edge.
        #[cfg(unix)]
        assert_eq!(
            fs::metadata(&file).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            "kratos-dev-south\n!footplate-session-v1\nhttps://south.example.net\n"
        );
        assert!(is_managed_session_file(&file));
        assert!(!is_managed_token_file(&file));
        assert_eq!(session_for(&file, &address).unwrap(), "kratos-dev-south");
        // And for no other edge.
        let elsewhere = Address::parse("https://north.example.net").unwrap();
        assert!(session_for(&file, &elsewhere).is_err());
    }

    #[test]
    fn the_settings_file_is_no_token_file_and_a_socket_is_a_whole_path() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("settings.json");
        // Only a list edited by hand comes to either.
        fs::write(
            &settings,
            r#"{"yards": [{"name": "mac", "address": "https://mac.example.net", "token_file": "settings.json"},
                          {"name": "shop", "socket": "run/yard.sock"}]}"#,
        )
        .unwrap();
        let set = Settings::read(&settings);
        let whole = settings.to_str().unwrap();
        #[cfg_attr(not(unix), allow(unused_mut))]
        let mut owns = vec!["settings.json", whole];
        #[cfg(unix)]
        {
            let link = dir.path().join("link.token");
            std::os::unix::fs::symlink(&settings, &link).unwrap();
            owns.push("link.token");
        }
        for own in owns {
            let why = token_path(own, Some(&settings)).unwrap_err();
            assert!(
                why.contains("it is the file the settings are kept in"),
                "{own}: {why}"
            );
        }
        let env = Env::default();
        assert!(env.token_of(&set, "mac", Some(&settings)).is_err());
        assert!(
            env.open(&set.clone().opening("mac"), Some(&settings))
                .is_err()
        );
        // Removing that yard leaves the settings where they are.
        let (less, left, _) = set.clone().without("mac", Some(&settings));
        assert_eq!(left, settings::TokenLeft::None);
        assert!(settings.exists() && less.yard("mac").is_none());

        // A yard of this machine is a socket's, which Windows has not.
        let why = env.open(&set.opening("shop"), Some(&settings)).unwrap_err();
        #[cfg(unix)]
        assert!(
            why.starts_with("\"run/yard.sock\" is no path of a socket: the yard shop"),
            "{why}"
        );
        #[cfg(not(unix))]
        assert_eq!(why, NO_NEAR_YARD);
    }

    #[test]
    fn a_token_file_open_to_others_is_refused_with_the_reason() {
        // No file mode holds root: what is refused below for another
        // user is let through here. Nor is there a mode on Windows, where
        // a file missing or holding no token is the cases left.
        #[cfg(unix)]
        if running_as_root() {
            eprintln!("skipped: root (euid 0) is not held by a file's mode");
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let env = |file: PathBuf| Env {
            yard: Some("https://mac.example.net".into()),
            token_file: Some(file),
            ..Env::default()
        };
        #[cfg(unix)]
        for mode in [0o644, 0o640, 0o604, 0o660] {
            let file = file_of_mode(dir.path(), "open.token", mode, TOKEN);
            let why = env(file.clone())
                .open(&Settings::default(), None)
                .unwrap_err();
            assert!(
                why.contains(&format!("is open to others (mode {mode:04o})")),
                "{why}"
            );
            assert!(
                why.ends_with(&format!("chmod 600 {}", file.display())),
                "{why}"
            );
        }
        // A file nobody can write cannot have its yard bound to it. Windows
        // sets no mode to make one so.
        #[cfg(unix)]
        {
            let read_only = file_of_mode(dir.path(), "mine.token", 0o400, TOKEN);
            let why = token_for(
                &read_only,
                &Address::parse("https://mac.example.net").unwrap(),
            )
            .unwrap_err();
            assert!(
                why.contains("cannot be safely bound") && why.contains("no request was sent"),
                "{why}"
            );
            assert!(env(read_only).open(&Settings::default(), None).is_err());
        }
        // No file, and one that holds no token.
        let why = env(dir.path().join("gone.token"))
            .open(&Settings::default(), None)
            .unwrap_err();
        assert!(why.starts_with("This device has no token"), "{why}");
        for none in ["", "\n", "two words", "a\nb"] {
            let file = file_of_mode(dir.path(), "none.token", 0o600, none);
            let why = env(file).open(&Settings::default(), None).unwrap_err();
            assert!(why.contains("holds no token"), "{none:?}: {why}");
        }
    }

    #[test]
    fn a_token_is_kept_for_its_user_alone_and_read_back() {
        let dir = tempfile::tempdir().unwrap();
        // The directory is not there before the first pairing.
        let file = dir.path().join("footplate/yard.token");
        keep_token(&file, "yardr-dev-one").unwrap();
        assert_eq!(read_token(&file).unwrap(), "yardr-dev-one");
        #[cfg(unix)]
        assert_eq!(
            fs::metadata(&file).unwrap().permissions().mode() & 0o777,
            0o600
        );
        // The next pairing's replaces it, also where the last was left open.
        #[cfg(unix)]
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
        keep_token(&file, "yardr-dev-two").unwrap();
        assert_eq!(read_token(&file).unwrap(), "yardr-dev-two");
        assert!(!dir.path().join("footplate/yard.token.new").exists());
    }

    #[test]
    fn a_token_is_kept_with_the_address_of_its_yard_before_it_is_opened() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("tokens/yard.token");
        let mac = Address::parse("https://mac.example.net").unwrap();
        let other = Address::parse("https://plantime.example.net").unwrap();

        // The place is there before the token is, and private; without a
        // token it leaves nothing, and the file that was there stays.
        let place = token_place(&file).unwrap();
        let beside = || fs::read_dir(dir.path().join("tokens")).unwrap().count();
        assert_eq!(beside(), 1);
        assert!(!file.exists());
        #[cfg(unix)]
        assert_eq!(fs::metadata(&place.new).unwrap().mode() & 0o777, 0o600);
        drop(place);
        assert_eq!(beside(), 0);

        token_place(&file).unwrap().keep(TOKEN, &mac).unwrap();
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            format!("{TOKEN}\n{FOOTPLATE_TOKEN}\nhttps://mac.example.net\n")
        );
        assert_eq!(beside(), 1);
        assert!(is_managed_token_file(&file));
        // It was never opened, and is of its yard alone already.
        assert!(
            token_for(&file, &other)
                .unwrap_err()
                .contains("is not sent to")
        );
        assert_eq!(token_for(&file, &mac).unwrap(), TOKEN);

        // What cannot be a token's file is said before there is a token.
        assert!(token_place(dir.path()).is_err());
        assert!(token_place(&file.join("yard.token")).is_err());
    }

    // The other kind is a socket, which only a unix system has.
    #[cfg(unix)]
    #[test]
    fn a_token_path_of_another_kind_is_refused_without_reading_or_replacing_it() {
        use std::os::unix::fs::FileTypeExt;
        use std::os::unix::net::UnixListener;

        let dir = tempfile::tempdir().unwrap();
        let socket = dir.path().join("yard.token");
        let listener = UnixListener::bind(&socket).unwrap();
        drop(listener);

        let why =
            token_for(&socket, &Address::parse("https://mac.example.net").unwrap()).unwrap_err();
        assert!(why.contains("not a regular file"), "{why}");
        assert!(keep_token(&socket, TOKEN).is_err());
        assert!(
            fs::symlink_metadata(&socket)
                .unwrap()
                .file_type()
                .is_socket()
        );
    }

    #[cfg(unix)]
    #[test]
    fn reading_a_symlink_follows_it_but_pairing_replaces_only_the_link() {
        let dir = tempfile::tempdir().unwrap();
        let target = file_of_mode(dir.path(), "external.token", 0o600, TOKEN);
        let link = dir.path().join("yard.token");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        let address = Address::parse("https://mac.example.net").unwrap();

        assert_eq!(token_for(&link, &address).unwrap(), TOKEN);
        assert!(
            fs::read_to_string(&target)
                .unwrap()
                .contains("https://mac.example.net")
        );

        keep_token(&link, "yardr-dev-new").unwrap();
        assert!(
            !fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(read_token(&link).unwrap(), "yardr-dev-new");
        assert!(
            fs::read_to_string(target)
                .unwrap()
                .contains("https://mac.example.net")
        );
    }

    #[test]
    fn what_a_qr_code_holds_is_an_address_and_a_code() {
        let both = |a: &str, c: &str| (a.to_string(), c.to_string());
        assert_eq!(
            typed(" https://mac.example.net/ ", " K7QM-2XPD "),
            both("https://mac.example.net", "K7QM-2XPD")
        );
        assert_eq!(
            typed("https://mac.example.net#K7QM-2XPD", ""),
            both("https://mac.example.net", "K7QM-2XPD")
        );
        // The code typed beside it is the newer one.
        assert_eq!(
            typed("https://mac.example.net#K7QM-2XPD", "abcd efgh"),
            both("https://mac.example.net", "abcd efgh")
        );
        assert_eq!(typed("", ""), both("", ""));
    }

    #[test]
    fn a_qr_code_s_third_and_fourth_fields_name_the_yard_and_its_channel_key() {
        let key = e2e::channel_public(&[9u8; 32]);
        // Through the edge: address, code, yard, channel.
        let text = pairing_text(
            &format!("https://my.yardr.dev#K7QM-2XPD#mckean/airy#{key}"),
            "",
        );
        assert_eq!(text.address, "https://my.yardr.dev");
        assert_eq!(text.code, "K7QM-2XPD");
        assert_eq!(text.channel.as_deref(), Some(key.as_str()));
        // The same QR pasted for the code names the same four.
        let text = pairing_text("", &format!("https://my.yardr.dev#K7QM-2XPD##{key}"));
        assert_eq!(text.code, "K7QM-2XPD");
        assert_eq!(text.channel.as_deref(), Some(key.as_str()));
        // A code typed beside a QR wins, and the QR's channel stands.
        let text = pairing_text(&format!("https://mac.example.net#OLD#{key}"), "K7QM-2XPD");
        assert_eq!(text.code, "K7QM-2XPD");
        // No fourth field: no channel, and a typed code names none.
        let text = pairing_text("https://mac.example.net", "K7QM-2XPD");
        assert_eq!(text.channel, None);
    }

    #[test]
    fn a_channel_key_is_kept_beside_its_token_for_its_yard_alone() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("yard-mac.token");
        let mac = Address::parse("https://mac.example.net").unwrap();
        let other = Address::parse("https://other.example.net").unwrap();
        let key = e2e::ChannelKey::generate().unwrap();
        let yard = e2e::ChannelKey::generate().unwrap();

        // Nothing kept: no channel, and the yard is called plainly.
        assert!(channel_for(&file, &mac).unwrap().is_none());
        keep_channel(&file, &key.private, &yard.public, &mac).unwrap();
        let kept = channel_for(&file, &mac).unwrap().unwrap();
        assert_eq!(kept.private, key.private);
        assert_eq!(kept.yard_public, yard.public);
        assert!(is_managed_channel_file(&file));
        // Of another yard: refused, and sent nowhere.
        assert!(
            channel_for(&file, &other)
                .unwrap_err()
                .contains("Pair this device with the yard at")
        );
        // A file holding no channel key is refused, not read plainly.
        file_of_mode(dir.path(), "yard-mac.token.key", 0o600, "yardr-dev-fake\n");
        assert!(
            channel_for(&file, &mac)
                .unwrap_err()
                .contains("holds no channel key")
        );
        assert!(!is_managed_channel_file(&file));
    }

    #[test]
    fn a_pairing_does_not_leave_a_token_when_its_channel_key_cannot_be_kept() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("yard.token");
        let address = Address::parse("https://yard.example.net").unwrap();
        let device = e2e::ChannelKey::generate().unwrap();
        let yard = e2e::ChannelKey::generate().unwrap();

        // The control: with its places made before the code is sent and the
        // yard's key learned after (as a typed code's run answers it), the
        // pairing keeps the key, and then the token.
        let kept = dir.path().join("yard-kept.token");
        let token = token_place(&kept).unwrap();
        let channel = channel_place(&kept, &device.private).unwrap();
        assert!(
            keep_pair(
                token,
                Some((channel, yard.public)),
                "yardr-dev-token",
                &address
            )
            .is_ok()
        );
        let pinned = channel_for(&kept, &address).unwrap().unwrap();
        assert_eq!(pinned.private, device.private);
        assert_eq!(pinned.yard_public, yard.public);
        assert_eq!(read_token(&kept).unwrap(), "yardr-dev-token");

        let token = token_place(&file).unwrap();
        let channel = channel_place(&file, &device.private).unwrap();

        // A target taken after both private temporary files are ready
        // stands in for a late rename failure while the disk changes.
        fs::create_dir(key_path(&file)).unwrap();
        assert!(matches!(
            keep_pair(
                token,
                Some((channel, yard.public)),
                "yardr-dev-token",
                &address
            ),
            Err(PairingKeepError::Channel(_))
        ));
        assert!(!file.exists());
    }

    #[test]
    fn the_voice_key_is_kept_for_its_user_alone_and_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("footplate/settings.json");
        // The directory is not there before the first keep.
        let file = dir.path().join("footplate").join(VOICE_KEY_FILE);
        keep_voice_key(&file, "sk-voice-test-key").unwrap();
        assert_eq!(
            voice_key_as(None, Some(&settings)).unwrap(),
            "sk-voice-test-key"
        );
        #[cfg(unix)]
        assert_eq!(
            fs::metadata(&file).unwrap().permissions().mode() & 0o777,
            0o600
        );
        // The marker under it, and no address: the key is for OpenAI,
        // not for one yard.
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            "sk-voice-test-key\n!footplate-voice-v1\n"
        );
        // Kept again it replaces the last, also where the last was left
        // open, and the ends are trimmed.
        #[cfg(unix)]
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
        keep_voice_key(&file, "  sk-voice-second-key\n").unwrap();
        assert_eq!(
            voice_key_as(None, Some(&settings)).unwrap(),
            "sk-voice-second-key"
        );
        // What is no key is refused, the key never named, and nothing
        // written.
        for none in ["", "two words", "a\nb"] {
            let why = keep_voice_key(&file, none).unwrap_err();
            assert!(why.contains("is no voice key"), "{none:?}: {why}");
            assert!(!why.contains("sk-voice"), "{why}");
        }
        assert_eq!(
            voice_key_as(None, Some(&settings)).unwrap(),
            "sk-voice-second-key"
        );
    }

    /// A key stands where the environment has one or the file is there, which
    /// is not read for it: a blank one is none, and no home keeps none.
    #[test]
    fn a_voice_key_stands_where_the_environment_or_the_file_has_one() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("settings.json");
        let env = |key: &str| Some(key.to_string());
        assert!(!voice_key_stands_as(None, None));
        for blank in [None, env(""), env("  \n ")] {
            assert!(!voice_key_stands_as(blank, Some(&settings)));
        }
        assert!(voice_key_stands_as(env("sk-voice-env-key"), None));
        // A folder of its name is no key; a file is, whatever it holds.
        let file = dir.path().join(VOICE_KEY_FILE);
        fs::create_dir(&file).unwrap();
        assert!(!voice_key_stands_as(None, Some(&settings)));
        fs::remove_dir(&file).unwrap();
        fs::write(&file, "").unwrap();
        assert!(voice_key_stands_as(None, Some(&settings)));
        assert!(voice_key_stands_as(env(" "), Some(&settings)));
    }

    #[test]
    fn the_environment_s_voice_key_wins_over_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("settings.json");
        keep_voice_key(&dir.path().join(VOICE_KEY_FILE), "sk-voice-filed-key").unwrap();
        // Set, the environment's is read and the file is not: not even
        // a file that would be refused.
        for env in ["sk-voice-env-key", "  sk-voice-env-key\n"] {
            assert_eq!(
                voice_key_as(Some(env.to_string()), Some(&settings)).unwrap(),
                "sk-voice-env-key"
            );
        }
        #[cfg(unix)]
        {
            let file = dir.path().join(VOICE_KEY_FILE);
            fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
            assert_eq!(
                voice_key_as(Some("sk-voice-env-key".to_string()), Some(&settings)).unwrap(),
                "sk-voice-env-key"
            );
            fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
        }
        // An environment's key that is none is said, the key never
        // named, while an empty one is unset: the file is read.
        let why = voice_key_as(Some("two words".to_string()), Some(&settings)).unwrap_err();
        assert!(
            why.contains("FOOTPLATE_OPENAI_KEY is no voice key"),
            "{why}"
        );
        assert!(!why.contains("two words"), "{why}");
        for empty in ["", "  \n "] {
            assert_eq!(
                voice_key_as(Some(empty.to_string()), Some(&settings)).unwrap(),
                "sk-voice-filed-key"
            );
        }
        // With neither, why there is none: no home, or no key kept.
        assert_eq!(
            voice_key_as(None, None).unwrap_err(),
            "There is no home directory to keep the voice key in. Set FOOTPLATE_OPENAI_KEY."
        );
        fs::remove_file(dir.path().join(VOICE_KEY_FILE)).unwrap();
        let why = voice_key_as(None, Some(&settings)).unwrap_err();
        assert!(why.starts_with("There is no voice key: "), "{why}");
        assert!(
            why.contains("Voice section") && why.contains("FOOTPLATE_OPENAI_KEY"),
            "{why}"
        );
    }

    #[test]
    fn a_voice_key_file_open_to_others_or_holding_none_is_refused() {
        // No file mode holds root: what is refused below for another
        // user is let through here. Nor is there a mode on Windows, where
        // a file holding no key is the case left.
        #[cfg(unix)]
        if running_as_root() {
            eprintln!("skipped: root (euid 0) is not held by a file's mode");
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("settings.json");
        let read = || voice_key_as(None, Some(&settings));
        #[cfg(unix)]
        for mode in [0o644, 0o640, 0o604, 0o660] {
            file_of_mode(dir.path(), VOICE_KEY_FILE, mode, "sk-voice-test-key\n");
            let why = read().unwrap_err();
            assert!(
                why.contains(&format!("is open to others (mode {mode:04o})")),
                "{why}"
            );
            assert!(why.contains("calls OpenAI as you"), "{why}");
            assert!(!why.contains("sk-voice"), "{why}");
        }
        // One that holds no key: empty, two words, two lines, or a third
        // line that is no address where footplate kept none.
        for none in [
            "",
            "\n",
            "two words",
            "a\nb",
            // A voice key has no markerless legacy format, and yard or
            // hosted credentials carry their address instead of the
            // voice-key marker.
            "sk-voice-test-key",
            "yardr-dev-kept\nhttps://mac.example.net\n",
            "sk-voice-test-key\nhttps://mac.example.net\n",
            "sk-voice-test-key\n!footplate-voice-v1\nextra\n",
            "sk-voice-test-key\n!footplate-voice-v1\nhttps://mac.example.net\n",
        ] {
            file_of_mode(dir.path(), VOICE_KEY_FILE, 0o600, none);
            let why = read().unwrap_err();
            assert!(why.contains("holds no voice key"), "{none:?}: {why}");
        }
        // A yard's token or session file is never taken for the voice
        // key, and the voice key never for a token.
        let token = dir.path().join("yard.token");
        keep_token(&token, TOKEN).unwrap();
        let session = dir.path().join("yard.session");
        keep_session_token(&session, "kratos-dev-south").unwrap();
        let key = dir.path().join(VOICE_KEY_FILE);
        keep_voice_key(&key, "sk-voice-test-key").unwrap();
        for foreign in [
            fs::read_to_string(&token).unwrap(),
            fs::read_to_string(&session).unwrap(),
        ] {
            fs::write(&key, &foreign).unwrap();
            let why = read().unwrap_err();
            assert!(why.contains("holds no voice key"), "{foreign:?}: {why}");
        }
        fs::write(&token, fs::read_to_string(&key).unwrap()).unwrap();
        assert!(read_token(&token).is_err());
    }
}
