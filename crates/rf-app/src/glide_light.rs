//! One light under the pointer for a whole list, as Skerrin has it: it glides from a row to its neighbour instead of each row lighting
//! up on its own, grows out of the first row it comes to, and fades where the pointer leaves the list.
//!
//! A list has a [`Light`], drawn by [`light`], and each row that lights up has a [`spot`] in it. The light is the list's first child, to
//! lie under the rows, or its last one, to shine on top of solid cards. The rows tell where they are as they are laid out, and the light is painted after that, so it always knows this
//! frame's places. Nothing is drawn, and no frame asked for, while it rests.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::*;

/// Quick to come (it answers the hand), slower to go.
const IN: Duration = Duration::from_millis(90);
const OUT: Duration = Duration::from_millis(200);
/// How stiff the spring is (radians a second) and how damped (1: it never swings past). A row's way takes about an eighth of a second.
const OMEGA: f32 = 38.;
const DAMPING: f32 = 0.94;
/// The size the light starts at, next to its row's.
const FROM: f32 = 0.84;
/// Rows whose middles are farther apart than this (or than their own length and a gap) are not neighbours: the light would fly across
/// the list.
const NEAR: f32 = 160.;
/// Files: a list one runs down quickly, where the light must be with the pointer and not behind it.
const QUICK: f32 = 1.9;
/// A frame that took longer counts as this long: after a stall the motion goes on, it does not jump.
const MAX_DT: f32 = 0.05;

/// A number on its way to another. It keeps its speed when it is sent somewhere else in the middle of a move.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spring {
    pub at: f32,
    speed: f32,
}

impl Spring {
    pub fn resting(at: f32) -> Spring {
        Spring { at, speed: 0. }
    }

    /// Something carries it at `speed` (a second): it goes at least as fast that way.
    pub fn carry(&mut self, speed: f32) {
        self.speed = if speed > 0. { self.speed.max(speed) } else { self.speed.min(speed) };
    }

    /// `dt` seconds on towards `to`; true while it is not there yet.
    pub fn step(&mut self, to: f32, dt: f32) -> bool {
        self.step_with(to, dt, OMEGA, DAMPING)
    }

    pub fn step_with(&mut self, to: f32, dt: f32, omega: f32, damping: f32) -> bool {
        let steps = (dt / 0.002).ceil().max(1.);
        let h = dt / steps;
        for _ in 0..steps as u32 {
            self.speed += (omega * omega * (to - self.at) - 2. * damping * omega * self.speed) * h;
            self.at += self.speed * h;
        }
        if (to - self.at).abs() < 0.1 && self.speed.abs() < 4. {
            *self = Spring::resting(to);
        }
        self.at != to
    }
}

/// How far in something is (0 to 1), `dt` seconds later.
pub fn fade(level: f32, on: bool, dt: f32, (come, go): (Duration, Duration)) -> f32 {
    let step = if on { dt / come.as_secs_f32() } else { -dt / go.as_secs_f32() };
    (level + step).clamp(0., 1.)
}

/// Whether the light may glide from `a` to `b`: rows of about one size, in one line, near each other.
fn near(a: Bounds<Pixels>, b: Bounds<Pixels>) -> bool {
    let (ca, cb) = (a.center(), b.center());
    let (dx, dy) = (f32::from(ca.x - cb.x).abs(), f32::from(ca.y - cb.y).abs());
    let alike = |a: Pixels, b: Pixels| f32::from(a.min(b)) >= 0.6 * f32::from(a.max(b));
    let length = f32::from(if dx > dy { a.size.width } else { a.size.height });
    dx.min(dy) <= 6. && alike(a.size.width, b.size.width) && alike(a.size.height, b.size.height) && dx.hypot(dy) <= NEAR.max(length * 1.2)
}

struct Spot {
    key: ElementId,
    /// What is seen of the row (a row half scrolled away is lit where it shows).
    bounds: Bounds<Pixels>,
    radius: Pixels,
    hitbox: Hitbox,
}

/// The light of one list.
#[derive(Default)]
pub struct Light {
    spots: Vec<Spot>,
    /// Painted with these places already: the next row that tells its place begins a new list of them.
    used: bool,
    motion: Motion,
}

pub type SharedLight = Rc<RefCell<Light>>;

/// A light for a list of files (see [`QUICK`]).
pub fn quick() -> SharedLight {
    Rc::new(RefCell::new(Light { motion: Motion { pace: QUICK, ..Default::default() }, ..Default::default() }))
}

/// Where the light is and where it goes.
struct Motion {
    /// How much faster than usual it goes.
    pace: f32,
    /// The row it is on, and where that row was when last looked at.
    on: Option<(ElementId, Bounds<Pixels>)>,
    lit: bool,
    /// Left, top, width, height.
    rect: [Spring; 4],
    radius: Pixels,
    level: f32,
    /// The last frame's time while it moves, `None` at rest.
    last: Option<Instant>,
}

impl Default for Motion {
    fn default() -> Self {
        Motion { pace: 1., on: None, lit: false, rect: Default::default(), radius: px(0.), level: 0., last: None }
    }
}

fn sides(b: Bounds<Pixels>) -> [f32; 4] {
    [b.origin.x.into(), b.origin.y.into(), b.size.width.into(), b.size.height.into()]
}

impl Motion {
    /// One frame. `under`: the row under the pointer. `before`: where the row the light was on is now (`None`: gone). True while there
    /// is more to come.
    fn frame(&mut self, now: Instant, under: Option<(ElementId, Bounds<Pixels>, Pixels)>, before: Option<Bounds<Pixels>>, still: bool) -> bool {
        self.lit = under.is_some();
        if let Some((key, row, radius)) = under {
            let same = self.on.as_ref().is_some_and(|(k, _)| *k == key);
            let was = self.on.as_ref().map(|(_, b)| *b);
            if same && self.level > 0. {
                // (the list scrolled, or was laid out anew, under the light: it goes along at once)
                if let Some(was) = was.filter(|w| *w != row) {
                    for ((s, a), b) in self.rect.iter_mut().zip(sides(was)).zip(sides(row)) {
                        s.at += b - a;
                    }
                }
            } else if self.level > 0. && was.is_some_and(|w| near(w, row) && before == Some(w)) {
                // it glides there: the springs below have a new end
            } else {
                // it comes out of the row's middle
                let [x, y, w, h] = sides(row);
                let (fw, fh) = (w * FROM, h * FROM);
                self.rect = [x + (w - fw) / 2., y + (h - fh) / 2., fw, fh].map(Spring::resting);
                self.level = 0.;
            }
            self.on = Some((key, row));
            self.radius = radius;
        }
        let Some((_, row)) = self.on else { return false };
        let dt = self.last.map_or(0., |t| now.saturating_duration_since(t).as_secs_f32().min(MAX_DT) * self.pace);
        if still {
            self.rect = sides(row).map(Spring::resting);
            self.level = if self.lit { 1. } else { 0. };
        } else {
            self.level = fade(self.level, self.lit, dt, (IN, OUT));
        }
        let mut moving = self.level != if self.lit { 1. } else { 0. };
        if self.lit {
            for (s, to) in self.rect.iter_mut().zip(sides(row)) {
                moving |= s.step(to, dt);
            }
        }
        if !self.lit && self.level == 0. {
            self.on = None;
        }
        self.last = moving.then_some(now);
        moving
    }
}

/// Draws the list's light: the first child of the list's box.
pub fn light(light: &SharedLight, color: Hsla) -> LightElement {
    LightElement { light: light.clone(), color }
}

/// A place the light goes to: a child of the row `key` names, which is `.relative()`.
pub fn spot(light: &SharedLight, key: ElementId, radius: Pixels) -> SpotElement {
    SpotElement { light: light.clone(), key, radius }
}

pub struct LightElement {
    light: SharedLight,
    color: Hsla,
}

pub struct SpotElement {
    light: SharedLight,
    key: ElementId,
    radius: Pixels,
}

fn absolute_fill() -> Style {
    Style { position: Position::Absolute, inset: Edges::all(px(0.).into()), ..Default::default() }
}

impl Element for LightElement {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, ()) {
        (window.request_layout(absolute_fill(), [], cx), ())
    }

    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, _: &mut (), _: &mut Window, _: &mut App) {
    }

    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, _: &mut (), _: &mut (), window: &mut Window, cx: &mut App) {
        let still = cx.reduce_motion() || !crate::settings::animations();
        let mut l = self.light.borrow_mut();
        let Light { spots, used, motion } = &mut *l;
        // (no row has told its place since: there are none)
        if std::mem::replace(used, true) {
            spots.clear();
        }
        let under = spots.iter().rev().find(|s| s.hitbox.is_hovered(window));
        let key = under.map(|s| s.key.clone());
        let before = motion.on.as_ref().and_then(|(k, _)| spots.iter().find(|s| s.key == *k)).map(|s| s.bounds);
        let more = motion.frame(Instant::now(), under.map(|s| (s.key.clone(), s.bounds, s.radius)), before, still);
        if motion.level > 0. {
            let [x, y, w, h] = motion.rect.map(|s| px(s.at));
            window.paint_quad(fill(Bounds::new(point(x, y), size(w.max(px(0.)), h.max(px(0.)))), self.color.opacity(motion.level)).corner_radii(motion.radius));
        }
        drop(l);
        if more {
            window.request_animation_frame();
        }
        let (light, view) = (self.light.clone(), window.current_view());
        window.on_mouse_event(move |_: &MouseMoveEvent, phase, window, cx| {
            if phase == DispatchPhase::Capture {
                let l = light.borrow();
                let now = l.spots.iter().rev().find(|s| s.hitbox.is_hovered(window)).map(|s| &s.key);
                if now != key.as_ref() {
                    cx.notify(view);
                }
            }
        });
    }
}

impl Element for SpotElement {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, ()) {
        (window.request_layout(absolute_fill(), [], cx), ())
    }

    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, bounds: Bounds<Pixels>, _: &mut (), window: &mut Window, _: &mut App) {
        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        let seen = bounds.intersect(&window.content_mask().bounds);
        let mut l = self.light.borrow_mut();
        if std::mem::take(&mut l.used) {
            l.spots.clear();
        }
        l.spots.push(Spot { key: self.key.clone(), bounds: seen, radius: self.radius, hitbox });
    }

    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, _: &mut (), _: &mut (), _: &mut Window, _: &mut App) {}
}

/// Something in a row that shows only while the pointer is on the row, and comes and goes softly: how far in it is, for each row where
/// it is not all gone.
#[derive(Default)]
pub struct RowFade {
    over: Option<usize>,
    rows: std::collections::HashMap<usize, (f32, Instant)>,
}

/// (a little later than the light: running down a list it does not flash up in every row)
const LINK_IN: Duration = Duration::from_millis(180);
const LINK_OUT: Duration = Duration::from_millis(140);

impl RowFade {
    /// The pointer came to row `ix`, or left it.
    pub fn hover(&mut self, ix: usize, on: bool) {
        if on {
            self.over = Some(ix);
            self.rows.entry(ix).or_insert((0., Instant::now())).1 = Instant::now();
        } else {
            // (the next row may have been entered first)
            self.over = self.over.filter(|over| *over != ix);
            // (nothing was shown in it: a file's row, or one only passed over)
            self.rows.retain(|row, (level, _)| *row != ix || *level > 0.);
        }
    }

    /// One frame of row `ix`: how far in it is (eased), and whether there is more to come.
    pub fn frame(&mut self, ix: usize, now: Instant, still: bool) -> (f32, bool) {
        let on = self.over == Some(ix);
        let to = if on { 1. } else { 0. };
        let Some((level, last)) = self.rows.get_mut(&ix) else { return (0., false) };
        *level = if still { to } else { fade(*level, on, now.saturating_duration_since(*last).as_secs_f32().min(MAX_DT), (LINK_IN, LINK_OUT)) };
        *last = now;
        let level = *level;
        if !on && level == 0. {
            self.rows.remove(&ix);
        }
        // (slow at both ends)
        (level * level * (3. - 2. * level), level != to)
    }
}

/// The name beside the row under the pointer: it travels with the light, from one row's height to the next.
pub struct Name {
    pub key: ElementId,
    pub text: SharedString,
    /// The row, in the window.
    pub row: Bounds<Pixels>,
    leaving: bool,
    y: Spring,
    level: f32,
    last: Instant,
}

const NAME_IN: Duration = Duration::from_millis(150);
const NAME_OUT: Duration = Duration::from_millis(110);

impl Name {
    /// The pointer came to a row: a new name, or the one on screen (`shown`) goes there.
    pub fn arrive(shown: Option<Name>, key: ElementId, text: SharedString, row: Bounds<Pixels>) -> Name {
        let to = f32::from(row.center().y);
        let (y, level) = match shown {
            Some(n) if (n.y.at - to).abs() <= NEAR => (n.y, n.level),
            Some(n) => (Spring::resting(to), n.level),
            None => (Spring::resting(to), 0.),
        };
        Name { key, text, row, leaving: false, y, level, last: Instant::now() }
    }

    pub fn leave(&mut self) {
        (self.leaving, self.last) = (true, Instant::now());
    }

    /// One frame: true while there is more to come.
    pub fn frame(&mut self, now: Instant, still: bool) -> bool {
        let to = f32::from(self.row.center().y);
        if still {
            (self.y, self.level) = (Spring::resting(to), if self.leaving { 0. } else { 1. });
            return false;
        }
        let dt = now.saturating_duration_since(self.last).as_secs_f32().min(MAX_DT);
        self.last = now;
        self.level = fade(self.level, !self.leaving, dt, (NAME_IN, NAME_OUT));
        let moving = self.y.step(to, dt);
        moving && !self.leaving || self.level != if self.leaving { 0. } else { 1. }
    }

    pub fn gone(&self) -> bool {
        self.leaving && self.level == 0.
    }

    /// Its middle's height in the window, and how far in it is (eased: quick at first).
    pub fn place(&self) -> (Pixels, f32) {
        (px(self.y.at), 1. - (1. - self.level).powi(3))
    }
}

#[cfg(test)]
mod tests {
    use super::{FROM, Motion, Name, Spring, near};
    use gpui::{Bounds, ElementId, Pixels, point, px, size};
    use std::time::{Duration, Instant};

    fn row(y: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(8.), px(y)), size(px(40.), px(36.)))
    }
    fn key(n: usize) -> ElementId {
        ("row", n).into()
    }
    /// Runs until it rests; how long that took.
    fn settle(m: &mut Motion, t: &mut Instant, under: Option<(usize, f32)>, before: Option<f32>) -> Duration {
        let from = *t;
        while m.frame(*t, under.map(|(n, y)| (key(n), row(y), px(4.))), before.map(row), false) {
            *t += Duration::from_micros(8333);
            assert!(*t - from < Duration::from_secs(1), "it comes to rest");
        }
        *t - from
    }

    #[test]
    fn a_spring_arrives_the_same_at_any_frame_rate() {
        let run = |hz: f32| {
            let mut s = Spring::resting(0.);
            for _ in 0..(0.06 * hz) as u32 {
                s.step(100., 1. / hz);
            }
            s.at
        };
        assert!((run(120.) - run(240.)).abs() < 3., "{} {}", run(120.), run(240.));
        let mut s = Spring::resting(0.);
        let mut most = 0f32;
        while s.step(100., 1. / 120.) {
            most = most.max(s.at);
        }
        assert!(s.at == 100. && most < 101., "hardly past its end: {most}");
    }

    #[test]
    fn the_light_grows_glides_to_a_neighbour_and_fades() {
        let (mut m, mut t) = (Motion::default(), Instant::now());
        assert!(!m.frame(t, None, None, false) && m.level == 0., "nothing under the pointer, nothing to draw");
        assert!(m.frame(t, Some((key(0), row(100.), px(4.))), None, false));
        assert!((m.rect[2].at - 40. * FROM).abs() < 0.01, "it starts smaller than the row");
        let took = settle(&mut m, &mut t, Some((0, 100.)), Some(100.));
        assert!(m.level == 1. && m.rect[1].at == 100. && took < Duration::from_millis(400), "{took:?}");
        // the next row: on its way it is between the two, and never dark
        m.frame(t, Some((key(1), row(140.), px(4.))), Some(row(100.)), false);
        t += Duration::from_millis(25);
        m.frame(t, Some((key(1), row(140.), px(4.))), Some(row(140.)), false);
        assert!(m.rect[1].at > 100. && m.rect[1].at < 140. && m.level == 1.);
        settle(&mut m, &mut t, Some((1, 140.)), Some(140.));
        settle(&mut m, &mut t, None, Some(140.));
        assert!(m.level == 0. && m.on.is_none());
    }

    #[test]
    fn it_goes_along_with_a_scrolled_row_and_does_not_fly_across_the_list() {
        let (mut m, mut t) = (Motion::default(), Instant::now());
        settle(&mut m, &mut t, Some((0, 100.)), None);
        m.frame(t, Some((key(0), row(80.), px(4.))), Some(row(80.)), false);
        assert_eq!(m.rect[1].at, 80., "the same row, scrolled: at once");
        // another row came under a pointer that did not move: the light does not chase it
        m.frame(t, Some((key(1), row(84.), px(4.))), Some(row(44.)), false);
        assert!(m.rect[1].at > 84. && m.level == 0., "it opens anew there");
        assert!(near(row(100.), row(140.)) && !near(row(100.), row(400.)));
        assert!(!near(row(100.), Bounds::new(point(px(8.), px(140.)), size(px(200.), px(36.)))), "another size");
    }

    #[test]
    fn wide_cards_are_neighbours_and_files_are_quicker() {
        let card = |x: f32| Bounds::new(point(px(x), px(90.)), size(px(230.), px(104.)));
        assert!(near(card(0.), card(245.)) && !near(card(0.), card(490.)));
        let time = |pace: f32| {
            let (mut m, mut t) = (Motion { pace, ..Default::default() }, Instant::now());
            settle(&mut m, &mut t, Some((0, 100.)), None);
            settle(&mut m, &mut t, Some((1, 132.)), Some(100.))
        };
        assert!(time(super::QUICK) < time(1.).mul_f32(0.7));
    }

    #[test]
    fn what_a_row_shows_comes_and_goes_with_the_pointer() {
        let mut f = super::RowFade::default();
        let mut t = Instant::now();
        assert_eq!(f.frame(3, t, false), (0., false), "no frames for a row the pointer is not on");
        f.hover(3, true);
        let mut seen = Vec::new();
        loop {
            t += Duration::from_millis(8);
            let (level, more) = f.frame(3, t, false);
            seen.push(level);
            if !more {
                break;
            }
        }
        assert!(seen[0] < 0.05 && seen.last() == Some(&1.) && seen.windows(2).all(|w| w[1] >= w[0]), "{seen:?}");
        // the next row is entered before this one is left
        f.hover(4, true);
        f.hover(3, false);
        t += Duration::from_millis(40);
        let (level, more) = f.frame(3, t, false);
        assert!(level > 0. && level < 1. && more, "it fades, it does not vanish");
        assert!(f.frame(4, t, false).0 > 0.);
        assert_eq!(f.frame(4, t, true), (1., false), "at once without animations");
        assert_eq!(f.frame(3, t, true), (0., false));
        assert!(!f.rows.contains_key(&3));
    }

    #[test]
    fn the_name_travels_and_goes() {
        let mut t = Instant::now();
        let mut run = |n: &mut Name| while { t += Duration::from_millis(8); n.frame(t, false) } {};
        let mut n = Name::arrive(None, key(0), "Desktop".into(), row(100.));
        assert_eq!(n.place(), (px(118.), 0.));
        run(&mut n);
        assert_eq!(n.place(), (px(118.), 1.));
        let mut n = Name::arrive(Some(n), key(1), "Downloads".into(), row(140.));
        assert_eq!(n.place(), (px(118.), 1.), "it sets off from where the last one stood");
        run(&mut n);
        assert_eq!(n.place().0, px(158.));
        n.leave();
        run(&mut n);
        assert!(n.gone());
    }
}
