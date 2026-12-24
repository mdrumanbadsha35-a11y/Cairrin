//! Popups keep their plain panel until they close. This module owns the native attachments.

use std::time::Instant;

use gpui::{Context, Task, Window, WindowBackgroundAppearance};
use rf_ui::glass::{Phase as PopupPhase, poll_every};
use rf_win::glass::GlassState;

/// The glass behind one popup window (menu level, dropdown list, flyout). Lives in the popup's view: dropping it, or [`release`],
/// takes the glass off the window.
///
/// [`release`]: PopupGlass::release
pub struct PopupGlass {
    hwnd: isize,
    phase: PopupPhase,
    started: Instant,
}

impl PopupGlass {
    /// Marks the window as a liquid popup (its controls take the liquid look), asks for the system's small round corners and attaches
    /// the glass. A window that cannot get glass is not an error: [`fallback`](Self::fallback) stays true.
    pub fn start(hwnd: isize, dark: bool) -> PopupGlass {
        Self::start_with(hwnd, dark, false)
    }

    /// [`start`](Self::start) for a large panel (the dock's Start and control centre): the system's ordinary round corners (8 px at
    /// 100 %, what Windows' own Start has) instead of the small ones a menu gets.
    pub fn start_panel(hwnd: isize, dark: bool) -> PopupGlass {
        Self::start_with(hwnd, dark, true)
    }

    fn start_with(hwnd: isize, dark: bool, round: bool) -> PopupGlass {
        Self::start_with_options(hwnd, dark, round, None)
    }

    fn start_with_options(hwnd: isize, dark: bool, round: bool, shaped: Option<rf_win::glass::GlassOptions>) -> PopupGlass {
        let mut g = PopupGlass { hwnd, phase: PopupPhase::Failed, started: Instant::now() };
        // (respect `RUSTYFILES_NO_BACKDROP` without tying HyperGlass to Windows 11's `DWMWA_SYSTEMBACKDROP_TYPE`, see `dock/backdrop.rs`)
        if hwnd == 0 || !crate::settings::glass_available() {
            return g;
        }
        crate::glass::set_liquid_popup(hwnd, true);
        if shaped.is_some() {
            // (the window cuts its own corners)
        } else if round {
            rf_win::window::set_round_corners(hwnd);
        } else {
            rf_win::window::set_small_corners(hwnd);
        }
        let attached = match shaped {
            Some(opts) => rf_win::glass::attach_with(hwnd, opts),
            None => rf_win::glass::attach(hwnd, dark),
        };
        if attached {
            g.phase = PopupPhase::Starting;
        } else {
            let why = match rf_win::glass::state(hwnd) {
                GlassState::Failed(why) => why,
                _ => "the glass engine did not accept the window".into(),
            };
            log::warn!("popup glass: {why}");
            crate::glass::note_failure(&why);
            rf_win::glass::detach(hwnd); // clears the failed entry
        }
        g
    }

    /// True while the popup has to paint its plain fill (the glass failed or never was, or has been starting for too long).
    pub fn fallback(&self) -> bool {
        self.phase.fallback()
    }

    pub fn done(&self) -> bool {
        self.phase == PopupPhase::Failed
    }

    fn tick(&mut self) -> bool {
        if self.done() {
            return false;
        }
        let report = match rf_win::glass::state(self.hwnd) {
            GlassState::Running => PopupPhase::Running,
            GlassState::Starting => PopupPhase::Starting,
            GlassState::Failed(why) => {
                log::warn!("popup glass: {why}");
                crate::glass::note_failure(&why);
                PopupPhase::Failed
            }
            GlassState::Off => {
                log::warn!("popup glass: the engine no longer holds this window");
                PopupPhase::Failed
            }
        };
        if report == PopupPhase::Failed {
            rf_win::glass::detach(self.hwnd);
        }
        self.phase.observe(report, self.started.elapsed())
    }

    /// Takes the glass off the window and the liquid mark with it. Safe to call twice, and without glass.
    pub fn release(&mut self) {
        if !self.done() {
            rf_win::glass::detach(self.hwnd);
            self.phase = PopupPhase::Failed;
        }
        if self.hwnd != 0 {
            crate::glass::set_liquid_popup(self.hwnd, false);
            self.hwnd = 0;
        }
    }
}

impl Drop for PopupGlass {
    fn drop(&mut self) {
        self.release();
    }
}

/// The glass behind a whole window of ours that is not the main window and not a popup (Properties, HyperDownload). It follows what
/// the main window does (`Workspace::start_glass`): the window opens on its own material (Mica), the glass is attached, and only
/// when the engine reports it is running does the window turn see-through. If the engine fails or lets go, the window goes back to
/// its material at once, so it is never see-through with nothing behind it. A popup's [`PopupGlass`] is not used here: it rounds
/// the corners small and marks the window as a popup, and these windows keep the system's own corners.
///
/// The view keeps one in a field, calls [`sync`](Self::sync) from every render and gives its own pointer to that field. Dropping it
/// (the window closed) takes the glass off the window.
#[derive(Default)]
pub struct WindowGlass {
    hwnd: isize,
    /// The engine has been told about the window (and must be told to let go of it).
    attached: bool,
    /// The glass has drawn and the window is see-through.
    shown: bool,
    /// The glass failed for this window: it stays on its material until the setting is left and chosen again, like the main window.
    failed: bool,
    dark: bool,
    /// Ends the watching task of an earlier attach.
    generation: u32,
    /// The material the window goes back to.
    base: WindowBackgroundAppearance,
}

impl WindowGlass {
    /// Tells the glass engine that this window was just brought back to view, so its capture
    /// exclusion is resent before the next frame (#2780, #4147).
    pub fn notify_shown(&self) {
        if self.attached && self.hwnd != 0 {
            rf_win::glass::shown(self.hwnd);
        }
    }

    /// One look from the view's render. `want`: the window should have glass (`theme::window_glass`); `base`: the material the window
    /// has without it (what it opened with). Starts the glass, follows the theme, takes it off when no longer wanted.
    pub fn sync<T: 'static>(
        &mut self,
        want: bool,
        dark: bool,
        base: WindowBackgroundAppearance,
        window: &mut Window,
        cx: &mut Context<T>,
        field: fn(&mut T) -> &mut WindowGlass,
    ) {
        self.base = base;
        if !want {
            // (choosing the glass again later tries again)
            self.failed = false;
            if self.attached {
                self.stop(window);
            }
            return;
        }
        if self.failed {
            return;
        }
        if self.attached {
            if self.dark != dark {
                self.dark = dark;
                rf_win::glass::set_dark(self.hwnd, dark);
            }
            return;
        }
        let hwnd = crate::look::window::hwnd_of(window);
        self.generation = self.generation.wrapping_add(1);
        if hwnd == 0 || !rf_win::glass::attach(hwnd, dark) {
            let why = match rf_win::glass::state(hwnd) {
                GlassState::Failed(why) => why,
                _ => "the window has no handle or the engine did not accept it".into(),
            };
            log::warn!("window glass: the window keeps its material: {why}");
            if hwnd != 0 {
                rf_win::glass::detach(hwnd); // clears the failed entry
            }
            self.failed = true;
            return;
        }
        self.hwnd = hwnd;
        self.attached = true;
        self.dark = dark;
        // this is a window the user works in: its glass may freeze while it is not in front, if the setting is on (as the main window's)
        rf_win::glass::set_freezable(hwnd, true);
        // The engine reports from its own thread, so ask it: every 50 ms until it has drawn (then the window turns see-through), and
        // after that every 500 ms, so a glass that is lost later is noticed within half a second.
        let generation = self.generation;
        cx.spawn_in(window, async move |this, cx| {
            loop {
                let Ok(shown) = this.update_in(cx, |t, _, _| field(t).shown) else { break };
                cx.background_executor().timer(poll_every(shown)).await;
                let Ok(go_on) = this.update_in(cx, |t, window, cx| field(t).check(generation, window, cx)) else { break };
                if !go_on {
                    break;
                }
            }
        })
        .detach();
    }

    /// One look at the engine's report. False when there is nothing more to watch.
    fn check<T: 'static>(&mut self, generation: u32, window: &mut Window, cx: &mut Context<T>) -> bool {
        if generation != self.generation || !self.attached {
            return false;
        }
        match rf_win::glass::state(self.hwnd) {
            GlassState::Failed(why) => {
                self.give_up(why, window, cx);
                false
            }
            // the engine no longer holds the window: it must not stay see-through
            GlassState::Off => {
                self.give_up("the engine no longer holds this window".into(), window, cx);
                false
            }
            GlassState::Running => {
                if !self.shown {
                    // the glass is on the window: now the scene may be see-through
                    self.shown = true;
                    crate::glass::forget_window(self.hwnd); // a glass that shows now has no lens yet: send them all again
                    crate::glass::set_shown(self.hwnd, true); // the palette thins its washes over the glass
                    window.set_background_appearance(WindowBackgroundAppearance::Transparent);
                    cx.notify();
                }
                true
            }
            // still starting: the window keeps its material
            GlassState::Starting => true,
        }
    }

    fn give_up<T: 'static>(&mut self, why: String, window: &mut Window, cx: &mut Context<T>) {
        log::warn!("window glass: giving up on this window, its own material is used: {why}");
        crate::glass::note_failure(&why);
        self.stop(window);
        self.failed = true;
        cx.notify();
    }

    /// Takes the glass off and puts the window's own material back. Safe to call without glass.
    fn stop(&mut self, window: &mut Window) {
        self.generation = self.generation.wrapping_add(1);
        let was_shown = self.shown;
        self.release();
        if was_shown {
            // "Transparent" turns on a window accent policy that the Mica calls do not turn off: clear it first so the material is clean
            window.set_background_appearance(WindowBackgroundAppearance::Opaque);
            window.set_background_appearance(self.base);
        }
    }

    /// Lets the engine go of the window and clears the app's marks of it (no window needed: also what a closing window does).
    fn release(&mut self) {
        if self.attached {
            rf_win::glass::detach(self.hwnd);
            crate::glass::set_shown(self.hwnd, false);
            crate::glass::forget_window(self.hwnd); // the engine drops the lenses with the glass
        }
        self.attached = false;
        self.shown = false;
    }
}

impl Drop for WindowGlass {
    fn drop(&mut self) {
        self.release();
    }
}

pub fn watch<T: 'static>(cx: &mut Context<T>, glass: fn(&mut T) -> Option<&mut PopupGlass>) -> Task<()> {
    rf_ui::glass::watch(cx, move |view| {
        let g = glass(view)?;
        let changed = g.tick();
        Some((g.phase, changed))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_popup_window_without_a_handle_keeps_its_fill_and_does_not_crash() {
        let mut g = PopupGlass::start(0, true);
        assert!(g.fallback() && g.done());
        assert!(!g.tick(), "nothing changes");
        g.release();
        g.release();
        assert!(!crate::glass::liquid(0));
    }
}
