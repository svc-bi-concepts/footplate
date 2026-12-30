//! yardr's release key and the check of a minisign signature against it,
//! which says that bytes came from whoever releases yardr. Plugins holds a
//! view's catalog to it (plugins.rs).

use minisign_verify::{PublicKey, Signature};
use std::error::Error;

/// The public half of the key yardr's releases are signed with.
pub(crate) const RELEASE: &str = "RWSzUPGBbv7MDqH+nnbNmYdOm20UTkuk7eC5e6XuVtYRwZtaEZRlV/WB";

/// The key to check against: the release key, but in a debug build the one
/// it was compiled with, where it was given one.
pub(crate) fn key() -> &'static str {
    #[cfg(debug_assertions)]
    if let Some(k) = option_env!("FOOTPLATE_DEMO_PLUGIN_KEY") {
        return k;
    }
    RELEASE
}

/// Why a signature was not taken. The words are the caller's, which knows
/// what was signed.
#[derive(Debug)]
pub(crate) enum Refusal {
    /// The file is not a minisign signature.
    Signature,
    /// The key did not make it over these bytes.
    Unverified,
    /// The signature is not text, or the key is no key, in the words of
    /// whatever read it.
    Other(Box<dyn Error + Send + Sync>),
}

/// Whether `sig`, a minisign signature file, is `pin`'s over `data`.
pub(crate) fn minisign(data: &[u8], sig: &[u8], pin: &str) -> Result<(), Refusal> {
    let text = std::str::from_utf8(sig).map_err(|e| Refusal::Other(e.into()))?;
    let signature = Signature::decode(text).map_err(|_| Refusal::Signature)?;
    PublicKey::from_base64(pin)
        .map_err(|e| Refusal::Other(e.into()))?
        .verify(data, &signature, false)
        .map_err(|_| Refusal::Unverified)
}
