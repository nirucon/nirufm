//! NIRUFM: a fast, light file manager for the NIRU suite.
mod actions;
mod app;
mod apps;
mod archive;
mod band;
mod canvas;
mod compare;
mod devices;
mod dir;
mod edit;
mod exif;
mod filter;
mod glyphs;
mod grep;
mod icons;
mod json;
mod keys;
mod logo;
mod media;
mod mime;
mod nextcloud;
mod ops;
mod perms;
mod places;
mod remote;
mod sections;
mod sendto;
mod sha256;
mod templates;
mod text;
mod theme;
mod thumbs;

use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;

const HELP: &str = "NIRUFM: the NIRU file manager

  nirufm [FOLDER]        open FOLDER (default: the home folder)
  nirufm --version

Keys: Enter open · Backspace up · Alt+Left/Right back/forward
      Ctrl+T new tab · Ctrl+W close tab · Ctrl+Tab next tab
      Ctrl+L type a path (Tab completes) · Ctrl+H hidden files
      Ctrl+1 icons · Ctrl+2 list · Ctrl+A select all · F4 terminal
      Ctrl+Shift+N new folder · Ctrl+Alt+N new file · F5 reload
      Ctrl+Z undo · Ctrl+Shift+Z redo · type to filter (Esc clears)
      F2 rename (several: pattern, regex, case) · Alt+S folder size
      F3 two panes · Shift+F3 compare them · F6 copy to the other pane
      Shift+F6 move to the other pane · Ctrl+Shift+F search the text in files
      Enter on an archive: look inside · Ctrl+E unpack · Ctrl+K servers
Mouse: double-click open · middle-click folder or place: new tab
       middle-click a tab: close · back/forward buttons";

fn main() {
    let started = std::time::Instant::now();
    // NIRUFM's own switch for drawing without MIT-SHM, as NIRUKIT's.
    if std::env::var_os("NIRUFM_NO_SHM").is_some() {
        std::env::set_var("NIRU_NO_SHM", "1");
    }
    nirukit::app::init("nirufm");
    let mut start: Option<PathBuf> = None;
    for a in std::env::args_os().skip(1) {
        match a.to_str() {
            Some("--version") | Some("-V") => {
                println!("NIRUFM {}", env!("CARGO_PKG_VERSION"));
                return;
            }
            Some("--help") | Some("-h") => {
                println!("{HELP}");
                return;
            }
            _ => {
                // file:// URIs come from other programs ("show in folder").
                let s = a.to_string_lossy();
                let p = s
                    .strip_prefix("file://")
                    .map(|r| {
                        PathBuf::from(std::ffi::OsStr::from_bytes(&nirukit::clip::percent_decode(
                            r.as_bytes(),
                        )))
                    })
                    .unwrap_or_else(|| PathBuf::from(&a));
                start = Some(p);
            }
        }
    }
    let mut path = start.unwrap_or_else(theme::home);
    // A folder on a server (or an automount whose server is gone) is not
    // looked at here: that could hold the window back for good. The window
    // comes first and reads it off its thread.
    // (A file there is found out by the reader, which opens its folder.)
    let remote = remote::is_remote(&path);
    if !remote && path.is_file() {
        path = path.parent().map(PathBuf::from).unwrap_or(path);
    }
    let path = if remote {
        path
    } else {
        std::fs::canonicalize(&path).unwrap_or(path)
    };
    match app::App::new(path, started).and_then(|mut a| a.run()) {
        Ok(()) => {}
        Err(e) => {
            eprintln!("nirufm: {e}");
            std::process::exit(1);
        }
    }
}
