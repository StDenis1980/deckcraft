//! "Download Missing Fonts": the missing fonts of the open presentation that Google Fonts has,
//! with what each download costs, and the one place the user allows downloading them. Saying yes
//! here turns the font store's network setting on (it is off until then, for every Craft app);
//! the download runs in the background and a notice reports the result.

use craft::ui::contract::{Bind, Show as _};
use craft::ui::dialog::DialogHost;
use craft::ui::display::{Shade, Text};
use craft::ui::patterns::form_dialogs::{DialogFields, FieldValue, HostedParamDialog, ParamDialog, ParamLayout, ParamResult};
use serde_json::{Value, json};

use crate::SlideApp;

/// The offers the dialog lists, from `families` or else the presentation's missing fonts.
fn offers_for(app: &SlideApp, params: &Value) -> Vec<deckcraft_engine::font_download::Offer> {
    let named: Vec<String> = match params.get("families").and_then(Value::as_array) {
        Some(a) => a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect(),
        None => app.session.active().map(|d| d.missing_fonts.clone()).unwrap_or_default(),
    };
    deckcraft_engine::font_download::offers(&named)
}

fn megabytes(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
}

pub(crate) fn open(app: &SlideApp, ctx: &egui::Context, params: &Value) -> HostedParamDialog {
    let offers = offers_for(app, params);
    let mut fields = DialogFields::new();
    fields.set("families", FieldValue::Json(json!(offers.iter().map(|o| o.family.clone()).collect::<Vec<_>>())));
    let ready = !offers.is_empty();
    let total: u64 = offers.iter().map(|o| o.bytes).sum();
    HostedParamDialog::new(ctx, "downloadFonts", fields, move |fields| {
        let lines: Vec<String> = offers.iter().map(|o| format!("{} · {}", o.family, megabytes(o.bytes))).collect();
        ParamDialog::new("downloadFonts", tl!("Download Missing Fonts"), Vec::new())
            .layout(ParamLayout::Document)
            .ok_label(tl!("Download and Install").into())
            .ok_enabled(ready)
            .footer_note(tl!("The fonts are free and openly licensed. They come from Google Fonts and are installed for every Craft app."))
            .below(move |ui, _| {
                if lines.is_empty() {
                    Text::new(tl!("None of the missing fonts is available from Google Fonts.")).show(ui);
                    return;
                }
                Text::new(tl!("These fonts are missing on this computer. Downloading them connects to the internet.")).shade(Shade::Faint).show(ui);
                for line in &lines {
                    Text::new(line.clone()).show(ui);
                }
                Text::new(format!("{} {}", tl!("Total:"), megabytes(total))).shade(Shade::Faint).show(ui);
            })
            .values(Bind::bound(fields))
    })
}

/// The user said yes: allow downloads and fetch the fonts without blocking the window.
pub(crate) fn finish(app: &mut SlideApp, result: &ParamResult, _host: &mut DialogHost) -> Result<(), String> {
    let families: Vec<String> = match result.fields.get("families") {
        Some(FieldValue::Json(Value::Array(a))) => a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect(),
        _ => Vec::new(),
    };
    if families.is_empty() {
        return Err("There is nothing to download.".to_owned());
    }
    app.start_font_download(families)
}
