//! The list's soft end. A wheel (or a touchpad) that goes on past the last file carries the list a little further, against a growing
//! resistance, and a spring brings it back, as on a phone: it comes in with the speed the list had and turns round in one motion. Under
//! the last file, and moving with it, a line says that this was all. At the top the list gives the same way, without words. WHY: the
//! list stopped dead in the middle of a glide, as if it had hit something.
//!
//! The list is moved as a scroll moves it, by whole pixels of the screen and all of it at once (`Pulled`). Moved by its layout, each
//! text, icon and highlight came to the next pixel at a moment of its own, and the files shook on the slow way back. The scrollbar
//! stays where it is and gives in its own way (`Scrollbar::pulled`): it took its place from the list and rode up and down with it.

use std::time::Instant;

use super::*;
use crate::glide_light::Spring;

/// The nearer to this (pixels), the less the wheel moves the list.
const LIMIT: f32 = 130.;
/// The part of the wheel's speed the list goes on with past its end.
const GIVES: f32 = 0.6;
/// The fastest it comes in (pixels a second), however hard the wheel was spun: some 90 pixels of way against the spring.
const FASTEST: f32 = 2600.;
/// The spring that brings it back (radians a second, no swing): about the one of a phone's lists.
const BACK: f32 = 11.;
/// The room for the line under the last file.
const LINE_H: f32 = 40.;

/// How far the list is past its end, in pixels: past the last file above 0, past the first below.
#[derive(Default)]
pub(super) struct Pull {
    at: Spring,
    /// What the wheel has gone since the last frame.
    turned: f32,
    last: Option<Instant>,
}

impl Pull {
    pub(super) fn px(&self) -> f32 {
        self.at.at
    }

    /// The wheel went `by` pixels further, and the list could not (`by` above 0: down).
    fn push(&mut self, by: f32) {
        self.turned += by;
    }

    /// One frame; true while it is off its place.
    fn step(&mut self, now: Instant) -> bool {
        if self.turned == 0. && self.last.is_none() {
            return false;
        }
        let dt = self.last.map_or(1. / 120., |t| now.saturating_duration_since(t).as_secs_f32()).clamp(0.001, 0.05);
        self.last = Some(now);
        let turned = std::mem::take(&mut self.turned);
        if turned != 0. {
            // (against the resistance on the way out only)
            let left = if turned * self.at.at > 0. { (1. - self.at.at.abs() / LIMIT).max(0.) } else { 1. };
            self.at.carry((turned / dt * GIVES).clamp(-FASTEST, FASTEST) * left);
        }
        if self.at.step_with(0., dt, BACK, 1.) || turned != 0. {
            return true;
        }
        *self = Pull::default();
        false
    }
}

impl FolderView {
    /// The wheel's (or touchpad's) next piece, before the list has it.
    pub(super) fn pull_past_end(&mut self, ev: &ScrollEvent, cx: &mut Context<Self>) {
        if ev.modifiers.control || ev.modifiers.shift || self.view_mode == ViewMode::Columns || !crate::settings::animations() || cx.reduce_motion() {
            return;
        }
        let down = -f32::from(ev.delta.pixel_delta(px(20.)).y);
        let handle = self.scroll.0.borrow().base_handle.clone();
        let (off, most) = (-f32::from(handle.offset().y), f32::from(handle.max_offset().y));
        // (a list that fits its window has no end to come to)
        if down == 0. || most <= 1. {
            return;
        }
        if down > 0. && off >= most - 0.5 || down < 0. && off <= 0.5 {
            self.pull.push(down);
            cx.notify();
        }
    }

    /// `body` where the pull has it, with the line in the space under it.
    pub(super) fn with_pull(&mut self, body: AnyElement, p: &Palette, window: &Window) -> AnyElement {
        if self.pull.step(Instant::now()) {
            window.request_animation_frame();
        }
        let at = self.pull.px();
        super::frame_trace::note_pull(at);
        // (always the same elements, pulled or not: nothing is laid out anew where the pull begins and ends)
        let moved = div().size_full().relative().flex().flex_col().child(body).when(at > 0., |d| {
            d.child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .top(relative(1.))
                    .h(px(LINE_H))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_sm()
                    .text_color(p.text_secondary)
                    .opacity(((at - 6.) / 18.).clamp(0., 1.))
                    .child(t!("Sona geldiniz")),
            )
        });
        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .relative()
            .overflow_hidden()
            .child(Pulled { child: moved.into_any_element(), up: self.pulled(window) })
            .into_any_element()
    }

    /// How far the list is moved up on screen: whole pixels of the screen.
    pub(super) fn pulled(&self, window: &Window) -> Pixels {
        let scale = window.scale_factor();
        px((self.pull.px() * scale).round() / scale)
    }
}

/// Its child, all of it `up` from where it was laid out, as a scrolled list's rows are.
struct Pulled {
    child: AnyElement,
    up: Pixels,
}

impl Element for Pulled {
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
        window.with_element_offset(point(px(0.), -self.up), |window| self.child.prepaint(window, cx));
    }

    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, _: &mut (), _: &mut (), window: &mut Window, cx: &mut App) {
        self.child.paint(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::{LIMIT, Pull};
    use std::time::{Duration, Instant};

    /// Pulls with the pieces `by`, one a frame, then lets the spring have it: where the list was on each frame.
    fn run(by: &[f32], hz: f32) -> Vec<f32> {
        let (mut pull, mut t, mut out) = (Pull::default(), Instant::now(), vec![0.]);
        assert!(!pull.step(t), "at rest no frame is asked for");
        for i in 0.. {
            if let Some(by) = by.get(i) {
                pull.push(*by);
            }
            let more = pull.step(t);
            out.push(pull.px());
            if !more && i >= by.len() {
                break;
            }
            t += Duration::from_secs_f32(1. / hz);
            assert!((i as f32) < 2.5 * hz, "it comes back");
        }
        out
    }

    /// A notch in pieces as the wheel's glide makes them: gently on, gently off.
    fn notch(hz: f32) -> Vec<f32> {
        let n = (0.2 * hz) as usize;
        (0..n).map(|i| 120. / n as f32 * (std::f32::consts::PI * (i as f32 + 0.5) / n as f32).sin().powi(2)).collect()
    }

    #[test]
    fn the_end_gives_and_comes_back_in_one_motion() {
        for hz in [120., 240.] {
            let at = run(&notch(hz), hz);
            let most = at.iter().cloned().fold(0f32, f32::max);
            assert!(most > 20. && most < 45., "at {hz} Hz a notch moves it {most}");
            let top = at.iter().position(|a| *a == most).unwrap();
            assert!(at[..=top].windows(2).all(|w| w[1] >= w[0]) && at[top..].windows(2).all(|w| w[1] <= w[0]), "out, then back, and no more");
            assert!(at.iter().all(|a| *a >= 0.), "it does not swing past its place");
            let back = at[top..].iter().position(|a| *a < most * 0.1).unwrap() as f32 / hz;
            assert!((0.2..0.5).contains(&back), "back in {back} s");
            // no jerk: the speed (pixels a second) changes little from frame to frame
            let speed: Vec<f32> = at.windows(2).map(|w| (w[1] - w[0]) * hz).collect();
            assert!(speed.windows(2).all(|w| (w[1] - w[0]).abs() < 60.), "{speed:?}");
        }
    }

    #[test]
    fn a_hard_spin_does_not_stretch_it_far_or_for_long() {
        let at = run(&[60.; 60], 120.);
        assert!(at.iter().all(|a| *a < LIMIT));
        assert!(at.len() < 60 + 150, "{} frames", at.len());
        let up = run(&notch(120.).iter().map(|b| -b).collect::<Vec<_>>(), 120.);
        assert!(up.iter().all(|a| *a <= 0.) && up.iter().any(|a| *a < -20.), "at the top the other way");
    }
}
