//! Tinta Office: keyboard shortcuts the user can change, and export and import of all settings.
//!
//! The framework's shortcuts dialog edits the command catalogue's bindings; its overrides live in
//! [`crate::UiState::shortcuts`] (so they are saved with the rest of the interface state) and go to
//! the command input every frame. The settings file is the suite's `craft-settings` bundle:
//! `{"format","version","app","settings":{"ui","prefs"}}`. DeckCraft keeps no passwords or tokens;
//! what stays on the machine is listed in [`EXCLUDED_UI`] and [`EXCLUDED_PREFS`].

use std::sync::Arc;

use craft::host::{PickId, PickRequest, Picked};
use craft::keymap::{Binding, Keymap, Overrides};
use craft::menu::shortcuts::{DialogState, Options, Outcome, ShortcutsDialog};
use craft::ui::dialog::{DialogHost, DialogId, DialogResult, DialogStack, StackDialog, dialog_id};
use egui::{Context, Ui};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{SlideApp, UiState};
use deckcraft_engine::Prefs;

const KEY: &str = "keyboard";

/// The user's custom shortcuts. Shared (`Arc`) so the command input can tell a change by identity,
/// and a wrapper because `Overrides` has no `PartialEq`, which the settings store needs.
#[derive(Clone, Debug, Default)]
pub struct Shortcuts(Arc<Overrides>);

impl Shortcuts {
    pub(crate) fn new(overrides: Overrides) -> Self {
        Shortcuts(Arc::new(overrides))
    }

    /// The overrides, shared.
    pub(crate) fn shared(&self) -> Arc<Overrides> {
        self.0.clone()
    }
}

impl PartialEq for Shortcuts {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || self.0.iter().eq(other.0.iter())
    }
}

impl Serialize for Shortcuts {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(s)
    }
}

impl<'de> Deserialize<'de> for Shortcuts {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Overrides::deserialize(d).map(Shortcuts::new)
    }
}

/// Only combinations with Ctrl/⌘, Alt or a function key can be assigned (plain letters type text).
fn assignable(binding: &Binding) -> bool {
    let chord = &binding.trigger.chord;
    chord.mods.cmd || chord.mods.ctrl || chord.mods.alt || chord.is_function_key()
}

/// The shortcuts window: the framework dialog over a copy of the app's keymap. Each edit applies
/// at once, so there is no Cancel; [`pump`] copies the overrides to the settings.
struct KeysDialog {
    keymap: Option<Keymap>,
    state: DialogState,
    pending: Option<Overrides>,
}

fn options() -> Options {
    Options::default().with(|o| {
        o.sort_by_label = true;
        o.size = Some(egui::vec2(760.0, 640.0));
        o.title = Some(tl!("Keyboard Shortcuts").to_string());
        o.accept = Some(Box::new(|_, binding: &Binding| {
            if assignable(binding) { Ok(()) } else { Err(tl!("Use a key combination with Ctrl, Alt or a function key.").to_string()) }
        }));
    })
}

impl StackDialog for KeysDialog {
    type Result = Option<Overrides>;

    fn id(&self) -> DialogId {
        dialog_id(KEY)
    }

    fn key(&self) -> Option<&str> {
        Some(KEY)
    }

    fn show(&mut self, ui: &mut Ui, _stack: &DialogStack) -> Option<DialogResult<Option<Overrides>>> {
        if self.keymap.is_none() {
            self.keymap = craft::ui::runtime::commands::keymap(ui.ctx()).map(|board| (*board).clone());
        }
        let Some(keymap) = self.keymap.as_mut() else { return Some(DialogResult::Cancel) };
        let options = options();
        let shown = ShortcutsDialog::new(keymap).options(&options).show(ui, &mut self.state);
        match shown.outcome {
            Some(Outcome::Changed) => {
                self.pending = Some(keymap.overrides().clone());
                None
            }
            Some(Outcome::Ok | Outcome::Cancel) => Some(DialogResult::Ok(Some(keymap.overrides().clone()))),
            _ if !self.state.is_open() => Some(DialogResult::Ok(Some(keymap.overrides().clone()))),
            _ => None,
        }
    }
}

/// Opens the window (`keyboard`).
pub(crate) fn open(_app: &mut SlideApp, _ctx: &Context, host: &mut DialogHost, _params: &Value) -> Result<Option<DialogId>, String> {
    Ok(Some(host.open(KeysDialog { keymap: None, state: DialogState::new(), pending: None })))
}

/// Copies the window's edits to the settings, and polls the settings file pickers.
pub(crate) fn pump(app: &mut SlideApp, _ctx: &Context, host: &mut DialogHost) {
    if let Some(overrides) = host.get_mut::<KeysDialog>().and_then(|d| d.pending.take()) {
        app.ui.shortcuts = Shortcuts::new(overrides);
    }
    if let Some(result) = host.take::<KeysDialog>()
        && let Some(Some(overrides)) = result.ok()
    {
        app.ui.shortcuts = Shortcuts::new(overrides);
    }
    poll(app);
}

// ------------------------------------------------------------------ the settings file

/// `UiState` keys that stay on this machine: recently opened files and the comment being edited.
pub const EXCLUDED_UI: &[&str] = &["recent", "commentFocus"];
/// `Prefs` keys that stay on this machine: the author's name, this install's error-report id and the
/// FFmpeg program's path.
pub const EXCLUDED_PREFS: &[&str] = &["author", "tintaReports", "tintaConvert"];
const FORMAT: &str = "craft-settings";
const VERSION: u64 = 1;
const APP: &str = "deckcraft";
const MAX_BYTES: usize = 4 * 1024 * 1024;

fn without(mut value: Value, excluded: &[&str]) -> Value {
    if let Some(map) = value.as_object_mut() {
        for key in excluded {
            map.remove(*key);
        }
    }
    value
}

/// The settings as a bundle file's text.
pub fn export(ui: &UiState, prefs: &Prefs) -> Result<String, serde_json::Error> {
    let settings = json!({
        "ui": without(serde_json::to_value(ui)?, EXCLUDED_UI),
        "prefs": without(serde_json::to_value(prefs)?, EXCLUDED_PREFS),
    });
    serde_json::to_string_pretty(&json!({"format": FORMAT, "version": VERSION, "app": APP, "settings": settings}))
}

/// Lays the imported keys over `current` one key at a time: a key the file lacks keeps its value,
/// and a value that does not fit keeps the current one, so one bad value never costs the rest.
fn overlay<T: Serialize + serde::de::DeserializeOwned + Clone>(current: &T, incoming: &Value, excluded: &[&str]) -> (T, usize) {
    let mut merged = serde_json::to_value(current).unwrap_or(Value::Null);
    let (Some(target), Some(source)) = (merged.as_object_mut(), incoming.as_object()) else { return (current.clone(), 0) };
    let mut skipped = 0;
    for (key, value) in source {
        if excluded.contains(&key.as_str()) || !target.contains_key(key) {
            continue;
        }
        let before = target.insert(key.clone(), value.clone());
        if serde_json::from_value::<T>(Value::Object(target.clone())).is_err() {
            skipped += 1;
            match before {
                Some(old) => target.insert(key.clone(), old),
                None => target.remove(key),
            };
        }
    }
    (serde_json::from_value(Value::Object(target.clone())).unwrap_or_else(|_| current.clone()), skipped)
}

/// Reads a bundle and returns the settings with its values laid over the current ones, and how many
/// values did not fit.
pub fn import(current_ui: &UiState, current_prefs: &Prefs, text: &str) -> Result<(UiState, Prefs, usize), String> {
    if text.len() > MAX_BYTES {
        return Err(tl!("This file is too large to be a settings file.").to_string());
    }
    let not_settings = || tl!("This is not a settings file.").to_string();
    let bundle: Value = serde_json::from_str(text).map_err(|_| not_settings())?;
    if bundle.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Err(not_settings());
    }
    let app = bundle.get("app").and_then(Value::as_str).unwrap_or_default();
    if app != APP {
        return Err(tl!("This settings file is from another app.").to_string());
    }
    if bundle.get("version").and_then(Value::as_u64).unwrap_or(0) > VERSION {
        return Err(tl!("This settings file is from a newer version of the app.").to_string());
    }
    let settings = bundle.get("settings").cloned().unwrap_or(Value::Null);
    let (ui, a) = overlay(current_ui, settings.get("ui").unwrap_or(&Value::Null), EXCLUDED_UI);
    let (prefs, b) = overlay(current_prefs, settings.get("prefs").unwrap_or(&Value::Null), EXCLUDED_PREFS);
    Ok((ui.sanitized(), prefs.sanitized(), a + b))
}

#[derive(Clone, Copy)]
enum Transfer {
    Export,
    Import,
}

/// File requests waiting for the picker.
#[derive(Default)]
pub struct State {
    waiting: Vec<(PickId, Transfer)>,
}

fn settings_request(request: PickRequest) -> PickRequest {
    request.filter("Settings (.json)", &["json"])
}

/// What the Preferences buttons ask for ([`prefs_ui`] pushes these actions).
pub(crate) fn prefs_action(app: &mut SlideApp, action: &Value) -> bool {
    let Some(what) = action.get("tintaKeys").and_then(Value::as_str) else { return false };
    match what {
        "shortcuts" => app.open_dialog(KEY, json!({})),
        "export" => match export(&app.ui, &app.session.prefs) {
            Ok(text) => {
                let ticket =
                    app.host.files().save(settings_request(PickRequest::save("settings").file_name("deckcraft-settings.json")), text.into_bytes());
                app.tinta_keys.waiting.push((ticket, Transfer::Export));
            }
            Err(e) => app.set_status(e.to_string()),
        },
        "import" => {
            let ticket = app.host.files().pick(settings_request(PickRequest::open("settings")));
            app.tinta_keys.waiting.push((ticket, Transfer::Import));
        }
        _ => {}
    }
    true
}

fn poll(app: &mut SlideApp) {
    let waiting = std::mem::take(&mut app.tinta_keys.waiting);
    for (ticket, transfer) in waiting {
        let Some(answer) = app.host.files().take_answer(ticket) else {
            app.tinta_keys.waiting.push((ticket, transfer));
            continue;
        };
        match (transfer, answer) {
            (Transfer::Export, Picked::Saved { path, .. }) => {
                app.set_status(tl!("Settings saved to {file}.").replace("{file}", &path.display().to_string()))
            }
            (Transfer::Export, Picked::Downloaded(name)) => app.set_status(tl!("Settings saved to {file}.").replace("{file}", &name)),
            (Transfer::Export, Picked::Failed(e) | Picked::Unavailable(e)) => app.set_status(e),
            (Transfer::Import, Picked::Paths(paths)) => {
                let read = paths.first().ok_or_else(String::new).and_then(|p| match std::fs::metadata(p) {
                    Ok(m) if m.len() > MAX_BYTES as u64 => Err(tl!("This file is too large to be a settings file.").to_string()),
                    Ok(_) => std::fs::read_to_string(p).map_err(|e| e.to_string()),
                    Err(e) => Err(e.to_string()),
                });
                apply(app, read);
            }
            (Transfer::Import, Picked::Contents(files)) => {
                apply(app, files.into_iter().next().map(|(_, b)| String::from_utf8_lossy(&b).into_owned()).ok_or_else(String::new))
            }
            (Transfer::Import, Picked::Failed(e) | Picked::Unavailable(e)) => app.set_status(e),
            _ => {}
        }
    }
}

/// Applies a settings file's text and says how it went.
pub(crate) fn apply(app: &mut SlideApp, read: Result<String, String>) {
    let result = read.and_then(|text| import(&app.ui, &app.session.prefs, &text));
    match result {
        Ok((mut ui, prefs, skipped)) => {
            ui.recent = std::mem::take(&mut app.ui.recent);
            app.ui = ui;
            app.session.prefs.clone_from(&prefs);
            let said = if skipped == 0 {
                tl!("Settings loaded.").to_string()
            } else {
                tl!("Settings loaded; {n} values did not fit and were left as they were.").replace("{n}", &skipped.to_string())
            };
            app.set_status(said);
        }
        Err(e) if e.is_empty() => {}
        Err(e) => app.set_status(tl!("The settings were not loaded: {error}").replace("{error}", &e)),
    }
}

/// The Preferences group: three buttons.
pub(crate) fn prefs_ui(ui: &mut Ui, actions: &mut Vec<Value>) {
    use craft::ui::buttons::Button;
    use craft::ui::contract::{Props as _, Show as _, ShowContainer as _};
    use craft::ui::display::{Shade, Text};
    use craft::ui::layout_components::Row;
    use craft::ui::style::TypeRole;
    Text::new(tl!("Change any keyboard shortcut. Save your settings to a file to restore them after reinstalling; passwords and sign-in data are never saved.").to_string())
        .role(TypeRole::Caption)
        .shade(Shade::Faint)
        .show(ui);
    Row::new().id_salt("tinta_keys_buttons").show(ui, |ui, _| {
        for (label, what) in [(tl!("Keyboard Shortcuts…"), "shortcuts"), (tl!("Export Settings…"), "export"), (tl!("Import Settings…"), "import")]
        {
            if Button::new(label).show(ui).clicked() {
                actions.push(json!({"tintaKeys": what}));
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use craft::keymap::CommandRef;
    use deckcraft_engine::Session;

    use super::*;
    use crate::Services;

    fn keys(bundle: &Value, of: &str) -> Vec<String> {
        let mut k: Vec<String> = bundle["settings"][of].as_object().map(|m| m.keys().cloned().collect()).unwrap_or_default();
        k.sort();
        k
    }

    /// The file holds exactly these settings. A new `UiState` or `Prefs` field fails this test
    /// until somebody decides whether it may travel; nothing secret (a password, a sign-in token, a
    /// path, a name) may be added to the lists.
    #[test]
    fn the_file_holds_the_reviewed_settings_and_nothing_personal() {
        let ui = UiState { recent: vec!["/home/ana/payroll-secret.pptx".into()], ..Default::default() };
        let mut prefs = Prefs { author: "Ana Pérez".into(), ..Default::default() };
        prefs.tinta_reports.install_id = "0f0f0f0f-0f0f-0f0f-0f0f-0f0f0f0f0f0f".into();
        prefs.tinta_convert.ffmpeg_path = "/home/ana/bin/ffmpeg-secret".into();
        let text = export(&ui, &prefs).unwrap();
        for private in ["payroll-secret", "Ana", "0f0f0f0f", "ffmpeg-secret"] {
            assert!(!text.contains(private), "{private} must not be exported");
        }
        let bundle: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(bundle["format"], FORMAT);
        assert_eq!(bundle["app"], APP);
        assert_eq!(keys(&bundle, "ui"), REVIEWED_UI);
        assert_eq!(keys(&bundle, "prefs"), REVIEWED_PREFS);
    }

    const REVIEWED_UI: [&str; 28] = [
        "autoPreviewTransitions",
        "brightness",
        "followSystem",
        "formatTab",
        "grayscale",
        "gridlines",
        "guides",
        "handoutPerPage",
        "language",
        "notes",
        "notesHeight",
        "pane",
        "paneWidth",
        "presenterView",
        "qat",
        "ribbonCollapsed",
        "ruler",
        "shortcuts",
        "showKeepCursor",
        "smartGuides",
        "smartartRow",
        "sorterZoom",
        "tab",
        "thumbsWidth",
        "tintaLook",
        "uiScale",
        "view",
        "zoom",
    ];
    const REVIEWED_PREFS: [&str; 19] = [
        "acCapsLock",
        "acDays",
        "acEntries",
        "acFractions",
        "acLists",
        "acOrdinals",
        "acRemoved",
        "acSentenceCaps",
        "acTwoInitials",
        "autocorrect",
        "duplicateOffset",
        "gridSpacing",
        "recoveryMinutes",
        "smartGuides",
        "smartQuotes",
        "snapToGrid",
        "tintaUpdates",
        "undoLimit",
        "units",
    ];

    #[test]
    fn a_roundtrip_restores_the_choices_and_keeps_what_stays_on_the_machine() {
        let mut overrides = Overrides::default();
        overrides.insert("file.save", vec!["Mod+Shift+K".into()]);
        let ui = UiState { shortcuts: Shortcuts::new(overrides), tinta_look: !UiState::default().tinta_look, ..Default::default() };
        let prefs = Prefs { snap_to_grid: !Prefs::default().snap_to_grid, ..Default::default() };
        let text = export(&ui, &prefs).unwrap();
        let here = UiState { recent: vec!["/kept.pptx".into()], ..Default::default() };
        let here_prefs = Prefs { author: "Kept".into(), ..Default::default() };
        let (got, got_prefs, skipped) = import(&here, &here_prefs, &text).unwrap();
        assert_eq!(got.shortcuts.shared().get("file.save"), Some(&["Mod+Shift+K".to_string()][..]));
        assert_ne!(got.tinta_look, here.tinta_look);
        assert_ne!(got_prefs.snap_to_grid, here_prefs.snap_to_grid);
        assert_eq!(got.recent, here.recent);
        assert_eq!(got_prefs.author, "Kept");
        assert_eq!(skipped, 0);
    }

    #[test]
    fn a_value_that_does_not_fit_costs_only_itself_and_foreign_files_are_refused() {
        let text =
            r#"{"format":"craft-settings","version":1,"app":"deckcraft","settings":{"ui":{"notes":"banana","ribbonCollapsed":true},"prefs":{}}}"#;
        let (ui, _, skipped) = import(&UiState::default(), &Prefs::default(), text).unwrap();
        assert_eq!(ui.notes, UiState::default().notes, "the bad value keeps the current one");
        assert!(ui.ribbon_collapsed, "its neighbour is applied");
        assert_eq!(skipped, 1);
        let (ui, prefs) = (UiState::default(), Prefs::default());
        assert!(import(&ui, &prefs, "not json").is_err());
        assert!(import(&ui, &prefs, r#"{"format":"craft-settings","version":1,"app":"gridcraft","settings":{}}"#).is_err());
        assert!(import(&ui, &prefs, r#"{"format":"craft-settings","version":99,"app":"deckcraft","settings":{}}"#).is_err());
    }

    /// A key the user changed reaches the command keymap, and the old one is free again.
    #[test]
    fn a_changed_shortcut_reaches_the_keymap() {
        let builder = egui_kittest::Harness::builder().with_size(egui::vec2(1400.0, 900.0));
        let mut h = crate::test_harness::harness_with(Session::with_new(), Services::default(), builder, |_| {});
        h.run_steps(2);
        let save = CommandRef::new("file.save");
        let before = craft::ui::runtime::commands::keymap(&h.ctx).expect("keymap").bindings(&save).to_vec();
        assert!(!before.is_empty(), "Save has a key by default");
        let mut overrides = Overrides::default();
        overrides.insert("file.save", vec!["Mod+Shift+K".into()]);
        h.state_mut().ui.shortcuts = Shortcuts::new(overrides);
        h.run_steps(3);
        let after = craft::ui::runtime::commands::keymap(&h.ctx).expect("keymap").bindings(&save).to_vec();
        assert_ne!(before, after);
    }

    /// The window opens from the app's dialog opener, and Preferences offers its buttons.
    #[test]
    fn the_shortcuts_window_opens() {
        let builder = egui_kittest::Harness::builder().with_size(egui::vec2(1400.0, 900.0));
        let mut h = crate::test_harness::harness_with(Session::with_new(), Services::default(), builder, |_| {});
        h.state_mut().open_dialog(KEY, json!({}));
        h.run_steps(4);
        let open = craft::ui::shell::WindowDialogs::of(&h.ctx, &craft::ui::runtime::env::WindowKey::main())
            .with(|host| host.open_dialogs().iter().any(|d| d.key.as_deref() == Some(KEY)));
        assert!(open);
    }

    /// A file written by version 1 of the format keeps loading: this text is frozen. If a change makes it fail, keep reading
    /// the old shape (or raise the version) instead of editing the text.
    #[test]
    fn a_file_written_by_version_one_still_loads() {
        let frozen =
            r#"{"format":"craft-settings","version":1,"app":"deckcraft","settings":{"ui":{"shortcuts":{"file.save":["Mod+Shift+K"]}},"prefs":{}}}"#;
        let (got, _, skipped) = import(&UiState::default(), &Prefs::default(), frozen).unwrap();
        assert_eq!(got.shortcuts.shared().get("file.save"), Some(&["Mod+Shift+K".to_string()][..]));
        assert_eq!(skipped, 0);
    }
}
