//! The Animation Pane's settings for the picked effect: option, start, timing, repeat, easing, and
//! the buttons that reorder or remove it. Each field runs `animation.timing` or `animation.options`
//! with the effect's `index`.

use craft::ui::buttons::Button;
use craft::ui::choice::Checkbox;
use craft::ui::contract::{Bind, Entry, FieldLayout, Props as _, Show as _, ShowContainer as _};
use craft::ui::form::Field;
use craft::ui::layout_components::Row;
use craft::ui::pickers::Select;
use craft::ui::runtime::env::{UnitKind, Word};
use craft::ui::sections::Section;
use craft::ui::text::{NumberField, StepArrows};
use deckcraft_model::anim::ANIMATIONS;
use deckcraft_model::{AnimClass, AnimStart, Animation};
use egui::Ui;
use serde_json::json;

use super::run;
use crate::SlideApp;
use crate::ribbon::animations::{animation_effect_rows, animation_option_label};

/// The repeat choices PowerPoint's Effect Options offers, as (label, stored count). `u32::MAX` is
/// "until next click".
const REPEATS: [(&str, u32); 7] = [("None", 1), ("2", 2), ("3", 3), ("4", 4), ("5", 5), ("10", 10), ("Until Next Click", u32::MAX)];

/// The repeat count as the pane lists it: 0 and 1 are both "once".
fn repeat_key(repeat: u32) -> u32 {
    if repeat == 0 { 1 } else { repeat }
}

/// The After Animation choices, as (label, stored value). A dim colour stays a grey; any other
/// colour set by a command shows as "Dim to Gray" only when it is that grey (see `after_key`).
const AFTERS: [(&str, &str); 4] =
    [("Don't Dim", "none"), ("Hide After Animation", "hide"), ("Hide on Next Click", "hideOnNextClick"), ("Dim to Gray", "#808080")];

/// The list entry for a stored `after`; a colour other than the offered grey shows as dimming too.
fn after_key(after: Option<&str>) -> &'static str {
    match after {
        None => "none",
        Some("hide") => "hide",
        Some("hideOnNextClick") => "hideOnNextClick",
        Some(_) => "#808080",
    }
}

fn select(ui: &mut Ui, label: &'static str, current: &str, items: &[(String, String)]) -> Option<String> {
    let entries: Vec<_> = items.iter().map(|(name, value)| Entry::new(value.clone(), name.clone())).collect();
    let mut field = Field::new(Word::plain(crate::i18n::t(label)))
        .layout(FieldLayout::Beside)
        .id_salt(label)
        .show(ui, |ui, _| Select::new(Word::plain(crate::i18n::t(label)), Bind::given(current.to_owned()), &entries).show(ui));
    field.settle(|_, output| output.events.committed().cloned()).flatten().filter(|picked| picked != current)
}

fn number(ui: &mut Ui, label: &'static str, value: f64, percent: bool) -> Option<f64> {
    let mut field = Field::new(Word::plain(crate::i18n::t(label))).layout(FieldLayout::Beside).id_salt(label).show(ui, |ui, _| {
        let field = NumberField::new(Word::plain(crate::i18n::t(label)), Bind::given(Some(value)))
            .range(0.0..=f64::MAX)
            .step(if percent { 5.0 } else { 0.25 })
            .step_arrows(StepArrows::Trailing);
        if percent { field.unit_kind(UnitKind::Percent).show(ui) } else { field.unit("s").show(ui) }
    });
    field.settle(|_, output| output.events.committed().copied().flatten()).flatten().filter(|shown| (*shown - value).abs() > 1e-9)
}

/// The kinds of effect the pane lists, as (class, label). Media calls have no choice to make.
const CLASSES: [(AnimClass, &str); 4] =
    [(AnimClass::Entrance, "Entrance"), (AnimClass::Emphasis, "Emphasis"), (AnimClass::Exit, "Exit"), (AnimClass::Path, "Motion Paths")];

/// The kind and the effect of the picked animation: the pane's version of the ribbon's gallery. The
/// new effect keeps the animation's start, timing and repeat.
fn change_effect(app: &mut SlideApp, ui: &mut Ui, i: usize, a: &Animation) {
    if !CLASSES.iter().any(|(class, _)| *class == a.class) {
        return;
    }
    let kinds: Vec<_> = CLASSES.iter().map(|(class, name)| (crate::i18n::tc("animation", name).to_owned(), class.xml().to_owned())).collect();
    if let Some(kind) = select(ui, "Type", a.class.xml(), &kinds)
        && let Some((class, _)) = CLASSES.iter().find(|(class, _)| class.xml() == kind)
        && let Some(first) = ANIMATIONS.iter().find(|row| row.2 == *class)
    {
        run(app, "animation.change", json!({"index": i, "effect": first.0, "class": class.xml()}));
        return;
    }
    let effects: Vec<_> =
        ANIMATIONS.iter().filter(|row| row.2 == a.class).map(|row| (crate::i18n::tc("animation", row.1).to_owned(), row.0.to_owned())).collect();
    if let Some(effect) = select(ui, "Effect", &a.effect, &effects) {
        run(app, "animation.change", json!({"index": i, "effect": effect, "class": a.class.xml()}));
    }
}

/// The settings of effect `i` of `count`, a copy of which is `a`.
pub(super) fn details(app: &mut SlideApp, ui: &mut Ui, i: usize, a: &Animation, count: usize) {
    Section::fixed(Word::plain(tl!("Effect"))).id_salt(("animation-effect", i)).show(ui, |ui, _| {
        change_effect(app, ui, i, a);
        let rows = animation_effect_rows(&a.effect, a.class, Some(a.option.as_str()));
        if rows.len() > 1 {
            let options: Vec<_> = rows.iter().map(|(option, _)| (animation_option_label(&a.effect, option), (*option).to_owned())).collect();
            if let Some(option) = select(ui, "Direction", &a.option, &options) {
                run(app, "animation.options", json!({"index": i, "option": option}));
            }
        }
        let start = match a.start {
            AnimStart::OnClick => "onClick",
            AnimStart::WithPrevious => "withPrevious",
            AnimStart::AfterPrevious => "afterPrevious",
        };
        let starts = [("On Click", "onClick"), ("With Previous", "withPrevious"), ("After Previous", "afterPrevious")]
            .map(|(name, value)| (crate::i18n::t(name).to_owned(), value.to_owned()));
        if let Some(start) = select(ui, "Start", start, &starts) {
            run(app, "animation.timing", json!({"index": i, "start": start}));
        }
        for (label, key, ms) in [("Duration", "duration", a.duration_ms), ("Delay", "delay", a.delay_ms)] {
            if let Some(seconds) = number(ui, label, f64::from(ms) / 1000.0, false) {
                run(app, "animation.timing", json!({"index": i, (key): (seconds * 1000.0).round() as u64}));
            }
        }
        let repeats: Vec<_> = REPEATS.iter().map(|(name, n)| (crate::i18n::t(name).to_owned(), n.to_string())).collect();
        if let Some(n) = select(ui, "Repeat", &repeat_key(a.repeat).to_string(), &repeats).and_then(|n| n.parse::<u32>().ok()) {
            run(app, "animation.timing", json!({"index": i, "repeat": n}));
        }
        if let Some(on) = Checkbox::new(Bind::given(a.rewind)).label(Word::plain(tl!("Rewind when done playing"))).show(ui).events.committed() {
            run(app, "animation.timing", json!({"index": i, "rewind": *on}));
        }
        for (label, key, value) in
            [("Smooth start", "smoothStart", a.smooth_start), ("Smooth end", "smoothEnd", a.smooth_end), ("Bounce end", "bounceEnd", a.bounce_end)]
        {
            if let Some(percent) = number(ui, label, value * 100.0, true) {
                run(app, "animation.timing", json!({"index": i, (key): (percent / 100.0).clamp(0.0, 1.0)}));
            }
        }
        let current = after_key(a.after.as_deref());
        let afters: Vec<_> = AFTERS.iter().map(|(name, value)| (crate::i18n::t(name).to_owned(), (*value).to_owned())).collect();
        if let Some(after) = select(ui, "After Animation", current, &afters) {
            run(app, "animation.timing", json!({"index": i, "after": after}));
        }
        if a.after.is_some() {
            // craft-pptx has no reader or writer for it yet, so say so rather than lose it silently.
            ui.label(egui::RichText::new(tl!("Saved in .deckcraft files only; a .pptx file does not keep it yet.")).small().weak());
        }
        Row::new().wrap(true).show(ui, |ui, _| {
            if Button::new(Word::plain(tl!("▲ Move Earlier"))).enabled(i > 0).show(ui).clicked() {
                run(app, "animation.move", json!({"index": i, "to": i - 1}));
            }
            if Button::new(Word::plain(tl!("▼ Move Later"))).enabled(i + 1 < count).show(ui).clicked() {
                run(app, "animation.move", json!({"index": i, "to": i + 1}));
            }
            if Button::new(Word::plain(tl!("Remove"))).show(ui).clicked() {
                app.anim_pane = Default::default();
                run(app, "animation.remove", json!({"index": i}));
            }
        });
    });
}
