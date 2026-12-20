//! Which display carries which window while a show runs with Presenter View: the slides go to a
//! display other than the editor's (the projector), Presenter View to the editor's display, and the
//! editor window goes back where it was when the show ends.
//!
//! The choice is a pure function of the monitor list so tests can pin it; the window commands go
//! through [`WindowHost`], so what really happens on a given OS and window system is up to winit.

use craft::behavior::Monitor;
use craft::ui::runtime::windows::{WindowAction, WindowHost};
use egui::{Pos2, Rect, Vec2, ViewportId};

/// The display for the audience's slides: the first one that is not the editor's.
pub(crate) fn audience_display(monitors: &[Monitor], editor: &Monitor) -> Option<Monitor> {
    monitors.iter().find(|m| m.pos_px != editor.pos_px).cloned()
}

/// Where Presenter View goes on the editor's display, in the points of a window at `scale`: the
/// usable area less a margin, so the window keeps its title bar and the taskbar stays clear.
pub(crate) fn presenter_rect(editor: &Monitor, scale: f32) -> Rect {
    const MARGIN: f32 = 32.0;
    let area = match editor.work_px {
        Some((pos, size)) => {
            let mut m = editor.clone();
            m.pos_px = pos;
            m.size_px = size;
            m.points_at(scale)
        }
        None => editor.points_at(scale),
    };
    area.shrink2(Vec2::splat(MARGIN).min(area.size() / 4.0))
}

/// What the app has moved for the running show.
#[derive(Default)]
pub(crate) struct Displays {
    /// The editor window as it was before the show took it to the audience display.
    moved: Option<Moved>,
    /// The show (by instance) whose audience display has been chosen.
    audience_for: u64,
    /// The show (by instance) whose Presenter View window has been placed.
    presenter_for: u64,
}

struct Moved {
    /// The editor window's outer rect before the move.
    restore: Rect,
    /// The display the editor was on, where Presenter View goes.
    editor: Monitor,
}

impl Displays {
    /// Moves the editor window, which the shell is about to hold full screen for the show, to the
    /// audience display. Once per show, on its first pass with Presenter View on.
    pub(crate) fn place_audience(&mut self, ctx: &egui::Context, instance: u64) {
        if self.audience_for == instance {
            return;
        }
        self.audience_for = instance;
        let host = WindowHost::of(ctx);
        let (Some(editor), Some(facts)) = (host.monitor_of(ViewportId::ROOT), host.facts(ViewportId::ROOT)) else { return };
        let Some(audience) = audience_display(&host.monitors(), &editor) else { return };
        let scale = facts.scale.unwrap_or(1.0).max(f32::EPSILON);
        let outer = facts.outer.unwrap_or(facts.inner);
        let display = editor.points_at(scale);
        let covers = (outer.min - display.min).abs().max_elem() < 2.0 && (outer.size() - display.size()).abs().max_elem() < 2.0;
        // A window that already covers its display is full screen: its own rect says nothing of where
        // it was, so it comes back as a window inside the display.
        let restore = if covers { display.shrink2(display.size() * 0.1) } else { outer };
        self.moved = Some(Moved { restore, editor });
        // Out of full screen, over to the audience display, back into full screen: a full-screen
        // window stays on the display it is on.
        let target = Pos2::new(audience.pos_px[0] as f32, audience.pos_px[1] as f32) / scale + Vec2::splat(48.0);
        host.act(ViewportId::ROOT, WindowAction::SetFullscreen(false));
        host.act(ViewportId::ROOT, WindowAction::SetOuterPosition(target));
        host.act(ViewportId::ROOT, WindowAction::SetFullscreen(true));
    }

    /// Puts the Presenter View window on the editor's display, once per show, as soon as the window
    /// has reported where it is.
    pub(crate) fn place_presenter(&mut self, ctx: &egui::Context, instance: u64, viewport: ViewportId) {
        if self.presenter_for == instance {
            return;
        }
        let Some(moved) = self.moved.as_ref() else { return };
        let host = WindowHost::of(ctx);
        let Some(facts) = host.facts(viewport) else { return };
        self.presenter_for = instance;
        host.set_outer(viewport, presenter_rect(&moved.editor, facts.scale.unwrap_or(1.0)));
    }

    /// Brings the editor window back once the show is gone.
    pub(crate) fn restore(&mut self, ctx: &egui::Context) {
        let Some(moved) = self.moved.take() else { return };
        let host = WindowHost::of(ctx);
        host.act(ViewportId::ROOT, WindowAction::SetFullscreen(false));
        host.set_outer(ViewportId::ROOT, moved.restore);
    }

    /// Whether a show has taken the editor window to another display.
    pub(crate) fn editor_moved(&self) -> bool {
        self.moved.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use craft::behavior::MonitorKey;

    fn monitor(i: i32, w: u32) -> Monitor {
        Monitor::new(MonitorKey::new(format!("Display {i}"), [w, 1080]), [i * 1920, 0], [w, 1080], 1.0)
    }

    #[test]
    fn the_audience_gets_a_display_other_than_the_editors() {
        let shown = [monitor(0, 1920), monitor(1, 1920), monitor(2, 1920)];
        for editor in &shown {
            let audience = audience_display(&shown, editor).unwrap();
            assert_ne!(audience.pos_px, editor.pos_px);
        }
        assert!(audience_display(&shown[..1], &shown[0]).is_none(), "one display has nowhere to send the show");
    }

    #[test]
    fn presenter_view_lies_inside_the_editors_usable_area() {
        let editor = monitor(0, 1920).with_work_px([0, 0], [1920, 1040]);
        let rect = presenter_rect(&editor, 1.0);
        let area = Rect::from_min_size(Pos2::ZERO, Vec2::new(1920.0, 1040.0));
        assert!(area.contains_rect(rect));
        assert!(rect.width() > 1000.0 && rect.height() > 600.0);
        let scaled = presenter_rect(&monitor(1, 1920), 2.0);
        assert!(scaled.min.x >= 960.0, "points of a 2x window: the second display starts at 960: {scaled:?}");
    }
}
