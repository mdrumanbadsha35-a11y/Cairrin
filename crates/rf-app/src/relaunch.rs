//! A second rustyfiles started with arguments: the running one takes them, or a new one opens.

use std::path::Path;

/// The command line that opens a folder with `path` selected in it: Explorer's own `/select,` form, which rustyfiles takes.
pub fn show_in_folder_args(path: &Path) -> Vec<String> {
    vec![format!("/select,{}", path.display())]
}

pub fn run(args: Vec<String>) {
    std::thread::spawn(move || {
        let exe = match std::env::current_exe() {
            Ok(e) => e,
            Err(e) => {
                log::warn!("cannot find cairrin.exe: {e}");
                return;
            }
        };
        if let Err(e) = std::process::Command::new(exe).args(&args).spawn() {
            log::warn!("cannot start Cairrin {args:?}: {e}");
        }
    });
}
