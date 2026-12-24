//! "How rustyfiles runs": one choice at the top of Settings › General that sets the switches people kept asking about together
//! ("Win+E opens Explorer", "folders still open in Explorer"). The switches stay where they are, for fine control; the card says
//! "Custom" when they do not match a mode.
//!
//! * beside Explorer: an app, nothing of Windows is changed;
//! * instead of Explorer: folders and Win+E open in rustyfiles (default file manager, Explorer's folder windows caught), and it starts
//!   with Windows and waits in the background so Win+E is caught at once.
//!
//! Left out on purpose: rustyfiles in other programs' Open / Save dialogs (it runs inside those programs and has its own risks,
//! issue 1162). This file is the pure rules; the card is in `settings_view`.

/// What is on now, as the card reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Facts {
    pub default_fm: bool,
    pub catch_explorer: bool,
    pub background: bool,
    pub start_with_windows: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Beside,
    Instead,
}

impl Mode {
    pub const ALL: [Mode; 2] = [Mode::Beside, Mode::Instead];
}

/// The mode the switches make, or `None` ("Custom") when they make none. Starting with Windows is not looked at: it is set when a
/// mode is chosen but turning it off later does not make a different set-up.
pub fn mode_of(f: &Facts) -> Option<Mode> {
    match (f.default_fm, f.catch_explorer, f.background) {
        (false, false, _) => Some(Mode::Beside),
        (true, true, true) => Some(Mode::Instead),
        _ => None,
    }
}

/// What choosing a mode changes: `None` leaves a switch as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Plan {
    pub default_fm: Option<bool>,
    pub catch_explorer: Option<bool>,
    pub background: Option<bool>,
    pub start_with_windows: Option<bool>,
}

/// What choosing `to` changes, from what is on now.
pub fn plan(to: Mode, now: &Facts) -> Plan {
    let differs = |current: bool, want: bool| (current != want).then_some(want);
    match to {
        Mode::Beside => Plan { default_fm: differs(now.default_fm, false), catch_explorer: differs(now.catch_explorer, false), ..Plan::default() },
        Mode::Instead => Plan {
            default_fm: differs(now.default_fm, true),
            catch_explorer: differs(now.catch_explorer, true),
            background: differs(now.background, true),
            // (Linux: a start at sign-in opens a window there, as there is no tray icon to start beside yet, which no mode asks for;
            // the switch is left to the user)
            start_with_windows: differs(now.start_with_windows, true).filter(|_| !cfg!(target_os = "linux")),
        },
    }
}

/// The facts of the plain settings (the rest live in Windows' registry and are read by the card).
pub fn facts(s: &crate::settings::Settings, default_fm: bool, start_with_windows: bool) -> Facts {
    Facts { default_fm, catch_explorer: s.catch_explorer_windows, background: s.run_in_background, start_with_windows }
}

/// The plain settings of a plan put into `s` (the registry's part is the card's).
pub fn apply_settings(s: &mut crate::settings::Settings, plan: &Plan) {
    if let Some(v) = plan.catch_explorer {
        s.catch_explorer_windows = v;
    }
    if let Some(v) = plan.background {
        s.run_in_background = v;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(default_fm: bool, catch_explorer: bool, background: bool) -> Facts {
        Facts { default_fm, catch_explorer, background, start_with_windows: false }
    }

    #[test]
    fn the_switches_make_one_mode_or_custom() {
        assert_eq!(mode_of(&Facts::default()), Some(Mode::Beside));
        assert_eq!(mode_of(&facts(false, false, true)), Some(Mode::Beside), "running in the background alone is still beside");
        assert_eq!(mode_of(&facts(true, true, true)), Some(Mode::Instead));
        assert_eq!(mode_of(&facts(true, false, false)), None, "the default file manager alone is neither mode");
        assert_eq!(mode_of(&facts(true, true, false)), None);
    }

    #[test]
    fn choosing_a_mode_makes_the_switches_read_as_that_mode() {
        for now in [Facts::default(), facts(true, true, true), facts(false, true, false), facts(true, false, true)] {
            for to in Mode::ALL {
                let p = plan(to, &now);
                let after = Facts {
                    default_fm: p.default_fm.unwrap_or(now.default_fm),
                    catch_explorer: p.catch_explorer.unwrap_or(now.catch_explorer),
                    background: p.background.unwrap_or(now.background),
                    start_with_windows: p.start_with_windows.unwrap_or(now.start_with_windows),
                };
                assert_eq!(mode_of(&after), Some(to), "from {now:?} to {to:?}");
            }
        }
    }

    #[test]
    fn a_mode_changes_only_what_differs() {
        let now = facts(true, true, true);
        assert_eq!(plan(Mode::Instead, &Facts { start_with_windows: true, ..now }), Plan::default());
        // (Linux: no mode turns the start at sign-in on, since it opens a window there)
        assert_eq!(plan(Mode::Instead, &now), Plan { start_with_windows: (!cfg!(target_os = "linux")).then_some(true), ..Plan::default() });
        // going back beside leaves the background and the start alone
        let p = plan(Mode::Beside, &now);
        assert_eq!((p.background, p.start_with_windows), (None, None));
    }
}
