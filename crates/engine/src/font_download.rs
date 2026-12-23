//! Fonts a presentation uses that this computer lacks and Google Fonts offers: which ones, and a
//! download that only runs with the user's consent (the font store's network setting, off until
//! the user turns it on). An agent can use the download only while the user has it on; it can
//! never turn it on. The store installs into the folder every Craft app's font catalog reads, so
//! a downloaded font is found by [`FontDb`](deckcraft_fonts::FontDb) after a rescan and in later
//! runs.

use serde::Serialize;

/// A missing font Google Fonts has, and what downloading it costs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Offer {
    pub family: String,
    /// The family's name as the index spells it.
    #[serde(rename = "indexName")]
    pub index_name: String,
    pub files: usize,
    pub bytes: u64,
}

/// The families among `missing` that the built-in Google Fonts and Noto indexes have, in the
/// order given, without duplicates. No request is made: the indexes are compiled in.
#[cfg(not(target_arch = "wasm32"))]
pub fn offers(missing: &[String]) -> Vec<Offer> {
    let Ok(index) = craft_font_store::Index::bundled() else { return Vec::new() };
    let mut seen = std::collections::HashSet::new();
    missing
        .iter()
        .filter_map(|name| {
            let fam = index.families_named(name).find(|f| f.is_curated())?;
            seen.insert(fam.family.to_lowercase()).then(|| Offer {
                family: name.clone(),
                index_name: fam.family.clone(),
                files: fam.files.len(),
                bytes: fam.files.iter().map(|f| f.size).sum(),
            })
        })
        .collect()
}

/// The browser keeps fonts elsewhere: nothing is offered.
#[cfg(target_arch = "wasm32")]
pub fn offers(_missing: &[String]) -> Vec<Offer> {
    Vec::new()
}

/// Whether the user has allowed font downloads.
#[cfg(not(target_arch = "wasm32"))]
pub fn network_allowed() -> bool {
    store(true).is_some_and(|s| s.network() == craft_font_store::Network::On)
}

#[cfg(target_arch = "wasm32")]
pub fn network_allowed() -> bool {
    false
}

#[cfg(not(target_arch = "wasm32"))]
fn store(user: bool) -> Option<craft_font_store::FontStore> {
    let env = craft_font_catalog::FontEnv::from_process();
    if user { craft_font_store::FontStore::for_user(&env) } else { craft_font_store::FontStore::for_agent(&env) }
}

/// Downloads and installs `families` (names from [`offers`]) and rescans the fonts, returning the
/// ones installed. `user` is true only for the app's own interface after the user said yes: it
/// then turns the network setting on (`consent`), as the store's rules allow for no one else. An
/// agent (`user` false) gets an error while the setting is off.
#[cfg(not(target_arch = "wasm32"))]
pub fn install(families: &[String], user: bool, consent: bool) -> Result<Vec<String>, String> {
    use craft_font_store::{Cancel, Network};
    let store = store(user).ok_or("this computer has no per-user font folder")?;
    if store.network() != Network::On {
        if user && consent {
            store.enable_network().map_err(|e| e.to_string())?;
        } else {
            return Err("font downloads are off: the user turns them on when asked to download a font".into());
        }
    }
    let index = craft_font_store::Index::bundled().map_err(|e| e.to_string())?;
    let cancel = Cancel::new();
    let mut done = Vec::new();
    let mut failed = Vec::new();
    for name in families {
        let Some(fam) = index.families_named(name).find(|f| f.is_curated()) else {
            failed.push(format!("{name}: not in Google Fonts"));
            continue;
        };
        match store.install_family(&index, fam, &cancel, &mut |_| {}) {
            Ok(_) => done.push(name.clone()),
            Err(e) => failed.push(format!("{name}: {e}")),
        }
    }
    if !done.is_empty() {
        deckcraft_fonts::FontDb::global().load_system_fonts();
    }
    if done.is_empty() && !failed.is_empty() {
        return Err(failed.join("; "));
    }
    Ok(done)
}

#[cfg(target_arch = "wasm32")]
pub fn install(_families: &[String], _user: bool, _consent: bool) -> Result<Vec<String>, String> {
    Err("fonts can't be downloaded in the browser".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn google_fonts_families_are_offered_and_unknown_ones_are_not() {
        let missing = vec!["Bebas Neue".to_string(), "Qqq Nonexistent Sans".to_string(), "bebas neue".to_string()];
        let offers = offers(&missing);
        assert_eq!(offers.len(), 1, "one known family, once: {offers:?}");
        assert_eq!(offers[0].family, "Bebas Neue");
        assert!(offers[0].files > 0 && offers[0].bytes > 0);
    }

    #[test]
    fn an_agent_cannot_download_while_the_user_has_not_allowed_it() {
        // Point the store at an empty folder so the user's own setting is not read or changed.
        let dir = std::env::temp_dir().join(format!("deckcraft-font-dl-{}", std::process::id()));
        let store = craft_font_store::FontStore::new(dir.clone(), craft_font_store::Caller::Agent);
        assert_eq!(store.network(), craft_font_store::Network::Off, "off until the user turns it on");
        assert!(store.enable_network().is_err(), "an agent can never turn it on");
        let _ = std::fs::remove_dir_all(dir);
    }
}
