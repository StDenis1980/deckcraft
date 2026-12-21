use craft::behavior::{IconId, Proposal, kurbo::Point};
use craft::theme::ControlSize;
// PLAN: plan error: crates/ui-egui/Cargo.toml lacks the craft timeline feature required by cv.F22 (shell-w11).
use craft::timeline::ui::MediaControls;
use craft::ui::bars::BarBackgroundPress;
use craft::ui::buttons::IconButton;
use craft::ui::canvas::CanvasSpace;
use craft::ui::contract::{Props as _, Show as _, clicked};
use deckcraft_engine::Target;
use deckcraft_geom::Xfrm;
use deckcraft_media::PlayState;
use egui::{Rect, Ui, UiBuilder, pos2, vec2};
use serde_json::json;

use crate::SlideApp;

fn screen_rect(space: &CanvasSpace, x: &Xfrm) -> Rect {
    Rect::from_min_max(space.view.to_screen(Point::new(x.x, x.y)), space.view.to_screen(Point::new(x.x + x.w, x.y + x.h)))
}

/// Appends live video frames to the slide picture's paint slot.
pub(crate) fn show_frames(app: &mut SlideApp, ui: &mut Ui, space: &CanvasSpace) {
    let Some(d) = app.session.active() else { return };
    if d.selection.target != Target::Slides || !app.media.any_active() {
        return;
    }
    let mut shapes = Vec::new();
    for (id, x, clip) in crate::media::slide_media(&d.doc, d.selection.slide) {
        if clip.video {
            crate::media::paint_frame(ui.ctx(), &mut shapes, &app.media, id, screen_rect(space, &x), clip.crop);
        }
    }
    space.paint_picture(ui.ctx(), shapes);
}

/// Hosts the selected or hovered clip's controls within the canvas clip.
pub(crate) fn show_controls(app: &mut SlideApp, ui: &mut Ui, space: &CanvasSpace) {
    let Some(d) = app.session.active() else { return };
    if d.selection.target != Target::Slides || d.selection.text.is_some() || app.session.tool.dragging() {
        return;
    }
    let pointer = ui.input(|i| i.pointer.hover_pos());
    let media = crate::media::slide_media(&d.doc, d.selection.slide);
    let pick = media.iter().find(|(id, _, _)| d.selection.shapes.len() == 1 && d.selection.shapes[0] == *id).or_else(|| {
        media.iter().find(|(id, x, _)| {
            let r = screen_rect(space, x);
            app.media.status(*id).is_some() || pointer.is_some_and(|p| r.expand2(vec2(0.0, 40.0)).contains(p))
        })
    });
    let Some((id, x, clip)) = pick.cloned() else { return };
    let Some(shape) = d.doc.slides[d.selection.slide].shape(id) else { return };
    let name = shape.name.clone();
    let (uid, doc) = (d.uid, d.doc.clone());
    let selected = d.selection.shapes.contains(&id);
    let r = screen_rect(space, &x);
    // Tinta Office: room for the time readout under a small audio icon.
    let width = r.width().max(340.0);
    let top = r.max.y + 6.0;
    let room = Rect::from_min_size(pos2(r.center().x - width / 2.0, top), vec2(width, (space.view.rect.max.y - top).max(0.0)));
    let status = app.media.status(id);
    let position = status.as_ref().map_or(clip.trim_start_ms as f64 / 1000.0, |s| s.position);
    let duration = status.as_ref().map(|s| s.duration).filter(|d| *d > 0.0).unwrap_or(clip.duration_ms as f64 / 1000.0);
    let playing = status.as_ref().is_some_and(|s| matches!(s.state, PlayState::Playing | PlayState::Loading));
    // Tinta Presenta: a video this build can't decode says so, with links to the system's player
    // and (where FFmpeg can be used) to converting it to WebM.
    let video_error = app.media.video_error(id).map(str::to_string);
    let unplayable = video_error.is_some() || status.as_ref().is_some_and(|s| s.error.is_some());
    let convert = unplayable && crate::tinta_convert::available(app);
    let error = match &video_error {
        Some(why) => Some(crate::media::unplayable_text(why)),
        None => status.as_ref().and_then(|s| s.error.as_ref()).map(|err| format!("No sound: {err}")),
    };
    let (mut open_external, mut convert_now) = (false, false);
    let (toggle, nudge, seek): (bool, Option<f64>, Option<f64>) = ui
        .scope_builder(UiBuilder::new().id_salt(("media_controls", id.0)).max_rect(room), |ui| {
            ui.set_clip_rect(ui.clip_rect().intersect(space.view.rect));
            let controls = MediaControls::new(name, position, duration)
                .over_picture()
                .playing(playing)
                .trim((clip.trim_start_ms as f64 / 1000.0, duration - clip.trim_end_ms as f64 / 1000.0))
                .background_press(BarBackgroundPress::Absorb);
            let controls = if let Some(error) = error { controls.error(error) } else { controls };
            let output = controls.show(ui);
            if video_error.is_some() {
                open_external = craft::ui::buttons::Link::new(tl!("Open in the system player")).show(ui).clicked();
            }
            if convert {
                convert_now = craft::ui::buttons::Link::new(crate::tinta_convert::tr(crate::i18n::current().code(), crate::tinta_convert::LINK))
                    .show(ui)
                    .clicked();
            }
            (output.toggle, output.nudge, output.seek.value().copied())
        })
        .inner;
    // Hover is a held fact used only for visibility. Actions come from this pass's control output,
    // so a second pass with no input cannot replay a toggle, nudge or seek.
    let used = toggle || nudge.is_some() || seek.is_some();
    // The bar of a clip under the pointer works without selecting it first: using it selects the
    // clip, so clicking off it then stops it as it does a selected clip (#2328).
    if used && !selected {
        let _ = app.run("edit.select", json!({"ids": [id.0]}));
    }
    if toggle {
        app.media.toggle(uid, &doc, id, &clip, crate::media::Owner::Editor);
    }
    if let Some(dt) = nudge {
        app.media.seek(uid, &doc, id, &clip, (position + dt).max(0.0), crate::media::Owner::Editor);
    }
    if let Some(t) = seek {
        app.media.seek(uid, &doc, id, &clip, t, crate::media::Owner::Editor);
    }
    if open_external {
        let _ = app.run("media.openExternal", json!({"id": id}));
    }
    if convert_now {
        crate::tinta_convert::convert_now(app, id);
    }
    // A voice the bar just started is measured from this slide and selection, not from wherever
    // the editor is by the next tick.
    if used && let Some(sel) = app.session.active().map(|d| d.selection.clone()) {
        app.note_editor_media(id, &sel);
    }
}

/// Hosts play/pause buttons on the selected GIF or GIFs under the pointer.
pub(crate) fn gif_buttons(app: &mut SlideApp, ui: &mut Ui, space: &CanvasSpace, gifs: &[crate::media::Gif]) {
    let Some(d) = app.session.active() else { return };
    if d.selection.text.is_some() || app.session.tool.dragging() {
        return;
    }
    let only = if d.selection.shapes.len() == 1 { d.selection.shapes.first().copied() } else { None };
    let pointer = ui.input(|i| i.pointer.hover_pos());
    let mut toggle = None;
    for g in gifs {
        let r = screen_rect(space, &g.rect);
        if only != Some(g.id) && !pointer.is_some_and(|p| r.contains(p)) {
            continue;
        }
        let rect = crate::media::gif_button_rect(r);
        let mut button = IconButton::new(IconId::new(if g.paused { "play" } else { "pause" }))
            .id_salt(("gif_button", g.id.0))
            .variant(IconButton::OVER_PICTURE)
            .label(tl!(if g.paused { "Play animated GIF" } else { "Pause animated GIF" }));
        if rect.width() < button.measure_in(ui, Proposal::Ideal).x {
            button = button.size(ControlSize::Sm);
        }
        let size = button.measure_in(ui, Proposal::Ideal);
        if clicked(&button.show_at(ui, Rect::from_center_size(rect.center(), size))) {
            toggle = Some(g.id);
        }
    }
    // Only the pass receiving the activation emits a command; hover never becomes an event.
    if let Some(id) = toggle {
        let _ = app.run("media.gifPlay", json!({"id": id}));
    }
}
