//! Missing-font notices posted once per opened presentation.

use crate::SlideApp;

/// The notice for fonts a presentation uses that aren't installed, or `None` when all are.
pub fn missing_fonts_message(fonts: &[String]) -> Option<String> {
    let names = match fonts {
        [] => return None,
        [a] => a.clone(),
        [a, b] => format!("{a} and {b}"),
        [a, b, c] => format!("{a}, {b} and {c}"),
        [a, b, c, rest @ ..] => format!("{a}, {b}, {c} and {} more", rest.len()),
    };
    let (it, them) = if fonts.len() == 1 { ("isn't", "it") } else { ("aren't", "them") };
    Some(format!("{names} {it} installed on this computer. Text that uses {them} is shown in a similar font."))
}

/// Notify about the active presentation's missing fonts, once per opened document.
pub fn note_missing_fonts(app: &mut SlideApp) {
    let Some(d) = app.session.active() else { return };
    if !app.fonts_noted.insert(d.uid) {
        return;
    }
    if let Some(text) = missing_fonts_message(&d.missing_fonts) {
        app.notify(text);
    }
}

impl SlideApp {
    /// Download `families` from Google Fonts on a thread of their own. The user has just said yes in
    /// the dialog, so this is the one place downloads are turned on.
    pub(crate) fn start_font_download(&mut self, families: Vec<String>) -> Result<(), String> {
        #[cfg(target_arch = "wasm32")]
        {
            let _ = families;
            Err("Fonts can't be downloaded in the browser.".to_owned())
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            if self.font_download.is_some() {
                return Err("A font download is already running.".to_owned());
            }
            let (tx, rx) = std::sync::mpsc::channel();
            self.font_download = Some(rx);
            std::thread::spawn(move || {
                let _ = tx.send(deckcraft_engine::font_download::install(&families, true, true));
            });
            self.notify("Downloading fonts…");
            Ok(())
        }
    }

    /// Report a finished download once, and re-check which fonts are still missing.
    pub(crate) fn poll_font_download(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.font_download else { return };
        let done = match rx.try_recv() {
            Ok(done) => done,
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(250));
                return;
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Err("The font download stopped unexpectedly.".to_owned()),
        };
        self.font_download = None;
        match done {
            Ok(names) => {
                let _ = self.run("font.rescan", serde_json::json!({}));
                if let Ok(d) = self.session.doc_mut() {
                    d.missing_fonts = deckcraft_engine::fonts::missing_fonts(&d.doc);
                }
                self.notify(format!("Installed {}.", names.join(", ")));
            }
            Err(e) => self.notify(format!("Couldn't download the fonts: {e}")),
        }
    }
}
