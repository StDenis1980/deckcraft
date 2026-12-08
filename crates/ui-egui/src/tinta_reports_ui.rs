//! Tinta Office: the first-start question about automatic error reports and their settings in
//! File › Options ([`deckcraft_engine::tinta_reports`] keeps the choice; the desktop app sends).
//! Both show only in builds that can send reports: the desktop app sets
//! [`crate::Services::error_reports_dir`] then.

use egui::{RichText, Ui};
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

/// The question, over everything, until it is answered once.
pub(crate) fn first_start(app: &mut SlideApp, ctx: &egui::Context) {
    if !available(app) || app.session.prefs.tinta_reports.consent.is_some() {
        return;
    }
    egui::Modal::new(egui::Id::unique("tinta.errorReports")).show(ctx, |ui| {
        ui.set_max_width(460.0);
        ui.label(RichText::new(tl(TITLE)).strong().size(17.0));
        ui.add_space(8.0);
        ui.label(tl(WHAT));
        ui.add_space(6.0);
        ui.label(RichText::new(tl(RIGHTS)).small().weak());
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if ui.button(tl(YES)).clicked() {
                set(app, json!({"value": true}));
            }
            if ui.button(tl(NO)).clicked() {
                set(app, json!({"value": false}));
            }
        });
    });
}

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
mod tests {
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
        let _ = h.get_by_label(TITLE);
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
        h.get_by_label(FORGET).click();
        h.run_steps(2);
        assert!(h.state().session.prefs.tinta_reports.forget_pending.is_some());
        let _ = h.get_by_label(PENDING);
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
