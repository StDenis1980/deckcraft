use crate::SlideApp;
use craft::ui::contract::Bind;
use craft::ui::dialog::DialogHost;
use craft::ui::patterns::form_dialogs::{DialogFields, FieldValue, HostedParamDialog, Param, ParamDialog, ParamKind, ParamLayout, ParamResult};
use egui::Context;
use serde_json::{Value, json};

fn form(ctx: &Context, id: &'static str, title: &'static str, fields: DialogFields, rows: Vec<Param>, ok: &'static str) -> HostedParamDialog {
    // The title and OK button are looked up each frame; the rows in the language the form opened in.
    HostedParamDialog::new(ctx, id, fields, move |fields| {
        ParamDialog::new(id, crate::i18n::t(title), rows.clone())
            .values(Bind::bound(fields))
            .layout(ParamLayout::Document)
            .caption_column(true)
            .ok_label(crate::i18n::t(ok).to_owned().into())
    })
}

/// The table dimensions form.
pub(crate) mod table {
    use super::{Context, DialogFields, DialogHost, HostedParamDialog, Param, ParamKind, ParamResult, SlideApp, Value, form, json};

    /// Opens the table dimensions with positive row and column counts.
    pub(crate) fn open(_: &SlideApp, ctx: &Context, _: &Value) -> HostedParamDialog {
        form(
            ctx,
            "table",
            "Insert Table",
            DialogFields::new(),
            vec![
                Param::new("cols", tl!("Number of columns:"), ParamKind::int(Some(1), None, 5)),
                Param::new("rows", tl!("Number of rows:"), ParamKind::int(Some(1), None, 2)),
            ],
            "Insert",
        )
    }

    /// Inserts a table with the accepted dimensions.
    pub(crate) fn finish(app: &mut SlideApp, result: &ParamResult, _: &mut DialogHost) -> Result<(), String> {
        app.run("insert.table", json!({"rows": result.fields.int("rows"), "cols": result.fields.int("cols")})).map(|_| ())
    }
}

/// The comment composition form.
pub(crate) mod comment {
    use super::{Context, DialogFields, DialogHost, HostedParamDialog, Param, ParamKind, ParamResult, SlideApp, Value, form, json};

    /// Opens a multiline comment editor.
    pub(crate) fn open(_: &SlideApp, ctx: &Context, _: &Value) -> HostedParamDialog {
        form(
            ctx,
            "comment",
            "New Comment",
            DialogFields::new(),
            vec![Param::new("text", tl!("Comment"), ParamKind::text("")).multiline(4).hint(tl!("Comment")).full_width()],
            "Post",
        )
    }

    /// Posts nonblank text and shows its comment pane.
    pub(crate) fn finish(app: &mut SlideApp, result: &ParamResult, _: &mut DialogHost) -> Result<(), String> {
        let text = result.fields.text("text").unwrap_or_default();
        if !text.trim().is_empty() {
            app.run("comment.add", json!({"text": text}))?;
            app.ui.pane = Some("comments".into());
        }
        Ok(())
    }
}

/// The outline insertion form.
pub(crate) mod outline {
    use super::{Context, DialogFields, DialogHost, HostedParamDialog, Param, ParamKind, ParamResult, SlideApp, Value, form, json};

    /// Opens an outline editor that preserves indentation.
    pub(crate) fn open(_: &SlideApp, ctx: &Context, _: &Value) -> HostedParamDialog {
        form(
            ctx,
            "outline",
            "Slides from Outline",
            DialogFields::new(),
            vec![
                Param::read_only_text(
                    "note",
                    "",
                    tl!("Paste or type an outline. Unindented lines become slide titles; tab-indented lines become bullets."),
                )
                .full_width(),
                Param::new("text", tl!("Outline"), ParamKind::text("")).multiline(10).mono().hint(tl!("Outline")).full_width(),
            ],
            "Insert",
        )
    }

    /// Inserts slides from the accepted outline.
    pub(crate) fn finish(app: &mut SlideApp, result: &ParamResult, _: &mut DialogHost) -> Result<(), String> {
        app.run("slide.fromOutline", json!({"text": result.fields.text("text").unwrap_or_default()})).map(|_| ())
    }
}

fn rename(ctx: &Context, params: &Value, id: &'static str, title: &'static str, target: Option<&'static str>) -> HostedParamDialog {
    let mut fields = DialogFields::from_pairs([("name", params.get("name").and_then(Value::as_str).unwrap_or_default())]);
    let mut rows = vec![Param::new("name", tl!("Name:"), ParamKind::text(""))];
    if let Some(key) = target {
        // The target travels with its answer, including section index zero.
        fields.set(key, FieldValue::Json(params.get(key).cloned().unwrap_or_default()));
        rows.push(Param::new(key, key, ParamKind::int(Some(0), None, 0)).shown(false));
    }
    form(ctx, id, title, fields, rows, "Rename")
}

fn finish_rename(app: &mut SlideApp, result: &ParamResult) -> Result<(), String> {
    let fields = &result.fields;
    let name = fields.text("name").unwrap_or_default();
    let (command, params) = if fields.contains("index") {
        ("section.rename", json!({"index": fields.get("index"), "name": name}))
    } else if fields.contains("id") {
        ("shape.rename", json!({"id": fields.get("id"), "name": name}))
    } else {
        ("master.renameLayout", json!({"name": name}))
    };
    app.run(command, params).map(|_| ())
}

/// The section rename form.
pub(crate) mod rename_section {
    use super::{Context, DialogHost, HostedParamDialog, ParamResult, SlideApp, Value, finish_rename, rename};

    /// Opens a name editor carrying the section index.
    pub(crate) fn open(_: &SlideApp, ctx: &Context, params: &Value) -> HostedParamDialog {
        rename(ctx, params, "renameSection", "Rename Section", Some("index"))
    }

    /// Renames the section carried by the answer.
    pub(crate) fn finish(app: &mut SlideApp, result: &ParamResult, _: &mut DialogHost) -> Result<(), String> {
        finish_rename(app, result)
    }
}

/// The shape rename form.
pub(crate) mod rename_shape {
    use super::{Context, DialogHost, HostedParamDialog, ParamResult, SlideApp, Value, finish_rename, rename};

    /// Opens a name editor carrying the shape id.
    pub(crate) fn open(_: &SlideApp, ctx: &Context, params: &Value) -> HostedParamDialog {
        rename(ctx, params, "renameShape", "Rename", Some("id"))
    }

    /// Renames the shape carried by the answer.
    pub(crate) fn finish(app: &mut SlideApp, result: &ParamResult, _: &mut DialogHost) -> Result<(), String> {
        finish_rename(app, result)
    }
}

/// The chart text form: the title or an axis title of the chart carried by the answer.
pub(crate) mod chart_text {
    use super::{Context, DialogFields, DialogHost, FieldValue, HostedParamDialog, Param, ParamKind, ParamResult, SlideApp, Value, form, json};

    /// Opens a text editor carrying the chart's shape id and the `chart.options` key it sets
    /// (`title`, `axisTitleX` or `axisTitleY`).
    pub(crate) fn open(_: &SlideApp, ctx: &Context, params: &Value) -> HostedParamDialog {
        let mut fields = DialogFields::from_pairs([("text", params.get("text").and_then(Value::as_str).unwrap_or_default())]);
        fields.set("id", FieldValue::Json(params.get("id").cloned().unwrap_or_default()));
        fields.set("key", FieldValue::Json(params.get("key").cloned().unwrap_or_default()));
        let rows = vec![
            Param::new("text", tl!("Text:"), ParamKind::text("")),
            Param::new("id", "id", ParamKind::int(Some(0), None, 0)).shown(false),
            Param::new("key", "key", ParamKind::text("")).shown(false),
        ];
        form(ctx, "chartText", "Chart Text", fields, rows, "OK")
    }

    /// Sets the text; an empty one removes the title.
    pub(crate) fn finish(app: &mut SlideApp, result: &ParamResult, _: &mut DialogHost) -> Result<(), String> {
        let fields = &result.fields;
        let key = match fields.text("key").map(String::from) {
            Some(k) if ["title", "axisTitleX", "axisTitleY"].contains(&k.as_str()) => k,
            _ => return Err("not a chart text".into()),
        };
        let text = fields.text("text").unwrap_or_default();
        let value = if text.trim().is_empty() { Value::Null } else { json!(text) };
        app.run("chart.options", json!({"id": fields.get("id"), (key): value})).map(|_| ())
    }
}

/// The chart axis form: the value axis scale and the category order, through `chart.options`.
pub(crate) mod chart_axis {
    use super::{Context, DialogFields, DialogHost, FieldValue, HostedParamDialog, Param, ParamKind, ParamResult, SlideApp, Value, form, json};

    /// A number as the text field shows it: empty for "automatic".
    fn shown(v: Option<&Value>) -> String {
        v.and_then(Value::as_f64).map(|n| n.to_string()).unwrap_or_default()
    }

    /// Opens the form with the chart's current axis settings (`id`, `yMin`, `yMax`, `yMajor`, `yLog`,
    /// `yFormat`, `catReversed`, `yHidden`, `gapWidth`, `overlap`).
    pub(crate) fn open(_: &SlideApp, ctx: &Context, params: &Value) -> HostedParamDialog {
        let mut fields = DialogFields::from_pairs([
            ("min", shown(params.get("yMin"))),
            ("max", shown(params.get("yMax"))),
            ("major", shown(params.get("yMajor"))),
            ("log", shown(params.get("yLog"))),
            ("format", params.get("yFormat").and_then(Value::as_str).unwrap_or_default().to_string()),
        ]);
        fields.set("id", FieldValue::Json(params.get("id").cloned().unwrap_or_default()));
        fields.set("reversed", params.get("catReversed").and_then(Value::as_bool).unwrap_or(false));
        fields.set("hidden", params.get("yHidden").and_then(Value::as_bool).unwrap_or(false));
        fields.set("gap", params.get("gapWidth").and_then(Value::as_f64).unwrap_or(150.0));
        fields.set("overlap", params.get("overlap").and_then(Value::as_f64).unwrap_or(0.0));
        fields.set("hole", params.get("holeSize").and_then(Value::as_f64).unwrap_or(50.0));
        let doughnut = params.get("doughnut").and_then(Value::as_bool).unwrap_or(false);
        let rows = vec![
            Param::read_only_text("note", "", tl!("Leave a box empty for the automatic value.")).full_width(),
            Param::new("min", tl!("Minimum:"), ParamKind::text("")),
            Param::new("max", tl!("Maximum:"), ParamKind::text("")),
            Param::new("major", tl!("Major unit:"), ParamKind::text("")),
            Param::new("log", tl!("Logarithmic scale, base (2 to 1000):"), ParamKind::text("")),
            Param::new("format", tl!("Number format:"), ParamKind::text("")),
            Param::new("hidden", tl!("Hide the value axis"), ParamKind::bool(false)),
            Param::new("reversed", tl!("Categories in reverse order"), ParamKind::bool(false)),
            Param::new("gap", tl!("Gap width (%):"), ParamKind::number(Some(0.0), Some(500.0), 150.0, 1.0, 0)),
            Param::new("overlap", tl!("Series overlap (%):"), ParamKind::number(Some(-100.0), Some(100.0), 0.0, 1.0, 0)),
            Param::new("hole", tl!("Doughnut hole size (%):"), ParamKind::number(Some(10.0), Some(90.0), 50.0, 1.0, 0)).shown(doughnut),
            Param::new("id", "id", ParamKind::int(Some(0), None, 0)).shown(false),
        ];
        form(ctx, "chartAxis", "Format Axes", fields, rows, "OK")
    }

    /// A box that is empty means automatic (`null`); anything else must be a number.
    fn number(fields: &DialogFields, key: &str, what: &str) -> Result<Value, String> {
        let text = fields.text(key).unwrap_or_default().trim();
        if text.is_empty() {
            return Ok(Value::Null);
        }
        text.parse::<f64>().ok().filter(|n| n.is_finite()).map(|n| json!(n)).ok_or_else(|| format!("{what} must be a number"))
    }

    /// Applies the settings in one `chart.options` call, so one Undo takes them back.
    pub(crate) fn finish(app: &mut SlideApp, result: &ParamResult, _: &mut DialogHost) -> Result<(), String> {
        let f = &result.fields;
        let format = f.text("format").unwrap_or_default().trim();
        app.run(
            "chart.options",
            json!({
                "id": f.get("id"),
                "yMin": number(f, "min", "Minimum")?,
                "yMax": number(f, "max", "Maximum")?,
                "yMajor": number(f, "major", "Major unit")?,
                "yLog": number(f, "log", "The logarithmic base")?,
                "yFormat": if format.is_empty() { Value::Null } else { json!(format) },
                "yHidden": f.bool("hidden").unwrap_or(false),
                "catReversed": f.bool("reversed").unwrap_or(false),
                "gapWidth": f.number("gap"),
                "overlap": f.number("overlap"),
                "holeSize": f.number("hole"),
            }),
        )
        .map(|_| ())
    }
}

/// The layout rename form.
pub(crate) mod rename_layout {
    use super::{Context, DialogHost, HostedParamDialog, ParamResult, SlideApp, Value, finish_rename, rename};

    /// Opens the layout name editor.
    pub(crate) fn open(_: &SlideApp, ctx: &Context, params: &Value) -> HostedParamDialog {
        rename(ctx, params, "renameLayout", "Rename Layout", None)
    }

    /// Renames the active layout.
    pub(crate) fn finish(app: &mut SlideApp, result: &ParamResult, _: &mut DialogHost) -> Result<(), String> {
        finish_rename(app, result)
    }
}

/// The linear equation insertion form.
pub(crate) mod equation {
    use super::{Context, DialogFields, DialogHost, HostedParamDialog, Param, ParamKind, ParamResult, SlideApp, Value, form, json};

    /// Opens the equation editor with its linear notation guide.
    pub(crate) fn open(_: &SlideApp, ctx: &Context, _: &Value) -> HostedParamDialog {
        form(
            ctx,
            "equation",
            "Equation",
            DialogFields::new(),
            vec![
                Param::read_only_text("note", "", tl!("Type an equation in linear form (e.g. a^2+b^2=c^2, x=(-b±√(b^2-4ac))/2a).")).full_width(),
                Param::read_only_text("plain_text_note", "", tl!("Equations currently insert as plain text without formatted math layout."))
                    .full_width(),
                Param::new("eq", tl!("Equation"), ParamKind::text("")).hint(tl!("Equation")).full_width(),
            ],
            "Insert",
        )
    }

    /// Inserts and formats a nonempty equation through registered commands.
    pub(crate) fn finish(app: &mut SlideApp, result: &ParamResult, _: &mut DialogHost) -> Result<(), String> {
        let text = result.fields.text("eq").unwrap_or_default();
        if text.is_empty() {
            return Ok(());
        }
        let pretty = crate::dialogs::equation::pretty_equation(text);
        let size = app.session.active().map(|s| s.doc.slide_size).unwrap_or(deckcraft_model::defaults::WIDE);
        app.run("insert.textBox", json!({"rect": [size.width / 2.0 - 150.0, size.height / 2.0 - 25.0, 300, 50], "text": pretty}))?;
        app.run("text.exit", json!({}))?;
        app.run("format.font", json!({"family": "Liberation Serif"}))?;
        app.run("format.italic", json!({"on": true}))?;
        app.run("format.size", json!({"size": 28})).map(|_| ())
    }
}

/// The diagram insertion form.
pub(crate) mod smartart {
    use super::{Bind, Context, DialogFields, DialogHost, HostedParamDialog, Param, ParamKind, ParamResult, SlideApp, Value, form, json};

    /// Opens a layout gallery alongside the item editor. Picking a tile changes only the form.
    pub(crate) fn open(app: &SlideApp, ctx: &Context, _: &Value) -> HostedParamDialog {
        use crate::ribbon::diagram_thumbs::DiagramThumbs;
        use crate::ribbon::{diagram_layout_selection, diagram_layout_tiles};

        let source = app.session.active().map(|active| (active.doc.clone(), active.selection.slide));
        let kind = Param::custom("kind", tl!("Graphic"), move |ui, fields, _| {
            let Some((doc, slide)) = &source else { return ui.response() };
            let pictures = DiagramThumbs::new(doc, *slide, "", "", None);
            let current = fields.text("kind").unwrap_or("process");
            let mut selection = diagram_layout_selection(current);
            let shown = diagram_layout_tiles(ui, "insert.smartArt", &pictures, Bind::bound(&mut selection), 5);
            if let Some(kind) = selection.lead.filter(|kind| *kind != current) {
                fields.set("kind", kind);
            }
            shown.response.response
        })
        .opens_with("process")
        .full_width();
        form(
            ctx,
            "smartart",
            "Choose a Diagram Graphic",
            DialogFields::new(),
            vec![
                Param::read_only_text("note", "", tl!("Pick a graphic; type one item per line.")).full_width(),
                kind,
                Param::new("text", tl!("Diagram items"), ParamKind::text("Plan\nBuild\nLaunch")).multiline(5).hint(tl!("Diagram items")).full_width(),
            ],
            "Insert",
        )
    }

    /// Inserts the nonblank lines without trimming their contents.
    pub(crate) fn finish(app: &mut SlideApp, result: &ParamResult, _: &mut DialogHost) -> Result<(), String> {
        let fields = &result.fields;
        let items: Vec<_> = fields.text("text").unwrap_or_default().lines().filter(|line| !line.trim().is_empty()).collect();
        app.run("insert.smartArt", json!({"kind": fields.text("kind"), "items": items}))?;
        app.ui.pane = Some("smartart".into());
        Ok(())
    }
}
