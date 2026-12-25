//! The path in the address bar and the name on the tab go with the files when a folder is opened or left: what is new comes in from the
//! side the files come from, what is gone leaves by the other. Only what changed moves: in the path the folders above stay still.

use std::time::Instant;

use gpui::{EntityId, Pixels, px};
use rf_core::Location;

use crate::nav_anim::{self, NavTransition};

/// How far a word comes from and goes to.
const REACH: f32 = 30.;

/// Off its place by this much, and how visible.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shift {
    pub x: Pixels,
    pub y: Pixels,
    pub opacity: f32,
}

/// The words of a path (one, for a tab's name) as they are and as they were before the last folder was opened or left.
pub struct Words {
    /// The tab they are of, and the folder it shows.
    of: (EntityId, Location),
    now: Vec<String>,
    was: Vec<String>,
    way: Option<(NavTransition, Instant)>,
}

/// How many words from the first on are the same.
fn common(a: &[String], b: &[String]) -> usize {
    a.iter().zip(b).take_while(|(a, b)| a == b).count()
}

impl Words {
    pub fn new(tab: EntityId, at: &Location, now: Vec<String>) -> Words {
        Words { of: (tab, at.clone()), now, was: Vec::new(), way: None }
    }

    /// The words as they are on this frame. They set off when the same tab shows another folder; `way`: the way its files went.
    /// (Another tab, or the same folder under a name just read: they are simply there.)
    pub fn follow(&mut self, tab: EntityId, at: &Location, now: Vec<String>, way: Option<NavTransition>, frame: Instant) {
        if self.of.0 != tab {
            *self = Words::new(tab, at, now);
            return;
        }
        if self.of.1 != *at {
            self.of.1 = at.clone();
            self.was = std::mem::replace(&mut self.now, now);
            self.way = way.filter(|_| self.was != self.now).map(|way| (way, frame));
        } else if self.now != now {
            self.now = now;
        }
        if self.way.is_some_and(|(way, began)| frame.saturating_duration_since(began).as_millis() as u64 >= way.duration_ms()) {
            self.way = None;
        }
    }

    pub fn moves(&self) -> bool {
        self.way.is_some()
    }

    fn part(&self, frame: Instant) -> Option<(NavTransition, f32)> {
        let (way, began) = self.way?;
        Some((way, (frame.saturating_duration_since(began).as_secs_f32() * 1000. / way.duration_ms() as f32).min(1.)))
    }

    /// Where word `ix` is on its way in; `None`: in its place (as it was before, or arrived).
    pub fn comes(&self, ix: usize, frame: Instant) -> Option<Shift> {
        let (way, t) = self.part(frame).filter(|_| ix >= common(&self.was, &self.now))?;
        let f = nav_anim::frame(way, t);
        let part = REACH / if way.is_horizontal() { nav_anim::SLIDE_X_PX } else { nav_anim::SLIDE_Y_PX };
        // (up and down there is only the bar's height)
        let part = if way.is_horizontal() { part } else { part * 0.3 };
        Some(Shift { x: px(f.dx * part), y: px(f.dy * part), opacity: f.opacity })
    }

    /// The words that are gone, on their way out.
    pub fn goes(&self, frame: Instant) -> Option<(&[String], Shift)> {
        let (way, t) = self.part(frame).filter(|(way, _)| way.is_horizontal())?;
        let gone = &self.was[common(&self.was, &self.now)..];
        // (gone before the others are quite there)
        let opacity = 1. - t / 0.5;
        if gone.is_empty() || opacity <= 0. {
            return None;
        }
        let far = REACH * nav_anim::ease(t);
        Some((gone, Shift { x: px(if way == NavTransition::RightToLeft { -far } else { far }), y: px(0.), opacity }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::Duration;

    fn words(w: &[&str]) -> Vec<String> {
        w.iter().map(|w| w.to_string()).collect()
    }

    #[test]
    fn only_what_changed_moves_and_the_way_the_files_go() {
        let (tab, other) = (EntityId::from(1u64), EntityId::from(2u64));
        let at = |p: &str| Location::Path(PathBuf::from(p));
        let t = Instant::now();
        let mut w = Words::new(tab, &at(r"C:\"), words(&["C:"]));
        assert!(!w.moves() && w.comes(0, t).is_none());
        // into a folder: its name comes from the right, "C:" stays
        w.follow(tab, &at(r"C:\backup"), words(&["C:", "backup"]), Some(NavTransition::RightToLeft), t);
        assert!(w.moves() && w.comes(0, t).is_none() && w.goes(t).is_none());
        let first = w.comes(1, t).unwrap();
        assert!(first.x == px(REACH) && first.opacity == 0.);
        let mid = t + Duration::from_millis(80);
        assert!(w.comes(1, mid).unwrap().x < px(REACH) && w.comes(1, mid).unwrap().opacity > 0.4);
        // it arrives, and rests
        let done = t + Duration::from_millis(NavTransition::RightToLeft.duration_ms());
        w.follow(tab, &at(r"C:\backup"), words(&["C:", "backup"]), Some(NavTransition::RightToLeft), done);
        assert!(!w.moves() && w.comes(1, done).is_none());
        // and out: the name leaves to the right
        w.follow(tab, &at(r"C:\"), words(&["C:"]), Some(NavTransition::LeftToRight), done);
        let (gone, shift) = w.goes(done + Duration::from_millis(60)).unwrap();
        assert!(gone == words(&["backup"]) && shift.x > px(0.) && shift.opacity < 1.);
        assert!(w.goes(done + Duration::from_millis(200)).is_none());
        // a tab's one name: the old one goes left as the new one comes from the right
        let mut name = Words::new(tab, &at(r"C:\"), words(&["OS (C:)"]));
        name.follow(tab, &at(r"C:\backup"), words(&["backup"]), Some(NavTransition::RightToLeft), t);
        assert!(name.comes(0, mid).unwrap().x > px(0.) && name.goes(mid).unwrap().1.x < px(0.));
        // another tab, a name read later, no animations: at once
        name.follow(other, &at(r"D:\"), words(&["D:"]), Some(NavTransition::RightToLeft), mid);
        assert!(!name.moves());
        name.follow(other, &at(r"D:\"), words(&["Data (D:)"]), Some(NavTransition::RightToLeft), mid);
        assert!(!name.moves());
        name.follow(other, &at(r"D:\a"), words(&["a"]), None, mid);
        assert!(!name.moves() && name.comes(0, mid).is_none() && name.goes(mid).is_none());
    }
}
