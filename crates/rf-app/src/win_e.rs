//! Win+E opens rustyfiles while it is the default file manager, and nothing else of the keyboard is taken.
//!
//! WHY (issue 44): Windows 11 26H2 and 25H2 have a Win+E path that starts File Explorer directly, without the registry key the
//! default-file-manager setting writes. Catching the chord is what still works, as long as a rustyfiles process runs.
//!
//! The hook is `rf_win::winkey`. It fails open: when this thread stops beating, the hook passes every key. A worker starts, checks and
//! joins the hook, which can wait on Windows; the interface thread only stamps the beat. The hook is there only while it is wanted.

use std::sync::Arc;
use std::time::Duration;

use futures::StreamExt as _;
use gpui::*;
use rf_win::winkey::{Combo, Deliver, HEARTBEAT_EVERY_MS, KeyService, Posted, Shared};

/// How often it is looked at whether rustyfiles is (still) the default file manager.
const LOOK_EVERY: Duration = Duration::from_secs(4);

struct Watch(#[allow(dead_code)] Task<()>);
impl Global for Watch {}

/// The running hook. Dropping it stops both tasks, and the worker with them.
struct Hook {
    shared: Option<Arc<Shared>>,
    _beat: Task<()>,
    _posts: Task<()>,
}
impl Global for Hook {}

/// Follows the default-file-manager registration from now on, until the app quits.
pub fn watch(cx: &mut App) {
    let task = cx.spawn(async move |cx| {
        loop {
            let wanted = cx.background_executor().spawn(async { rf_win::default_fm::is_enabled(rf_win::default_fm::CLASSES) }).await;
            cx.update(|cx| match (wanted, cx.has_global::<Hook>()) {
                (true, false) => start(cx),
                (false, true) => stop(cx),
                _ => {}
            });
            cx.background_executor().timer(LOOK_EVERY).await;
        }
    });
    cx.set_global(Watch(task));
    cx.on_app_quit(|cx| {
        // (the look goes first, so that it cannot start the hook again while the app ends)
        if cx.has_global::<Watch>() {
            cx.remove_global::<Watch>();
        }
        stop(cx);
        std::future::ready(())
    })
    .detach();
}

fn stop(cx: &mut App) {
    if !cx.has_global::<Hook>() {
        return;
    }
    // (disarmed before the tasks go: the worker can still be joining its threads)
    if let Some(shared) = cx.remove_global::<Hook>().shared {
        shared.set_win_e(false);
    }
    log::info!("win+e: left to Windows");
}

fn start(cx: &mut App) {
    let (tx, mut rx) = futures::channel::mpsc::unbounded::<Posted>();
    let deliver: Deliver = Arc::new(move |p| {
        let _ = tx.unbounded_send(p);
    });
    let posts = cx.spawn(async move |cx| {
        while let Some(p) = rx.next().await {
            if matches!(p, Posted::WinCombo(Combo::Explorer)) {
                cx.update(open_window);
            }
        }
    });
    let (tick, mut ticks) = futures::channel::mpsc::unbounded::<()>();
    let (report, mut reports) = futures::channel::mpsc::unbounded::<(Arc<Shared>, bool)>();
    cx.background_executor()
        .spawn(async move {
            let mut service = KeyService::system(deliver, false);
            if let Err(e) = service.start_disarmed() {
                log::warn!("win+e: the keyboard hook could not start: {e:#}");
            }
            let Some(shared) = service.shared() else { return };
            loop {
                shared.set_remote(rf_win::winkey::remote::foreground_is_remote_client());
                let live = service.installed() && shared.delivery_available();
                if report.unbounded_send((shared.clone(), live)).is_err() || ticks.next().await.is_none() {
                    break;
                }
                service.check_hook();
            }
        })
        .detach();
    let beat = cx.spawn(async move |cx| {
        let mut armed = false;
        while let Some((shared, live)) = reports.next().await {
            cx.update(|cx| {
                // (the argument stands an Alt+Tab switcher down for a full-screen program: there is none here)
                shared.beat(false);
                shared.set_win_e(live);
                if live != armed {
                    armed = live;
                    log::info!("win+e: {}", if live { "opens Cairrin (the default file manager)" } else { "the hook is not there" });
                }
                if cx.has_global::<Hook>() {
                    cx.global_mut::<Hook>().shared = Some(shared);
                }
            });
            cx.background_executor().timer(Duration::from_millis(HEARTBEAT_EVERY_MS)).await;
            if tick.unbounded_send(()).is_err() {
                break;
            }
        }
    });
    cx.set_global(Hook { shared: None, _beat: beat, _posts: posts });
}

/// With Settings › "Open folders from other programs in a new window" off, a window that is open takes it as a tab.
fn open_window(cx: &mut App) {
    let prefs = cx.global::<crate::settings::Settings>();
    if !prefs.launch_in_new_window || (crate::workspace::can_restore_win_e_session(prefs) && !crate::workspace::has_browser_window(cx)) {
        crate::workspace::route_ipc_shown(crate::workspace::WIN_E_ARG.to_string(), cx);
        return;
    }
    // (in front: this program is not the one in front when the key comes, issue 367)
    if let Some(rf_win::switcher::activate::Outcome::Flashed) = crate::open_main_window_in_front(None, cx) {
        log::info!("win+e: Windows would not let the new window come to the front; its taskbar button flashes");
    }
}
