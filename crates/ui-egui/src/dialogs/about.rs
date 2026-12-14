use craft::ui::dialog::{DialogHost, DialogId};
use craft::ui::patterns::form_dialogs::{AboutImage, AboutInfo, AboutLayout, AboutLink, AboutTab, HostedAbout};
use deckcraft_engine::links;
use serde_json::Value;

use crate::SlideApp;

/// Product information shared by every opening of About.
fn about_info() -> AboutInfo {
    use deckcraft_engine::brand;
    let mut blurb = format!(
        "{}\n{}",
        tl!("Presentations and slide shows, rebuilt from scratch in pure Rust."),
        tl!("An open-source, clean-room project. Not affiliated with Microsoft.")
    );
    // Tinta Office: a rebranded build names its publisher and the app it is based on, and sends
    // people to its own support page and website instead of the ArtCraft community.
    if brand::REBRANDED {
        if let Some(publisher) = brand::PUBLISHER {
            blurb.push_str(&format!("\n{}", crate::i18n::tf("Published by {publisher}.", &[("publisher", publisher)])));
        }
        blurb.push_str(&format!("\n{}", tl!("Based on DeckCraft by the ArtCraft team.")));
    }
    let info = AboutInfo::new(crate::flavor::app_name(), blurb, build_version());
    if brand::REBRANDED {
        info.mark(AboutImage::svg(crate::flavor::app_name(), include_bytes!("../../../../assets/app-icon/deckcraft.svg")))
            .community(AboutLink::new(tl!("Get help and support"), brand::SUPPORT))
            .links([
                AboutLink::new(brand::APP_PAGE.trim_start_matches("https://"), brand::APP_PAGE),
                AboutLink::new(tl!("Source on GitHub"), brand::GITHUB),
            ])
            .built_with(tl!("MIT OR Apache-2.0 · © 2026 ArtCraft Team and the DeckCraft contributors"))
    } else {
        info.mark(AboutImage::svg(crate::flavor::app_name(), include_bytes!("../../../../assets/app-icon/deckcraft-mark.svg")))
            .community(AboutLink::new(tl!("Join our community on Discord"), links::DISCORD))
            .links([AboutLink::new("getartcraft.com/apps/deckcraft", links::APP_PAGE), AboutLink::new(tl!("Source on GitHub"), links::GITHUB)])
            .built_with(tl!("MIT OR Apache-2.0 · © 2026 ArtCraft Team and the DeckCraft contributors"))
    }
}

/// "Version X.Y.Z", with the build of [`build_version`].
pub fn version_line() -> String {
    format!("Version {}", build_version())
}

/// "X.Y.Z" plus, for release builds, the short commit and build date. The version comes from
/// `[workspace.package] version` (the single source of truth, `cargo xtask version`); the release
/// workflow sets `DECKCRAFT_BUILD_SHA` / `DECKCRAFT_BUILD_DATE` at build time.
fn build_version() -> String {
    let mut s = crate::flavor::version().to_string();
    let sha = option_env!("DECKCRAFT_BUILD_SHA").map(|s| s.get(..9).unwrap_or(s)).filter(|s| !s.is_empty());
    let date = option_env!("DECKCRAFT_BUILD_DATE").filter(|s| !s.is_empty());
    match (sha, date) {
        (Some(sha), Some(date)) => s.push_str(&format!(" ({sha}, {date})")),
        (Some(x), None) | (None, Some(x)) => s.push_str(&format!(" ({x})")),
        (None, None) => {}
    }
    s
}

/// Opens the product information or the requested credits tab.
pub(crate) fn open(_app: &mut SlideApp, _ctx: &egui::Context, host: &mut DialogHost, params: &Value) -> Result<Option<DialogId>, String> {
    let tab = match params.get("tab").and_then(Value::as_str) {
        Some("contributors") => AboutTab::Contributors,
        Some("models") => AboutTab::Models,
        _ => AboutTab::About,
    };
    Ok(Some(host.open(HostedAbout::new(about_info(), super::credits::credits()).layout(AboutLayout::Column).tab(tab))))
}

/// Opens each activated product or contributor link once, including across passes of a frame.
pub(crate) fn pump(app: &mut SlideApp, _ctx: &egui::Context, host: &mut DialogHost) {
    if let Some(url) = host.get_mut::<HostedAbout>().and_then(HostedAbout::take_link) {
        app.open_url(&url);
    }
}
