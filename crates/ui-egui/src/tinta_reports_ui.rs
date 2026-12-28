//! Tinta Office: the first-start question about automatic error reports and their settings in
//! File › Options ([`deckcraft_engine::tinta_reports`] keeps the choice; the desktop app sends).
//! Both show only in builds that can send reports: the desktop app sets
//! [`crate::Services::error_reports_dir`] then.

use craft::ui::contract::{Bind, ShowContainer as _};
use craft::ui::dialog::BlockingOverlay;
use egui::Ui;
use serde_json::json;

use crate::SlideApp;
use crate::i18n::tl;

pub(crate) const TITLE: &str = "Send error reports automatically?";
pub(crate) const WHAT: &str = "When the app crashes or stops responding, it can send a report so the problem gets fixed without you writing to us. A report holds the app version, the system, the language, where in the code the error happened and the last lines of the technical log. Never the text of your documents, file names, folders, e-mail addresses or passwords.";
pub(crate) const RIGHTS: &str = "Reports go to Tinta Office (report.tintaoffice.com, stored in the EU) and are deleted after 90 days. You can change this at any time in File › Options › General and delete your reports from the server there. Details: tintaoffice.com/aviso-legal";
pub(crate) const YES: &str = "Yes, send reports";
pub(crate) const NO: &str = "No";
pub(crate) const SECTION: &str = "Error reports";
pub(crate) const CHECKBOX: &str = "Send error reports automatically";
pub(crate) const ID: &str = "Installation id: {id}";
pub(crate) const FORGET: &str = "Delete my reports from the server";
pub(crate) const PENDING: &str = "Deletion requested: it completes the next time the app is online.";
pub(crate) const FOLDER: &str = "Open the reports folder";

#[cfg(test)]
pub(crate) const STRINGS: [&str; 11] = [TITLE, WHAT, RIGHTS, YES, NO, SECTION, CHECKBOX, ID, FORGET, PENDING, FOLDER];

pub(crate) fn available(app: &SlideApp) -> bool {
    app.tinta.error_reports_dir.is_some()
}

fn set(app: &mut SlideApp, params: serde_json::Value) {
    if let Err(e) = app.run("file.errorReports", params) {
        app.notify(e);
    }
}

/// The question, over everything, until it is answered once. It is a framework modal layer, so the
/// window below takes no keys or shortcuts while it is up, as under any dialog.
pub(crate) fn first_start(app: &mut SlideApp, ui: &mut Ui) {
    if !available(app) || app.session.prefs.tinta_reports.consent.is_some() {
        return;
    }
    // The framework's modal layer holds the card, so the window below takes no keys or
    // shortcuts while the question is up, as under any dialog.
    let dark = ui.ctx().global_style().visuals.dark_mode;
    let card = crate::tinta_consent_card::Card {
        lang: crate::i18n::current().code(),
        app: "Tinta Presenta",
        accent: ACCENT[usize::from(dark)],
        title: tl(TITLE),
        yes: tl(YES),
        no: tl(NO),
        rights: tl(RIGHTS),
        log: true,
    };
    let mut answer = None;
    let mut open = true;
    BlockingOverlay::new(tl(TITLE).to_string())
        .scrim(true)
        .card(false)
        .cursor(craft::behavior::CursorIcon::Default)
        .opened(Bind::bound(&mut open))
        .show(ui, |ui, _| {
            // A bounded height, so the layer centres the card on the screen.
            ui.set_max_height(ui.ctx().content_rect().height());
            answer = crate::tinta_consent_card::contents(ui, &card);
        });
    if let Some(answer) = answer {
        set(app, json!({"value": answer}));
    }
}

/// The app's colour (its icon's), light and dark.
const ACCENT: [egui::Color32; 2] = [egui::Color32::from_rgb(0x9A, 0x58, 0x0C), egui::Color32::from_rgb(0xE8, 0xA9, 0x55)];

/// What the Preferences (File › Options) section shows: a copy of the settings, refreshed each
/// pass, because the dialog doesn't hold the app.
#[derive(Clone, Debug, Default)]
pub(crate) struct PrefsRow {
    on: bool,
    install_id: String,
    pending: bool,
    folder: bool,
}

/// The section's copy of the settings, or `None` in builds that can't send reports.
pub(crate) fn prefs_row(app: &SlideApp) -> Option<PrefsRow> {
    if !available(app) {
        return None;
    }
    let p = &app.session.prefs.tinta_reports;
    Some(PrefsRow { on: p.consent == Some(true), install_id: p.install_id.clone(), pending: p.forget_pending.is_some(), folder: true })
}

/// The section in File › Options, in craft widgets (the page measures rows twice a pass, so raw
/// egui widgets would clash). Changes become `actions` that [`prefs_action`] runs.
pub(crate) fn prefs_ui(row: &PrefsRow, ui: &mut Ui, actions: &mut Vec<serde_json::Value>) {
    use craft::ui::buttons::Button;
    use craft::ui::choice::Checkbox;
    use craft::ui::contract::{Bind, Props as _, Show as _, ShowContainer as _};
    use craft::ui::display::{Shade, Text};
    use craft::ui::layout_components::Row;
    use craft::ui::style::TypeRole;
    let faint = |ui: &mut Ui, text: &str| {
        Text::new(text.to_string()).role(TypeRole::Caption).shade(Shade::Faint).show(ui);
    };
    let out = Checkbox::new(Bind::given(row.on)).label(tl(CHECKBOX)).show(ui);
    if let Some(v) = out.value() {
        actions.push(json!({"tintaReports": {"value": *v}}));
    }
    faint(ui, tl(WHAT));
    faint(ui, tl(RIGHTS));
    if !row.install_id.is_empty() {
        faint(ui, &crate::i18n::tf(ID, &[("id", &row.install_id)]));
    }
    Row::new().id_salt("tinta_reports_buttons").show(ui, |ui, _| {
        if Button::new(tl(FORGET)).enabled(!row.install_id.is_empty()).show(ui).clicked() {
            actions.push(json!({"tintaReports": {"forget": true}}));
        }
        if row.folder && Button::new(tl(FOLDER)).show(ui).clicked() {
            actions.push(json!({"tintaReportsFolder": true}));
        }
    });
    if row.pending {
        faint(ui, tl(PENDING));
    }
}

/// Runs an action [`prefs_ui`] left; `false` when the action isn't one of the section's.
pub(crate) fn prefs_action(app: &mut SlideApp, action: &serde_json::Value) -> bool {
    if let Some(params) = action.get("tintaReports") {
        set(app, params.clone());
        return true;
    }
    if action.get("tintaReportsFolder").is_some() {
        if let Some(dir) = app.tinta.error_reports_dir.clone() {
            let _ = std::fs::create_dir_all(&dir);
            app.open_url(&format!("file://{}", dir.display()));
        }
        return true;
    }
    false
}

#[cfg(test)]
pub(crate) mod tests {
    use deckcraft_engine::Session;
    use egui_kittest::kittest::Queryable;

    use super::*;
    use crate::{Services, SlideApp};

    fn harness(dir: Option<std::path::PathBuf>) -> egui_kittest::Harness<'static, SlideApp> {
        let builder = egui_kittest::Harness::builder().with_size(egui::vec2(1400.0, 900.0));
        let mut h = crate::test_harness::harness_with(Session::with_new(), Services::default(), builder, |_| {});
        h.state_mut().tinta.error_reports_dir = dir;
        h.run_steps(3);
        h
    }

    /// A build that can send asks once; the answer closes the question for good.
    #[test]
    fn the_first_start_asks_once() {
        let mut h = harness(Some(std::env::temp_dir().join("tinta-reports-test")));
        assert!(h.query_all_by_label(TITLE).next().is_some());
        h.get_by_label(YES).click();
        h.run_steps(3);
        assert_eq!(h.state().session.prefs.tinta_reports.consent, Some(true));
        assert!(h.query_by_label(TITLE).is_none());
    }

    /// Without a report address (upstream builds, tests, the web) nothing asks.
    #[test]
    fn builds_that_cannot_send_never_ask() {
        let h = harness(None);
        assert!(h.query_by_label(TITLE).is_none());
        assert_eq!(h.state().session.prefs.tinta_reports.consent, None);
    }

    /// The settings show in File › Options, and Delete asks the server to forget.
    #[test]
    fn options_turn_reports_off_and_delete_them() {
        let mut h = harness(Some(std::env::temp_dir().join("tinta-reports-test")));
        h.state_mut().run("file.errorReports", json!({"value": true})).unwrap();
        h.state_mut().session.prefs.tinta_reports.install_id = "0f8fad5b-d9cb-469f-a165-70867728950e".into();
        h.state_mut().run("app.preferences", json!({})).unwrap();
        h.run_steps(3);
        h.get_by_label(CHECKBOX).click();
        h.run_steps(2);
        assert_eq!(h.state().session.prefs.tinta_reports.consent, Some(false));
        // The Preferences page is long now; bring the button into view before the click.
        h.get_by_label(FORGET).scroll_to_me();
        h.run_steps(3);
        h.get_by_label(FORGET).click();
        h.run_steps(5);
        assert!(h.state().session.prefs.tinta_reports.forget_pending.is_some());
        let _ = h.get_by_label(PENDING);
    }

    /// Three blank slides, the first one shown, in an app that shows no window.
    pub(crate) fn slide_turning_harness() -> egui_kittest::Harness<'static, SlideApp> {
        let mut s = Session::with_new();
        s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
        s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
        s.execute("slide.go", &json!({"index": 0})).unwrap();
        let builder = egui_kittest::Harness::builder().with_size(egui::vec2(1400.0, 900.0));
        let mut h = crate::test_harness::harness_with(s, Services::default(), builder, |_| {});
        h.run_steps(3);
        h
    }

    /// Presses Page Down and returns the slide shown afterwards.
    pub(crate) fn press_next_slide(h: &mut egui_kittest::Harness<'static, SlideApp>) -> usize {
        for pressed in [true, false] {
            h.input_mut().events.push(egui::Event::Key {
                key: egui::Key::PageDown,
                physical_key: Some(egui::Key::PageDown),
                pressed,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            });
        }
        h.run_steps(4);
        h.state().session.active().unwrap().selection.slide
    }

    /// While the question is up, keys must not reach the slides under it: the mouse is blocked by the
    /// modal, and the keyboard has to be as well.
    #[test]
    fn keys_under_the_question_do_not_change_the_slide() {
        let mut h = slide_turning_harness();
        let moved = press_next_slide(&mut h);
        assert!(moved > 0, "the key changes the slide when nothing is open");
        h.state_mut().tinta.error_reports_dir = Some(std::env::temp_dir().join("tinta-reports-test"));
        h.run_steps(3);
        assert!(h.query_all_by_label(TITLE).next().is_some(), "the question is up");
        assert_eq!(press_next_slide(&mut h), moved, "a key changed the slide under the question");
    }

    /// Every string is translated in every language the app offers.
    #[test]
    fn every_string_is_translated() {
        for lang in crate::i18n::Lang::all() {
            if lang.code() == "en" {
                continue;
            }
            for s in STRINGS {
                assert!(crate::i18n::has(lang, s), "{}: {s:?}", lang.code());
            }
        }
    }
}
