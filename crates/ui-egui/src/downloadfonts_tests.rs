//! Download Missing Fonts opens from the font list's action, lists what Google Fonts has, and
//! downloads nothing until the user accepts.

use deckcraft_engine::Session;
use egui_kittest::Harness;
use serde_json::json;

use crate::{Services, SlideApp};

fn harness() -> Harness<'static, SlideApp> {
    let mut s = Session::with_new();
    s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
    let builder = Harness::builder().with_size(egui::vec2(1440.0, 900.0)).with_step_dt(1.0 / 60.0);
    let mut h = crate::test_harness::harness_with(s, Services::default(), builder, |_| {});
    h.run_steps(3);
    h
}

#[test]
fn the_dialog_opens_and_nothing_is_downloaded_before_the_user_accepts() {
    let mut h = harness();
    h.state_mut().open_dialog("downloadFonts", json!({"families": ["Bebas Neue", "Qqq Nonexistent Sans"]}));
    h.run_steps(3);
    assert!(crate::dialogs::open_keys(&h.ctx).iter().any(|key| key == "downloadFonts"));
    assert!(h.state().font_download.is_none(), "no request before the user says yes");
    let ctx = h.ctx.clone();
    let fields = crate::dialogs::inspect(&ctx).as_array().unwrap().iter().find(|d| d["key"] == "downloadFonts").unwrap()["fields"].clone();
    let listed = fields.to_string();
    assert!(listed.contains("Bebas Neue") && !listed.contains("Qqq"), "only the fonts Google Fonts has are offered: {listed}");
}
