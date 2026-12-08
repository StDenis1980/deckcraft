//! The stable settings folder by the platform's convention, shared with `deckcraft-cli`, which
//! finds the open window's agent connection and the agent settings there (`app_dirs.rs` has the
//! whole resolution, Nightly profiles included).

use std::ffi::OsString;
use std::path::PathBuf;

/// The platform's settings directory. Read from the environment every call, so tests can vary it.
pub fn platform_dir(env: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    // A rebranded build (crates/brand) keeps its settings under its own name.
    let brand = deckcraft_engine::brand::NAME;
    if cfg!(target_os = "macos") {
        env("HOME").map(|h| PathBuf::from(h).join("Library/Application Support").join(brand))
    } else if cfg!(windows) {
        env("APPDATA").map(|a| PathBuf::from(a).join(brand))
    } else {
        // An empty or relative XDG_CONFIG_HOME is ignored, as the XDG Base Directory spec says.
        env("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|c| c.is_absolute())
            .or_else(|| env("HOME").map(|h| PathBuf::from(h).join(".config")))
            .map(|c| c.join(deckcraft_engine::brand::SLUG))
    }
}
