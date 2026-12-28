use super::arrange::arrange_group;
use super::insert::chart_menu_types;
use super::{Icon, SlideApp, json};
use craft::menu::ribbon::{RibbonGroup, RibbonRow};
use craft::ui::buttons::{Arrangement, Button};
use craft::ui::contract::{Props as _, Show as _, ShowContainer as _, Trigger};
use craft::ui::controls::disclosure::DisclosureGlyph;
use craft::ui::display::Divider;
use craft::ui::menu::{Menu, MenuItem};
use craft::ui::runtime::commands::CommandRef;

/// Opens the chart's editing and arrangement groups.
pub(crate) fn chart_design(app: &mut SlideApp, row: &mut RibbonRow<'_>) {
    row.group(RibbonGroup::new("chart.design", tl!("Chart"), Icon::ChangeChartType.id().into()), |ui| {
        let opener = Button::new(tl!("Change Chart Type"))
            .icon(Icon::ChangeChartType.id())
            .arrangement(Arrangement::Stacked)
            .trailing_icon(DisclosureGlyph::menu_button())
            .show(ui);
        Menu::new(tl!("Change Chart Type")).opened_by(&opener.response, Trigger::Click).show(ui, |ui, cx| {
            let id = app.session.active().and_then(|d| d.selection.shapes.first().copied());
            for kind in chart_menu_types() {
                let Some(kind) = kind else {
                    Divider::horizontal().show(ui);
                    continue;
                };
                let mut params = json!({"type": format!("{kind:?}")});
                if let Some(id) = id {
                    params["id"] = json!(id.0);
                }
                if MenuItem::command(CommandRef::with_params("chart.type", params)).label(kind.label()).show(ui).ran {
                    cx.request_close();
                }
            }
        });
        let chart = app.session.active().and_then(|d| {
            let id = *d.selection.shapes.first()?;
            match &d.current_slide()?.shapes.iter().find(|s| s.id == id)?.kind {
                deckcraft_model::ShapeKind::Chart(c) => Some((id, (**c).clone())),
                _ => None,
            }
        });
        if let Some((id, chart)) = chart {
            elements_menu(app, ui, id.0, &chart);
        }
        Button::command(CommandRef::with_params("app.dialog", json!({"id": "chartData"})))
            .icon(Icon::EditData.id())
            .label(tl!("Edit Data"))
            .arrangement(Arrangement::Stacked)
            .show(ui);
    });
    arrange_group(app, row);
}

/// The Add Chart Element menu: what the chart shows (title, axis titles, legend, data labels,
/// gridlines), each a `chart.options` call. A ticked row hides its element; an unticked one adds it
/// with a placeholder text that `chart.options` can replace.
/// What the Format Axes form opens with. The model keeps gap, overlap and hole as fractions of a bar
/// or the pie; the form and `chart.options` speak percent.
fn axis_dialog_params(id: u32, chart: &deckcraft_model::Chart) -> serde_json::Value {
    json!({
        "id": id,
        "yMin": chart.y_min,
        "yMax": chart.y_max,
        "yMajor": chart.y_major,
        "yLog": chart.y_log_base,
        "yFormat": chart.y_format,
        "catReversed": chart.cat_reversed,
        "yHidden": chart.y_hidden,
        "gapWidth": (chart.gap_width * 100.0).round(),
        "overlap": (chart.overlap * 100.0).round(),
        "holeSize": (chart.hole_size * 100.0).round(),
        "doughnut": chart.kind == deckcraft_model::chart::ChartType::Doughnut,
    })
}

fn elements_menu(app: &mut SlideApp, ui: &mut egui::Ui, id: u32, chart: &deckcraft_model::Chart) {
    let opener = Button::new(tl!("Chart Elements"))
        .icon(Icon::ChangeChartType.id())
        .arrangement(Arrangement::Stacked)
        .trailing_icon(DisclosureGlyph::menu_button())
        .show(ui);
    Menu::new(tl!("Chart Elements")).opened_by(&opener.response, Trigger::Click).show(ui, |ui, cx| {
        let item = |ui: &mut egui::Ui, label: &'static str, on: bool, params: serde_json::Value| {
            let mut params = params;
            params["id"] = json!(id);
            MenuItem::command(CommandRef::with_params("chart.options", params)).label(label).check(on).show(ui);
        };
        item(ui, tl!("Chart Title"), chart.title.is_some(), json!({"title": if chart.title.is_some() { None } else { Some(tl!("Chart Title")) }}));
        for (label, on, key) in
            [(tl!("Category Axis Title"), &chart.axis_titles.0, "axisTitleX"), (tl!("Value Axis Title"), &chart.axis_titles.1, "axisTitleY")]
        {
            item(ui, label, on.is_some(), json!({(key): if on.is_some() { None } else { Some(tl!("Axis Title")) }}));
        }
        for (label, key, text) in [
            (tl!("Edit Chart Title…"), "title", chart.title.as_deref()),
            (tl!("Edit Category Axis Title…"), "axisTitleX", chart.axis_titles.0.as_deref()),
            (tl!("Edit Value Axis Title…"), "axisTitleY", chart.axis_titles.1.as_deref()),
        ] {
            if MenuItem::new(label).enabled(text.is_some()).show(ui).ran {
                app.open_dialog("chartText", json!({"id": id, "key": key, "text": text.unwrap_or_default()}));
                cx.request_close();
            }
        }
        if MenuItem::new(tl!("Format Axes…")).show(ui).ran {
            app.open_dialog("chartAxis", axis_dialog_params(id, chart));
            cx.request_close();
        }
        Divider::horizontal().show(ui);
        for (label, value) in [
            (tl!("Legend: None"), None),
            (tl!("Legend: Right"), Some("r")),
            (tl!("Legend: Top"), Some("t")),
            (tl!("Legend: Bottom"), Some("b")),
            (tl!("Legend: Left"), Some("l")),
        ] {
            item(ui, label, chart.legend.as_deref() == value, json!({"legend": value}));
        }
        Divider::horizontal().show(ui);
        item(ui, tl!("Data Labels"), chart.data_labels, json!({"dataLabels": !chart.data_labels}));
        item(ui, tl!("Major Gridlines"), chart.gridlines, json!({"gridlines": !chart.gridlines}));
        item(ui, tl!("Minor Gridlines"), chart.minor_gridlines, json!({"minorGridlines": !chart.minor_gridlines}));
    });
}

#[cfg(test)]
mod tests {
    use super::axis_dialog_params;

    /// The Format Axes form shows what `chart.options` takes back: with the form's own numbers
    /// unchanged, OK leaves the chart as it was (it once read 2 % for a 219 % gap).
    #[test]
    fn the_axis_form_opens_with_the_percentages_the_command_takes() {
        let mut chart = deckcraft_model::Chart::default();
        chart.gap_width = 0.5;
        chart.overlap = -0.25;
        chart.hole_size = 0.6;
        let params = axis_dialog_params(7, &chart);
        assert_eq!((params["gapWidth"].as_f64(), params["overlap"].as_f64(), params["holeSize"].as_f64()), (Some(50.0), Some(-25.0), Some(60.0)));
    }
}
