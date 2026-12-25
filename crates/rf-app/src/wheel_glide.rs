//! The mouse wheel in a window: the list glides to where the wheel sent it, as in Skerrin.
//!
//! WHY. The window layer spreads a notch over the next frames, but it sets off at full speed and is done in 135 ms: turned slowly, the
//! wheel moved the list in small jerks, one a notch. Here the wheel's way goes through a spring that hardly swings: it sets off
//! gently, lands softly, and keeps its speed when the next notch comes in the middle of a move, so several notches are one motion.
//!
//! HOW. An element at the window's root takes each turn of the wheel before anything else sees it and sends it on in small pieces, one
//! a frame, as wheel events at the same place: whatever would have scrolled scrolls, in every page, and by exactly as much. A
//! touchpad's fine steps, Ctrl and the wheel (the zoom) and a wheel set to a screen at a time are left as they are.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Instant;

use gpui::*;

use crate::glide_light::Spring;

/// The spring works in pixels (when to stop is told in them); the wheel's lines are about this tall.
const LINE: f32 = 20.;
/// How stiff (radians a second) and how damped (1: never past the end). With the window layer's own spreading before it a notch takes
/// about a quarter of a second, most of the way in half of that.
const OMEGA: f32 = 40.;
const DAMPING: f32 = 1.;

thread_local! {
    /// Set while a piece is sent on: it is not to be taken again.
    static OURS: Cell<bool> = const { Cell::new(false) };
}

#[derive(Default)]
pub struct Wheel {
    x: Way,
    y: Way,
    /// The last frame, while it runs.
    last: Option<Instant>,
    /// The usual time from frame to frame (seconds).
    beat: f32,
    /// The last turn of the wheel: its place and keys go with every piece.
    turned: Option<ScrollEvent>,
}

/// The wheel's way along one axis, in pixels: how far it has gone, and where to.
#[derive(Default)]
struct Way {
    gone: Spring,
    to: f32,
}

impl Way {
    fn turn(&mut self, by: f32) {
        // (turned back: what was left of the old way is dropped)
        if (self.to - self.gone.at) * by < 0. {
            self.to = self.gone.at;
        }
        self.to += by;
    }

    /// The piece for a frame of `dt` seconds.
    fn piece(&mut self, dt: f32) -> f32 {
        let from = self.gone.at;
        self.gone.step_with(self.to, dt, OMEGA, DAMPING);
        let piece = self.gone.at - from;
        if self.rests() {
            // (counted from the start again: the numbers stay small however long one scrolls)
            *self = Way::default();
        }
        piece
    }

    fn rests(&self) -> bool {
        self.gone.at == self.to
    }
}

impl Wheel {
    /// The time this frame counts for. A frame's callback comes a little early or late, but the frames are shown evenly: one that is
    /// about as long as usual counts as the usual one, else the list would move unevenly.
    fn frame_time(&mut self, now: Instant) -> f32 {
        let real = self.last.map_or(1. / 120., |t| now.saturating_duration_since(t).as_secs_f32()).clamp(0.001, 0.05);
        if self.beat > 0. && (real / self.beat - 1.).abs() < 0.4 {
            self.beat += (real - self.beat) * 0.1;
            self.last = Some(now);
            return self.beat;
        }
        self.beat = real;
        self.last = Some(now);
        real
    }
}

pub type SharedWheel = Rc<RefCell<Wheel>>;

/// Put first in the window's root.
pub fn wheel_glide(wheel: &SharedWheel) -> impl IntoElement + use<> {
    let wheel = wheel.clone();
    canvas(
        |_, _, _| (),
        move |_, _, window, cx| {
            if !cx.global::<crate::settings::Settings>().smooth_scroll || !crate::settings::animations() {
                return;
            }
            window.on_mouse_event(move |ev: &ScrollEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture || ev.modifiers.control || OURS.get() {
                    return;
                }
                let ScrollDelta::Lines(by) = ev.delta else { return };
                cx.stop_propagation();
                let mut w = wheel.borrow_mut();
                w.x.turn(by.x * LINE);
                w.y.turn(by.y * LINE);
                let runs = w.last.is_some();
                if !runs {
                    w.last = Some(Instant::now());
                }
                w.turned = Some(ev.clone());
                drop(w);
                if !runs {
                    next(wheel.clone(), window);
                }
            });
        },
    )
    .absolute()
    .size_0()
}

fn next(wheel: SharedWheel, window: &mut Window) {
    window.on_next_frame(move |window, cx| {
        let mut w = wheel.borrow_mut();
        let Some(at) = w.turned.clone() else { return };
        let dt = w.frame_time(Instant::now());
        let piece = point(w.x.piece(dt) / LINE, w.y.piece(dt) / LINE);
        let more = !w.x.rests() || !w.y.rests();
        if !more {
            w.last = None;
        }
        drop(w);
        OURS.set(true);
        window.dispatch_event(PlatformInput::Scroll(ScrollEvent { delta: ScrollDelta::Lines(piece), ..at }), cx);
        OURS.set(false);
        if more {
            next(wheel, window);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::{LINE, Way, Wheel};
    use std::time::{Duration, Instant};

    /// The pieces of three lines, at `hz` frames a second.
    fn notch(hz: f32) -> Vec<f32> {
        let mut way = Way::default();
        way.turn(-3. * LINE);
        let mut out = vec![way.piece(1. / hz)];
        while !way.rests() {
            out.push(way.piece(1. / hz));
            assert!(out.len() < 400, "it comes to rest");
        }
        out
    }

    #[test]
    fn a_notch_sets_off_gently_lands_softly_and_goes_exactly_as_far() {
        for hz in [60., 120., 240.] {
            let p = notch(hz);
            assert!((p.iter().sum::<f32>() + 3. * LINE).abs() < 0.01, "at {hz} Hz: {}", p.iter().sum::<f32>());
            let fastest = p.iter().cloned().fold(0f32, f32::min);
            assert!(p[0].abs() < fastest.abs() * 0.75, "it does not leave at full speed ({} of {fastest})", p[0]);
            assert!(p.last().unwrap().abs() < 1.5 && p.iter().all(|p| *p <= 0.), "nor turn back at the end");
            let ms = p.len() as f32 * 1000. / hz;
            assert!((100. ..350.).contains(&ms), "{ms} ms");
        }
    }

    #[test]
    fn notches_in_a_row_are_one_motion_and_turning_back_answers_at_once() {
        let mut way = Way::default();
        way.turn(-60.);
        for _ in 0..8 {
            way.piece(1. / 120.);
        }
        let before = way.piece(1. / 120.);
        way.turn(-60.);
        let after = way.piece(1. / 120.);
        assert!((after - before).abs() < 4., "no jerk where the next notch comes: {before} then {after}");
        way.turn(60.);
        assert!((way.to - way.gone.at - 60.).abs() < 0.001, "what was left of the way down is dropped");
    }

    #[test]
    fn uneven_callbacks_count_as_even_frames() {
        let mut w = Wheel::default();
        let mut t = Instant::now();
        w.last = Some(t);
        let mut times = Vec::new();
        for us in [8300u64, 7600, 9000, 8100, 8600, 7700, 8900] {
            t += Duration::from_micros(us);
            times.push(w.frame_time(t));
        }
        let (least, most) = times.iter().fold((1f32, 0f32), |(a, b), t| (a.min(*t), b.max(*t)));
        assert!(most - least < 0.0003, "{times:?}");
        t += Duration::from_millis(33);
        assert!(w.frame_time(t) > 0.03, "a frame that was missed counts whole");
    }
}
