//! Going into a folder and out of it: the files slide in from the right, and back from the left, with the path and the tab's name
//! (`path_motion`). Nothing waits for it: the files are there and answer from the first frame. The list moves by whole pixels of the
//! screen, all of it at once, as a scrolled list does (see `end_bounce`): moved by its layout, texts and icons came to the next pixel
//! each at a moment of its own.

use std::time::Instant;

use super::*;
use crate::nav_anim::NavTransition;

impl FolderView {
    /// The way the last folder was opened or left, as the settings have it (`None`: without a motion).
    pub fn nav_way(&self) -> Option<NavTransition> {
        self.nav_way?.apply_pref(crate::settings::folder_animations())
    }

    /// The list (or page) `el` on its way in. `sideways`: it may slide sideways (not in Columns, which go sideways themselves).
    pub(super) fn wrap_nav_anim(&mut self, el: AnyElement, sideways: bool, window: &Window, cx: &App) -> AnyElement {
        let step = self.nav_step(sideways, cx);
        super::frame_trace::note_step(step.is_some());
        let mut by = Point::default();
        if let Some(f) = step {
            window.request_animation_frame();
            let snap = |v: f32| px((v * window.scale_factor()).round() / window.scale_factor());
            by = point(snap(f.dx), snap(f.dy));
        }
        // (always the same elements: nothing is laid out anew where the motion begins and ends)
        let el = div().flex_1().min_h_0().size_full().flex().flex_col().when_some(step, |d, f| d.opacity(f.opacity)).child(el);
        div().flex_1().min_h_0().size_full().overflow_hidden().flex().flex_col().child(Shifted { child: el.into_any_element(), by }).into_any_element()
    }

    fn nav_step(&mut self, sideways: bool, cx: &App) -> Option<crate::nav_anim::NavFrame> {
        let (kind, _, _) = self.nav_anim.filter(|_| crate::settings::folder_animations().is_on() && !cx.reduce_motion())?;
        // (from the first frame that shows the folder, not from when its files were asked for)
        let t = self.nav_began.get_or_insert_with(Instant::now).elapsed().as_secs_f32() * 1000. / kind.duration_ms() as f32;
        if t >= 1. || kind.is_horizontal() && !sideways {
            (self.nav_anim, self.nav_began) = (None, None);
            return None;
        }
        Some(crate::nav_anim::frame(kind, t))
    }
}

/// Its child, all of it `by` away from where it was laid out, as a scrolled list's rows are.
pub(super) struct Shifted {
    pub(super) child: AnyElement,
    pub(super) by: Point<Pixels>,
}

impl Element for Shifted {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, _: &mut (), window: &mut Window, cx: &mut App) {
        window.with_element_offset(self.by, |window| self.child.prepaint(window, cx));
    }

    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, _: &mut (), _: &mut (), window: &mut Window, cx: &mut App) {
        self.child.paint(window, cx);
    }
}
