//! The password questions: the password of a protected presentation being opened, and the password
//! the open one is saved with (File › Info › Protect Presentation).

use crate::SlideApp;
use craft::ui::dialog::{DialogHost, DialogId, DialogResult, DialogStack, StackDialog, dialog_id};
use craft::ui::patterns::form_dialogs::{PasswordDialog, PasswordPurpose, Secret};
use craft::ui::runtime::env::Label;
use egui::{Context, Ui};
use serde_json::{Value, json};

/// What a password prompt is for.
#[derive(Clone)]
enum Ask {
    /// The password of the file at `path`.
    Open { path: String },
    /// The password of the file at `path`, whose slides are being reused.
    Reuse { path: String, keep: bool },
    /// The password the open presentation is saved with, or none to remove it.
    Encrypt,
}

/// What a finished prompt hands back: the typed password and what it was for.
pub(crate) struct PasswordReply {
    secret: Secret,
    ask: Ask,
}

/// A password prompt. Its fields never include the typed secret.
struct PasswordPrompt {
    ask: Ask,
    error: Option<String>,
}

impl StackDialog for PasswordPrompt {
    type Result = PasswordReply;

    fn id(&self) -> DialogId {
        dialog_id("password")
    }

    fn key(&self) -> Option<&str> {
        Some("password")
    }

    fn show(&mut self, ui: &mut Ui, _: &DialogStack) -> Option<DialogResult<PasswordReply>> {
        let purpose = match &self.ask {
            Ask::Open { path } | Ask::Reuse { path, .. } => {
                let name = std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.clone());
                PasswordPurpose::open(name)
            }
            Ask::Encrypt => PasswordPurpose::SetOrClear,
        };
        let mut dialog = PasswordDialog::new(purpose);
        if let Some(error) = &self.error {
            dialog = dialog.error(Label::from(error.clone()));
        }
        let out = dialog.show(ui);
        match (out.answer, out.closed) {
            (Some(answer), _) => Some(DialogResult::Ok(PasswordReply { secret: answer.secret, ask: self.ask.clone() })),
            (None, Some(_)) => Some(DialogResult::Cancel),
            (None, None) => None,
        }
    }
}

/// Opens the prompt: `{path}` asks for the password of that file, `{}` for the password the open
/// presentation is saved with.
pub(crate) fn open(_app: &mut SlideApp, _ctx: &Context, host: &mut DialogHost, params: &Value) -> Result<Option<DialogId>, String> {
    let ask = match (params.get("path").and_then(Value::as_str), params.get("reuse")) {
        (Some(path), Some(reuse)) => Ask::Reuse { path: path.to_string(), keep: reuse.get("keep").and_then(Value::as_bool).unwrap_or(false) },
        (Some(path), None) => Ask::Open { path: path.to_string() },
        (None, _) => Ask::Encrypt,
    };
    Ok(Some(host.open(PasswordPrompt { ask, error: None })))
}

/// Carries out a finished prompt: opens the file with the password (asking again when it is
/// wrong), or sets the presentation's password.
pub(crate) fn pump(app: &mut SlideApp, _ctx: &Context, host: &mut DialogHost) {
    let Some(DialogResult::Ok(PasswordReply { secret, ask })) = host.take::<PasswordPrompt>() else { return };
    match ask {
        Ask::Open { path } => {
            if let Err(e) = app.open_path_with_password(&path, secret.expose()) {
                let error = if e.contains(deckcraft_engine::cmd::file::WRONG_PASSWORD) {
                    tl!("That password isn't right. Check it (passwords are case-sensitive) and try again.").to_string()
                } else {
                    app.set_status(e);
                    return;
                };
                host.open(PasswordPrompt { ask: Ask::Open { path }, error: Some(error) });
            }
        }
        Ask::Reuse { path, keep } => {
            if let Err(e) = app.begin_reuse_with_password(&path, keep, secret.expose()) {
                if e.contains(deckcraft_engine::cmd::file::WRONG_PASSWORD) {
                    let error = tl!("That password isn't right. Check it (passwords are case-sensitive) and try again.").to_string();
                    host.open(PasswordPrompt { ask: Ask::Reuse { path, keep }, error: Some(error) });
                } else {
                    app.set_status(e);
                }
            }
        }
        Ask::Encrypt => {
            let cleared = secret.expose().is_empty();
            match app.run("file.encrypt", json!({"password": secret.expose()})) {
                Ok(_) if cleared => app.set_status(tl!("The password is removed. Save the presentation to keep the change.")),
                Ok(_) => app.set_status(tl!("The presentation will be saved with a password. Save it to protect it.")),
                Err(e) => app.set_status(e),
            }
        }
    }
}
