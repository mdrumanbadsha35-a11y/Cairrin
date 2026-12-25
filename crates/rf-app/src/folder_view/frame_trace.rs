//! `RUSTYFILES_TRACE_FRAMES=1`: once a folder is on screen the list scrolls by itself, slowly and then fast, then its first folder is
//! opened and left a few times and everything selected and let go, and the log says how long the frames were, and how much of each the
//! interface's thread worked: what is left of the screen's period tells whether a faster screen would be kept up with too. For measuring a change to what is drawn, without a hand on
//! the wheel: the same distance in the same time on every run. Off (the default) it costs one look at a flag a render.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use super::*;

/// Lets the folder load, its first pictures come and the window settle before anything is measured.
const SETTLE: Duration = Duration::from_secs(6);
/// Pixels a second and seconds: reading speed, then a flick of the wheel.
const SCROLLS: [(&str, f32, f32); 2] = [("scroll", 1500., 4.), ("fast scroll", 9000., 3.)];
/// Into the first folder and back, this many times.
const TRIPS: usize = 6;
const TRIP: Duration = Duration::from_millis(600);

/// The sidebar's width this test wants, as bits (0: none).
static SIDE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// The width the sidebar's edge is "dragged" to by this test.
pub(crate) fn traced_side() -> Option<f32> {
    let bits = SIDE.load(Ordering::Relaxed);
    (bits != 0).then(|| f32::from_bits(bits))
}

/// How far the list was past its end on each frame, while the end is measured.
static PULLS: parking_lot::Mutex<Vec<f32>> = parking_lot::Mutex::new(Vec::new());

/// How many frames showed a folder on its way in.
static STEPS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

pub(super) fn note_step(moves: bool) {
    if on() && moves {
        STEPS.fetch_add(1, Ordering::Relaxed);
    }
}

pub(super) fn note_pull(at: f32) {
    if on() && at != 0. {
        PULLS.lock().push(at);
    }
}

fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("RUSTYFILES_TRACE_FRAMES").is_some())
}

/// How long this thread has run on a processor, in milliseconds (not the time it waited, as a clock on the wall would count).
#[cfg(windows)]
fn worked() -> f64 {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThread() -> isize;
        fn QueryThreadCycleTime(thread: isize, cycles: *mut u64) -> i32;
    }
    let cycles = || {
        let mut c = 0u64;
        // SAFETY: the pseudo handle of this thread, and a valid place for the answer.
        unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut c) };
        c
    };
    // (cycles a millisecond, measured once by keeping the thread busy)
    static PER_MS: OnceLock<f64> = OnceLock::new();
    let per_ms = *PER_MS.get_or_init(|| {
        let (from, t) = (cycles(), Instant::now());
        while t.elapsed() < Duration::from_millis(30) {
            std::hint::spin_loop();
        }
        (cycles() - from) as f64 / (t.elapsed().as_secs_f64() * 1000.)
    });
    cycles() as f64 / per_ms
}

#[cfg(not(windows))]
fn worked() -> f64 {
    0.
}

/// The frames of one part, in milliseconds from each to the next: how many, the middle one, the slowest in a hundred, the slowest, and
/// how many came later than one and a half times the middle one (a frame the eye sees missing).
pub(super) fn summary(mut ms: Vec<f32>) -> String {
    if ms.is_empty() {
        return "no frames".into();
    }
    ms.sort_by(f32::total_cmp);
    let at = |q: f32| ms[((ms.len() - 1) as f32 * q) as usize];
    let late = ms.iter().filter(|m| **m > at(0.5) * 1.5).count();
    format!("{} frames, middle {:.1} ms, 95% {:.1}, 99% {:.1}, slowest {:.1}, late {late} ({:.1}%)", ms.len(), at(0.5), at(0.95), at(0.99), at(1.), late as f32 * 100. / ms.len() as f32)
}

/// The work of one part's frames: the middle one, the slowest in a hundred, and how many would not fit a frame of a 240 Hz screen.
fn work_summary(mut ms: Vec<f32>) -> String {
    if ms.is_empty() {
        return "no work".into();
    }
    ms.sort_by(f32::total_cmp);
    let at = |q: f32| ms[((ms.len() - 1) as f32 * q) as usize];
    let over = ms.iter().filter(|m| **m > 1000. / 240.).count();
    format!("work: middle {:.2} ms, 95% {:.2}, 99% {:.2}, most {:.2}, over a 240 Hz frame {over} ({:.1}%)", at(0.5), at(0.95), at(0.99), at(1.), over as f32 * 100. / ms.len() as f32)
}

impl FolderView {
    /// Starts the run once, in the first folder drawn.
    pub(super) fn trace_frames(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        static STARTED: AtomicBool = AtomicBool::new(false);
        if !on() || STARTED.swap(true, Ordering::Relaxed) {
            return;
        }
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(SETTLE).await;
            let _ = this.update(cx, |_, _| worked());
            for (name, speed, secs) in SCROLLS {
                let (tx, rx) = futures::channel::oneshot::channel();
                let _ = this.update_in(cx, |v, window, cx| v.trace_step(speed, Duration::from_secs_f32(secs), Vec::new(), Vec::new(), Instant::now(), (Instant::now(), worked()), tx, window, cx));
                let (ms, work) = rx.await.unwrap_or_default();
                log::warn!("frames, {name}: {}; {}", summary(ms), work_summary(work));
                cx.background_executor().timer(Duration::from_secs(1)).await;
            }
            // (the wheel turned slowly, a notch at a time, as a hand does it)
            let (mut all, mut busy) = (Vec::new(), Vec::new());
            for _ in 0..TRIPS * 2 {
                let (tx, rx) = futures::channel::oneshot::channel();
                let _ = this.update_in(cx, |v, window, cx| {
                    let position = v.content_origin + point(v.content_width / 2., v.content_height / 2.);
                    window.on_next_frame(move |window, cx| {
                        let notch = ScrollEvent { position, delta: ScrollDelta::Lines(point(0., -3.)), modifiers: Modifiers::default(), touch_phase: TouchPhase::Moved, source: ScrollSource::Pointer };
                        window.dispatch_event(PlatformInput::Scroll(notch), cx);
                    });
                    v.trace_step(0., TRIP / 3, Vec::new(), Vec::new(), Instant::now(), (Instant::now(), worked()), tx, window, cx)
                });
                let (ms, work) = rx.await.unwrap_or_default();
                all.extend(ms);
                busy.extend(work);
            }
            let at = this.update(cx, |v, _| f32::from(v.scroll.0.borrow().base_handle.offset().y)).unwrap_or_default();
            log::warn!("frames, wheel: {}; {}; the list is at {at:.0}", summary(all), work_summary(busy));
            let (mut all, mut busy) = (Vec::new(), Vec::new());
            let _ = this.update(cx, |v, cx| {
                v.scroll.0.borrow().base_handle.set_offset(Point::default());
                cx.notify();
            });
            STEPS.store(0, Ordering::Relaxed);
            for i in 0..TRIPS * 2 {
                // (the cursor goes to the folder first, as a click or the arrows bring it there)
                if i % 2 == 0 {
                    let _ = this.update(cx, |v, cx| {
                        v.cursor = (0..v.visible.len()).find(|&vi| v.entries[v.visible[vi] as usize].is_dir());
                        cx.notify();
                    });
                    cx.background_executor().timer(Duration::from_millis(100)).await;
                }
                let (tx, rx) = futures::channel::oneshot::channel();
                let _ = this.update_in(cx, |v, window, cx| {
                    if i % 2 == 0 {
                        let first = (0..v.visible.len()).find(|&vi| v.entries[v.visible[vi] as usize].is_dir()).and_then(|vi| v.path_of(v.visible[vi]));
                        if let Some(dir) = first {
                            v.navigate(Location::Path(dir), cx);
                        }
                    } else {
                        v.back(cx);
                    }
                    v.trace_step(0., TRIP, Vec::new(), Vec::new(), Instant::now(), (Instant::now(), worked()), tx, window, cx)
                });
                let (ms, work) = rx.await.unwrap_or_default();
                all.extend(ms);
                busy.extend(work);
            }
            let slides = STEPS.load(Ordering::Relaxed);
            log::warn!("frames, opening folders: {}; {}; {slides} frames of sliding", summary(all), work_summary(busy));
            // (the command bar's buttons and the status bar come and go with a selection)
            let (mut all, mut busy) = (Vec::new(), Vec::new());
            for i in 0..TRIPS * 2 {
                let (tx, rx) = futures::channel::oneshot::channel();
                let _ = this.update_in(cx, |v, window, cx| {
                    if i % 2 == 0 { v.select_all_items(cx) } else { v.select_no_items(cx) }
                    v.trace_step(0., TRIP / 2, Vec::new(), Vec::new(), Instant::now(), (Instant::now(), worked()), tx, window, cx)
                });
                let (ms, work) = rx.await.unwrap_or_default();
                all.extend(ms);
                busy.extend(work);
            }
            log::warn!("frames, selecting: {}; {}", summary(all), work_summary(busy));
            // (four notches at the end of the list)
            let (tx, rx) = futures::channel::oneshot::channel();
            let _ = this.update_in(cx, |v, window, cx| {
                let handle = v.scroll.0.borrow().base_handle.clone();
                handle.set_offset(point(px(0.), -handle.max_offset().y));
                v.trace_step(0., Duration::from_millis(1700), Vec::new(), Vec::new(), Instant::now(), (Instant::now(), worked()), tx, window, cx)
            });
            for _ in 0..4 {
                cx.background_executor().timer(Duration::from_millis(120)).await;
                let _ = this.update_in(cx, |v, window, _| {
                    let position = v.content_origin + point(v.content_width / 2., v.content_height / 2.);
                    window.on_next_frame(move |window, cx| {
                        let notch = ScrollEvent { position, delta: ScrollDelta::Lines(point(0., -3.)), modifiers: Modifiers::default(), touch_phase: TouchPhase::Moved, source: ScrollSource::Pointer };
                        window.dispatch_event(PlatformInput::Scroll(notch), cx);
                    });
                });
            }
            let (ms, work) = rx.await.unwrap_or_default();
            let at = std::mem::take(&mut *PULLS.lock());
            let far = at.iter().cloned().fold(0f32, f32::max);
            let jerk = at.windows(3).map(|w| (w[2] - 2. * w[1] + w[0]).abs()).fold(0f32, f32::max);
            log::warn!("frames, end: {}; {}; {far:.0} px past it, {} frames, uneven by {jerk:.2} px at most", summary(ms), work_summary(work), at.len());
            // (the sidebar's edge drawn out and in, a third of a second each way)
            let (tx, rx) = futures::channel::oneshot::channel();
            let _ = this.update_in(cx, |v, window, cx| v.trace_step(-1., Duration::from_secs(4), Vec::new(), Vec::new(), Instant::now(), (Instant::now(), worked()), tx, window, cx));
            let (ms, work) = rx.await.unwrap_or_default();
            SIDE.store(0, Ordering::Relaxed);
            log::warn!("frames, sidebar: {}; {}", summary(ms), work_summary(work));
            log::warn!("frames: done");
        })
        .detach();
    }

    /// One frame: notes how long the last one was and moves the list on (`speed` pixels a second, back at the end).
    #[allow(clippy::too_many_arguments)]
    fn trace_step(&mut self, speed: f32, left: Duration, mut ms: Vec<f32>, mut work: Vec<f32>, began: Instant, last: (Instant, f64), tx: futures::channel::oneshot::Sender<(Vec<f32>, Vec<f32>)>, window: &mut Window, cx: &mut Context<Self>) {
        cx.on_next_frame(window, move |v, window, cx| {
            let now = Instant::now();
            let (dt, busy) = (now.duration_since(last.0), worked());
            ms.push(dt.as_secs_f32() * 1000.);
            work.push((busy - last.1) as f32);
            if began.elapsed() >= left {
                // (the first one is the wait for the first frame, not a frame)
                ms.remove(0);
                work.remove(0);
                let _ = tx.send((ms, work));
                return;
            }
            if speed < 0. {
                let turn = began.elapsed().as_secs_f32() * 3. * std::f32::consts::PI;
                SIDE.store((56. + 92. * (1. - turn.cos())).to_bits(), Ordering::Relaxed);
                window.refresh();
            }
            if speed > 0. {
                let handle = v.scroll.0.borrow().base_handle.clone();
                let (off, max) = (handle.offset(), handle.max_offset());
                let y = f32::from(off.y) - speed * dt.as_secs_f32().clamp(0.001, 0.05);
                handle.set_offset(point(off.x, px(if -y > f32::from(max.y) { 0. } else { y })));
                cx.notify();
            }
            v.trace_step(speed, left, ms, work, began, (now, busy), tx, window, cx);
        });
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_frame_that_took_two_turns_of_the_screen_is_late() {
        let mut ms = vec![8.3; 98];
        ms.extend([16.7, 41.]);
        let s = super::summary(ms);
        assert!(s.starts_with("100 frames, middle 8.3 ms") && s.contains("slowest 41.0") && s.contains("late 2 (2.0%)"), "{s}");
        assert_eq!(super::summary(Vec::new()), "no frames");
    }
}
