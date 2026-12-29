//! Clean Linux shims for Windows-only UI subsystems (Dock, Shell replacement, WinRT Glass,
//! Snipping Tool, Velopack installer, COM File Picker, and gpui-pre-windows helpers).
#![allow(dead_code, unused_variables, unused_imports)]

pub mod gpui_platform_windows {
    use std::sync::atomic::AtomicBool;
    pub static KEEP_ACTIVE_LOOK: AtomicBool = AtomicBool::new(false);
    pub static SMOOTH_SCROLL: AtomicBool = AtomicBool::new(true);
    pub fn set_frame_dark(_dark: Option<bool>) {}

    pub mod dnd_hint {
        pub const NONE: u32 = 0;
        pub const COPY: u32 = 1;
        pub const MOVE: u32 = 2;
        pub const LINK: u32 = 4;
        pub fn allowed() -> u32 { COPY | MOVE }
        pub fn set(_hint: u32) {}
        pub fn clear() {}
        pub fn set_virtual_reader(_f: fn(*mut std::ffi::c_void, bool) -> Option<Vec<std::path::PathBuf>>) {}
        pub fn set_drop_keeper(_f: fn(Vec<std::path::PathBuf>) -> Vec<std::path::PathBuf>) {}
    }

    pub mod hybrid {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
        pub enum RendererMode {
            #[default]
            Auto,
            Gpu,
            Cpu,
        }
        #[derive(Debug, Clone, Copy, Default)]
        pub struct LoadSnapshot {
            pub gpu_percent: Option<f32>,
            pub cpu_percent: Option<f32>,
            pub last_frame_ms: f32,
        }
        pub fn mode() -> RendererMode { RendererMode::Gpu }
        pub fn set_mode(_m: RendererMode) {}
        pub fn set_auto_policy(_on: bool) {}
        pub fn switch_count() -> u64 { 0 }
        pub fn using_cpu() -> bool { false }
        pub fn gpu_name() -> Option<String> { None }
        pub fn current_backend_label() -> &'static str { "GPU" }
        pub fn load_snapshot() -> LoadSnapshot { LoadSnapshot::default() }
        pub fn watch_load(_on: bool) {}
    }
}

pub mod glass {
    use std::hash::Hash;
    use gpui::*;
    pub use rf_win::glass::{CaptureMode, GlassState, LookParams};

    pub const SLOT_SIDEBAR: u8 = 0;
    pub const SLOT_SETTINGS: u8 = 1;
    pub const SLOT_TAB: u8 = 2;
    pub const SLOT_NEW_TAB: u8 = 3;

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum LensPhase { #[default] Rest, Moving, Settling }

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub enum LensShape { Row, Tab { radius: f32 }, Circle }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct StripFrame {
        pub on_screen: bool,
        pub tab_claimed: bool,
        pub plus_claimed: bool,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct LensPlan {
        pub clear_sidebar: Option<bool>,
        pub settings_owner: bool,
        pub clear_tab: Option<bool>,
        pub clear_new_tab: Option<bool>,
    }

    pub fn forced() -> bool { false }
    pub fn failure() -> Option<String> { None }
    pub fn set_failure(_msg: Option<String>) {}
    pub fn note_failure(_why: &str) {}
    pub fn set_shown(_hwnd: isize, _on: bool) {}
    pub fn shown(_hwnd: isize) -> bool { false }
    pub fn set_liquid_popup(_hwnd: isize, _on: bool) {}
    pub fn liquid(_hwnd: isize) -> bool { false }
    pub fn keep_out_of_capture(_hwnd: isize) {}
    pub fn key_of<T: Hash + ?Sized>(_what: &T) -> u64 { 0 }
    pub fn lens_phase(_hwnd: isize, _slot: u8) -> LensPhase { LensPhase::Rest }
    pub fn lens_stand_in(_dark: bool, _height: f32) -> AnyElement { div().into_any_element() }
    pub fn lens_probe(_slot: u8, _key: u64) -> AnyElement { div().into_any_element() }
    pub fn lens_probe_shaped(_slot: u8, _key: u64, _shape: LensShape) -> AnyElement { div().into_any_element() }
    pub fn clear_lens(_hwnd: isize, _slot: u8, _fade: bool) {}
    pub fn lens_plan(_glass_on: bool, _sidebar_on_screen: bool, _sidebar_claimed: bool, _settings_focused: bool, _strip: StripFrame) -> LensPlan {
        LensPlan::default()
    }
    pub fn forget_window(_hwnd: isize) {}
    pub fn row_radius(height: f32) -> Pixels { px(height * 0.25) }
}

pub mod glass_watch {
    use gpui::*;
    pub struct PopupGlass;
    impl PopupGlass {
        pub fn start(_hwnd: isize, _dark: bool) -> Self { Self }
        pub fn start_panel(_hwnd: isize, _dark: bool) -> Self { Self }
        pub fn fallback(&self) -> bool { true }
        pub fn done(&self) -> bool { true }
        pub fn settled(&self) -> bool { false }
        pub fn tick(&mut self) -> bool { false }
        pub fn release(&mut self) {}
    }
    #[derive(Default)]
    pub struct WindowGlass;
    impl WindowGlass {
        pub fn notify_shown(&self) {}
        pub fn sync<T: 'static>(&mut self, _want: bool, _dark: bool, _base: WindowBackgroundAppearance, _window: &mut Window, _cx: &mut Context<T>, _field: fn(&mut T) -> &mut WindowGlass) {}
    }
    pub fn watch<T: 'static>(_cx: &mut Context<T>, _glass: fn(&mut T) -> Option<&mut PopupGlass>) -> Task<()> {
        Task::ready(())
    }
    pub fn panel_fill(dark: bool, fallback: bool) -> Hsla {
        rf_ui::glass::panel_fill(dark, fallback, false, None)
    }
}

pub mod picker {
    use std::cell::Cell;
    use std::path::PathBuf;
    use std::rc::Rc;
    use rf_ui::input::InputState;
    use gpui::*;
    use rustyfiles_dialog::proto::{Mode, Request};
    use crate::folder_view::FolderView;
    use crate::theme::Palette;
    use crate::workspace::Workspace;

    pub const PICK_PREFIX: &str = "\u{1}pick:";

    pub struct PickSession {
        pub req: Request,
        pub name: Entity<InputState>,
        pub filter_ix: Cell<u32>,
        pub touched: Cell<bool>,
        pub ok_at: Rc<Cell<Option<Bounds<Pixels>>>>,
    }
    impl PickSession {
        pub fn patterns(&self) -> String { String::new() }
        pub fn folders_only(&self) -> bool { self.req.mode == Mode::Folder }
    }

    // The picker does not run on Linux yet, so the request is only logged: a forwarded `--pick` must
    // never quit the instance that is already running (issue 5411). A lone `--pick` process ends at
    // its start-up site instead, where there is no window to keep.
    pub fn begin(pipe: String, _cx: &mut App) {
        log::warn!("picker request: the picker does not run on Linux yet, ignored: {pipe:?}");
    }
    pub(crate) fn mirror_windows_apps(_apps: Vec<String>) {}
    pub(crate) fn renamed_for_type(_name: &str, _old: &str, _new: &str) -> Option<String> { None }
    pub(crate) fn cancel(_ws: &mut Workspace, _window: &mut Window) {}
    pub(crate) fn answer_cancel(_ws: &mut Workspace) {}
    pub(crate) fn pasted_text(_ws: &mut Workspace, _text: &str, _window: &mut Window, _cx: &mut Context<Workspace>) {}
    pub(crate) fn picked(_ws: &mut Workspace, _paths: Vec<PathBuf>, _window: &mut Window, _cx: &mut Context<Workspace>) {}
    pub(crate) fn accept(_ws: &mut Workspace, _window: &mut Window, _cx: &mut Context<Workspace>) {}
    pub(crate) fn pick_address_file(_ws: &mut Workspace, _tab: Entity<FolderView>, _path: PathBuf, _window: &mut Window, _cx: &mut Context<Workspace>) {}
    pub(crate) fn suggest_tab(_s: &PickSession, _window: &mut Window, _cx: &mut App) -> bool { false }
    pub(crate) fn suggest_key(_s: &PickSession, _ev: &KeyDownEvent, _window: &mut Window, _cx: &mut Context<Workspace>) -> bool { false }
    pub(crate) fn footer(_ws: &mut Workspace, _s: &Rc<PickSession>, _p: &Palette, _window: &mut Window, _cx: &mut Context<Workspace>) -> AnyElement {
        div().into_any_element()
    }
}

pub mod update_splash {
    pub const ARG: &str = "--update-splash";
    pub fn run() {}
}

pub mod installer {
    use gpui::*;
    pub const APP_ID: &str = "com.cairrin.linux";
    pub const REPO: Option<&str> = Some("https://github.com/mdrumanbadsha35-a11y/Cairrin");
    pub const ASKS_FOR_A_STAR: bool = false;
    pub const IMPORTANT_MARK: &str = "<!-- Cairrin: important -->";
    pub fn window_app_id() -> &'static str { APP_ID }

    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub enum State {
        #[default]
        NotInstalled,
        Store,
        StoreUpdate,
        Idle,
        Checking,
        UpToDate,
        Available(String),
        Downloading(String, u8),
        Preparing(String),
        Ready(String),
        Failed(String),
    }

    pub fn startup() {}
    pub fn version() -> String { env!("CARGO_PKG_VERSION").to_string() }
    pub fn version_full() -> String { format!("{}-linux", env!("CARGO_PKG_VERSION")) }
    pub fn state() -> State { State::NotInstalled }
    pub fn set_update_channel(_channel: crate::settings::UpdateChannel) {}
    pub fn is_beta(_version: &str) -> bool { false }
    pub fn is_important(_version: &str) -> bool { false }
    pub fn ready_since() -> Option<std::time::Instant> { None }
    pub fn busy() -> bool { false }
    pub async fn redraw_while_busy(_cx: &mut AsyncApp) {}
    pub fn spawn_checks(_cx: &mut App, _on_change: impl Fn(&mut App) + 'static) {}
    pub fn check(_download: bool) {}
    pub fn download_available() {}
    pub fn restart_to_update() {}
    pub fn restart_to_update_saving(_cx: &mut App) {}
    pub fn count_start(_cx: &mut App) {}
    pub fn count_window_from_none(_cx: &mut App) {}
    pub fn ask_first_start(_cx: &mut App) {}
    pub fn star_due(_s: &crate::settings::Settings) -> bool { false }
}

pub mod fast_start {
    pub fn before_app(_main_window: bool) {}
    pub fn remember(_cx: &gpui::App) {}
}

pub mod shell_view {
    use std::path::PathBuf;
    pub fn copy_ftp(_cx: &mut gpui::App, _items: Vec<(String, bool)>, _cut: bool) {}
    pub fn copy_items(_cx: &mut gpui::App, _items: Vec<rf_win::shellfolder::ShellChild>, _cut: bool) {}
    pub fn device_copy_pending() -> bool { false }
    // (cutting from a server and pasting there moves on the server; Linux keeps no pending server cut)
    pub fn take_pending_server_cut(_dir_url: &str) -> Option<Vec<String>> { None }
    pub fn read_only_notice(_cx: &mut gpui::App) {}
    pub fn sftp_read_only_notice(_cx: &mut gpui::App) {}
    pub fn take_server_cut(_pasted: &[PathBuf], _dir_url: &str) -> Option<Vec<String>> { None }

    impl crate::folder_view::FolderView {
        pub fn show_shell_folder_menu(&mut self, _background: bool, _cx: &mut gpui::Context<Self>) {}
    }
}

pub mod shellless {
    pub fn op_failure_text(e: &anyhow::Error) -> String { e.to_string() }
}

pub mod admin_helper {
    use std::path::Path;
    use std::sync::atomic::AtomicBool;
    use gpui::{App, SharedString};

    pub const OFFERED: bool = false;
    pub static ON: AtomicBool = AtomicBool::new(false);
    pub static WOULD_HELP: AtomicBool = AtomicBool::new(false);
    pub static OUTDATED: AtomicBool = AtomicBool::new(false);

    pub fn refresh_state() {}
    pub fn check_version() {}
    pub fn note() -> Option<SharedString> { None }
    pub fn busy() -> bool { false }
    pub fn fast_tree(_root: &Path, _cancel: &AtomicBool, _progress: &rf_win::diskusage::Progress) -> Option<rf_win::diskusage::DiskTree> {
        None
    }
    pub fn save_shortcut(_path: &Path, _d: &rf_win::shortcut::Details) -> Result<(), String> {
        Err("elevated shortcut saving is Windows-only".into())
    }
    pub fn toggle(_on: bool, _cx: &mut App) {}
    pub(crate) fn eject_fake() -> bool { false }
    pub fn usb_stop(_letter: char) -> Result<String, String> { Err("not supported on Linux".into()) }
    pub fn usb_resume(_device_id: &str) -> Result<(), String> { Err("not supported on Linux".into()) }
}

pub mod video_thumb {
    use std::path::Path;
    pub fn register() {}
    pub fn is_video_file(_path: &Path) -> bool { false }
}

pub mod video_thumb_helper {
    pub const ARG: &str = "--thumb-helper";
    pub fn is_arg(_first: Option<&str>) -> bool { false }
    pub fn run() -> i32 { 0 }
}

pub mod convert_video_helper {
    pub const ARG: &str = "--convert-video-helper";
    pub fn is_arg(_first: Option<&str>) -> bool { false }
    pub fn run(_args: &[String]) -> i32 { 0 }
}

pub mod seer {
    use std::path::{Path, PathBuf};
    pub fn toggle(_path: &Path) -> bool { false }
    pub fn space(_path: PathBuf) {}
    pub fn selection_is(_path: &Path) {}
}
