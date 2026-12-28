//! Chart Design ▸ Chart Elements: the menu adds and removes the chart's title, axis titles, legend,
//! data labels and gridlines through `chart.options`, and ticks what the chart shows.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use deckcraft_engine::Session;
use deckcraft_model::{Chart, ShapeKind};
use egui::accesskit::Toggled;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

use crate::{Services, SlideApp};

fn harness() -> Harness<'static, SlideApp> {
    let mut s = Session::with_new();
    s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
    let id = s.execute("insert.chart", &json!({"type": "column"})).unwrap()["id"].as_u64().unwrap();
    s.execute("selection.select", &json!({"ids": [id]})).unwrap();
    let mut h = crate::test_harness::harness_with(s, Services::default(), Harness::builder().with_size(egui::vec2(1800.0, 900.0)), |_| {});
    h.state_mut().ui.tab = "Chart Design".into();
    h.run_steps(3);
    h
}

fn chart(h: &Harness<'_, SlideApp>) -> Chart {
    let doc = h.state().session.active().unwrap();
    let id = doc.selection.shapes[0];
    match &doc.current_slide().unwrap().shapes.iter().find(|s| s.id == id).unwrap().kind {
        ShapeKind::Chart(c) => (**c).clone(),
        _ => panic!("not a chart"),
    }
}

fn pick(h: &mut Harness<'_, SlideApp>, item: &str) {
    h.get_by_label("Chart Elements").click();
    h.run_steps(2);
    h.get_by_label(item).click();
    h.run_steps(3);
}

#[test]
fn the_menu_adds_and_removes_elements_and_ticks_what_is_shown() {
    let mut h = harness();
    let before = chart(&h);
    assert!(before.axis_titles.1.is_none() && !before.minor_gridlines);

    pick(&mut h, "Value Axis Title");
    assert!(chart(&h).axis_titles.1.is_some(), "added");
    assert!(chart(&h).axis_titles.0.is_none(), "the other axis is untouched");
    h.get_by_label("Chart Elements").click();
    h.run_steps(2);
    assert_eq!(h.get_by_label("Value Axis Title").accesskit_node().toggled(), Some(Toggled::True));
    assert_eq!(h.get_by_label("Category Axis Title").accesskit_node().toggled(), Some(Toggled::False));
    h.get_by_label("Value Axis Title").click();
    h.run_steps(3);
    assert!(chart(&h).axis_titles.1.is_none(), "a ticked row removes it");

    pick(&mut h, "Minor Gridlines");
    assert!(chart(&h).minor_gridlines);
    pick(&mut h, "Legend: Top");
    assert_eq!(chart(&h).legend.as_deref(), Some("t"));
    pick(&mut h, "Legend: None");
    assert_eq!(chart(&h).legend, None);
}

#[test]
fn an_axis_title_is_edited_in_a_dialog_and_an_empty_one_removes_it() {
    use egui::accesskit::Role;
    let mut h = harness();
    assert!(h.query_by_label("Edit Value Axis Title…").is_none(), "closed menu");
    h.get_by_label("Chart Elements").click();
    h.run_steps(2);
    assert!(h.get_by_label("Edit Value Axis Title…").accesskit_node().is_disabled(), "no title yet, nothing to edit");
    h.get_by_label("Value Axis Title").click();
    h.run_steps(3);
    h.get_by_label("Chart Elements").click();
    h.run_steps(2);
    h.get_by_label("Edit Value Axis Title…").click();
    h.run_steps(4);
    let ctx = h.ctx.clone();
    crate::dialogs::control(h.state_mut(), &ctx, "ui.dialog.set", &json!({"dialog": "top", "fields": [{"field": "text", "value": "Revenue"}]}))
        .unwrap()
        .unwrap();
    h.run_steps(2);
    h.get_by_role(Role::Dialog).get_by_role_and_label(Role::Button, "OK").click();
    h.run_steps(4);
    assert_eq!(chart(&h).axis_titles.1.as_deref(), Some("Revenue"));

    // An empty text removes the title.
    h.get_by_label("Chart Elements").click();
    h.run_steps(2);
    h.get_by_label("Edit Value Axis Title…").click();
    h.run_steps(4);
    crate::dialogs::control(h.state_mut(), &ctx, "ui.dialog.set", &json!({"dialog": "top", "fields": [{"field": "text", "value": ""}]}))
        .unwrap()
        .unwrap();
    h.run_steps(2);
    h.get_by_role(Role::Dialog).get_by_role_and_label(Role::Button, "OK").click();
    h.run_steps(4);
    assert_eq!(chart(&h).axis_titles.1, None);
}

#[test]
fn the_axis_scale_is_set_in_a_dialog_and_an_empty_box_means_automatic() {
    use egui::accesskit::Role;
    let mut h = harness();
    let set = |h: &mut Harness<'_, SlideApp>, fields: serde_json::Value| {
        h.get_by_label("Chart Elements").click();
        h.run_steps(2);
        h.get_by_label("Format Axes…").click();
        h.run_steps(4);
        let ctx = h.ctx.clone();
        crate::dialogs::control(h.state_mut(), &ctx, "ui.dialog.set", &json!({"dialog": "top", "fields": fields})).unwrap().unwrap();
        h.run_steps(2);
        h.get_by_role(Role::Dialog).get_by_role_and_label(Role::Button, "OK").click();
        h.run_steps(4);
    };
    set(
        &mut h,
        json!([
            {"field": "min", "value": "10"},
            {"field": "max", "value": "90"},
            {"field": "major", "value": "20"},
            {"field": "reversed", "value": true}
        ]),
    );
    let c = chart(&h);
    assert_eq!((c.y_min, c.y_max, c.y_major, c.cat_reversed), (Some(10.0), Some(90.0), Some(20.0), true));
    // The dialog starts from what the chart has, and an emptied box goes back to automatic.
    set(&mut h, json!([{"field": "min", "value": ""}, {"field": "major", "value": ""}, {"field": "reversed", "value": false}]));
    let c = chart(&h);
    assert_eq!((c.y_min, c.y_max, c.y_major, c.cat_reversed), (None, Some(90.0), None, false));
}
