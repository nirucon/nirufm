//! NIRUFM's keys: one table per view, read by the key handlers and by the
//! keys overlay (F1 or ?), so the help and the bindings cannot drift apart.
//! The suite's standard keys (`nirukit::keys`) are in it: `?` and `F1` show
//! the keys, `Esc` closes the top layer, `Ctrl+Q` quits, `Ctrl+W` closes
//! the tab (the window with the last one), `Ctrl+F` finds. `/` keeps its
//! NIRUFM meaning (type a path from the root), as no name holds "/".
use nirukit::keys::{Keymap, CLOSE_KEYS, HELP_KEYS, QUIT_KEYS};
use nirukit::shell::KeyEv;

/// What a key does in the file view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum K {
    Help,
    Escape,
    Quit,
    Open,
    Props,
    Parent,
    BackForward,
    PathEdit,
    PathRoot,
    Search,
    Hidden,
    View,
    Zoom,
    Preview,
    Gallery,
    Move,
    Page,
    Menu,
    Clip,
    CopyPath,
    Trash,
    Delete,
    Undo,
    Redo,
    Rename,
    NewFolder,
    NewFile,
    FolderSize,
    SelectAll,
    NewTab,
    CloseTab,
    NextTab,
    Split,
    OtherPane,
    Compare,
    CopyAcross,
    MoveAcross,
    Unpack,
    SearchContents,
    Terminal,
    Reload,
    Bookmark,
    Connect,
}

/// What a key does in the gallery.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum G {
    Help,
    Back,
    Quit,
    Step,
    Ends,
    Slideshow,
    Full,
    Zoom,
    Turn,
    Info,
    Open,
    Wallpaper,
    Copy,
    Trash,
}

/// The keys of the file view. Sections are the overlay's headings.
pub fn main() -> Keymap<K> {
    Keymap::new()
        .section("BROWSE")
        .bind("Enter, ~KP_Enter", K::Open, "open")
        .bind("Backspace, ~Alt+Up", K::Parent, "parent folder")
        .bind("Alt+Left, Alt+Right", K::BackForward, "back, forward")
        .bind("Ctrl+L", K::PathEdit, "type a path")
        .bind("/", K::PathRoot, "type a path from /")
        .bind("Ctrl+F", K::Search, "search names below (Tab: in files)")
        .bind(
            "Ctrl+Shift+F",
            K::SearchContents,
            "search in the files' text",
        )
        .bind(CLOSE_KEYS, K::Escape, "clear the filter, cancel, unselect")
        .bind("Ctrl+H", K::Hidden, "hidden files")
        .bind(
            "Ctrl+1, ~Ctrl+2, ~Ctrl+3, ~Ctrl+4",
            K::View,
            "icons; Ctrl+2-4: thumbnails, compact, list",
        )
        .bind(
            "Ctrl++, ~Ctrl+=, Ctrl+-, Ctrl+0",
            K::Zoom,
            "zoom (also Ctrl+wheel)",
        )
        .bind(
            "Space, ~Shift+Space, ~Alt+Space, ~Alt+Shift+Space",
            K::Preview,
            "preview",
        )
        .bind("Ctrl+G", K::Gallery, "gallery")
        .bind(
            "~Up, ~Down, ~Left, ~Right, ~Shift+Up, ~Shift+Down, ~Shift+Left, ~Shift+Right",
            K::Move,
            "",
        )
        .bind(
            "~PgUp, ~PgDn, ~Home, ~End, ~Shift+PgUp, ~Shift+PgDn, ~Shift+Home, ~Shift+End",
            K::Page,
            "",
        )
        .bind("~Menu", K::Menu, "")
        .section("FILES")
        .bind("Ctrl+C, Ctrl+X, Ctrl+V", K::Clip, "copy, cut, paste")
        .bind("Ctrl+Shift+C", K::CopyPath, "copy the path")
        .bind("Delete", K::Trash, "to the trash")
        .bind("Shift+Delete", K::Delete, "delete for good")
        .bind("Ctrl+Z", K::Undo, "undo")
        .bind("Ctrl+Shift+Z, Ctrl+Y", K::Redo, "redo")
        .bind("F2", K::Rename, "rename (several: pattern, regex, case)")
        .bind("Ctrl+Shift+N", K::NewFolder, "new folder")
        .bind("Ctrl+Alt+N", K::NewFile, "new empty file (templates: menu)")
        .bind("Alt+Enter, ~Alt+KP_Enter", K::Props, "properties")
        .bind("Alt+S", K::FolderSize, "folder size")
        .bind("Ctrl+E", K::Unpack, "unpack (inside an archive: all of it)")
        .bind("Ctrl+A", K::SelectAll, "select all")
        .section("WINDOW")
        .bind(HELP_KEYS, K::Help, "the keys")
        .bind("Ctrl+T", K::NewTab, "new tab")
        .bind("Ctrl+W", K::CloseTab, "close tab (the last: the window)")
        .bind(
            "Ctrl+Tab, ~Ctrl+Shift+Tab, ~Ctrl+PgDn, ~Ctrl+PgUp",
            K::NextTab,
            "next tab (Shift: back)",
        )
        .bind("F3", K::Split, "two panes")
        .bind("Tab", K::OtherPane, "other pane")
        .bind("Shift+F3", K::Compare, "compare the panes")
        .bind("F6", K::CopyAcross, "copy to the other pane")
        .bind("Shift+F6", K::MoveAcross, "move to the other pane")
        .bind("F4", K::Terminal, "terminal here")
        .bind("F5, Ctrl+R", K::Reload, "reload")
        .bind("Ctrl+D", K::Bookmark, "bookmark")
        .bind("Ctrl+K", K::Connect, "connect to a server")
        .bind(QUIT_KEYS, K::Quit, "quit")
}

/// The keys of the gallery.
pub fn gallery() -> Keymap<G> {
    Keymap::new()
        .section("GALLERY")
        .bind(
            "Left, Right, ~Up, ~Down, ~PgUp, ~PgDn, ~h, ~l, ~Backspace",
            G::Step,
            "browse",
        )
        .bind("~Home, ~End", G::Ends, "")
        .bind("Space", G::Slideshow, "slideshow")
        .bind("f, F11", G::Full, "full screen")
        .bind("+, ~=, -, 0, 1", G::Zoom, "zoom (1: actual pixels)")
        .bind("r, R", G::Turn, "turn")
        .bind("i", G::Info, "info")
        .bind("w", G::Wallpaper, "wallpaper")
        .bind("Delete", G::Trash, "trash")
        .bind("~Enter, ~KP_Enter", G::Open, "")
        .bind("~Ctrl+C", G::Copy, "")
        .bind("Esc, q, ~Ctrl+W", G::Back, "back")
        .bind(HELP_KEYS, G::Help, "")
        .bind("~Ctrl+Q", G::Quit, "")
}

/// Rows of the overlay that are not keys of the file view (the mouse, and
/// keys of dialogs that have their own handlers), by section.
pub const NOTES: &[(&str, &str, &str)] = &[
    ("BROWSE", "letters", "filter the names (Esc: all)"),
    (
        "FILES",
        "R, K, S, M, A",
        "name exists: replace, keep both, skip, merge, all",
    ),
    (
        "FILES",
        "Space, X (properties)",
        "flip a permission, executable",
    ),
    (
        "FILES",
        "C, S, Ctrl+C (properties)",
        "count size, SHA-256, copy it",
    ),
    ("FILES", "right-click", "menu: open with, pack, send to"),
    (
        "FILES",
        "Open with…, Space",
        "choose a program, always use it",
    ),
    (
        "FILES",
        "drag on blank space",
        "select (Ctrl adds, Shift flips)",
    ),
    ("FILES", "drag files", "move (Ctrl copies, Shift moves)"),
    ("FILES", "hold over a folder", "opens it while dragging"),
];

/// The table's answer, then the leniency NIRUFM always had, so every key
/// that did something before still does: with Ctrl a key also counts
/// without Shift and without Alt (Ctrl+Shift+T and Ctrl+Alt+T are Ctrl+T),
/// with Alt also without Shift (Alt+Shift+S is Alt+S), and a named key (an
/// arrow, Delete, F2, Enter) also counts with fewer modifiers: without
/// Shift, then without Ctrl, then without Alt (Ctrl+Down moves like Down,
/// Ctrl+Alt+Enter is Alt+Enter, Ctrl+Shift+Delete is Shift+Delete).
pub fn lookup<A: Copy + PartialEq>(map: &Keymap<A>, k: &KeyEv) -> Option<A> {
    if let Some(a) = map.lookup(k) {
        return Some(a);
    }
    let with = |ctrl: bool, shift: bool, alt: bool| {
        let mut l = k.clone();
        l.ctrl = ctrl;
        l.shift = shift;
        l.alt = alt;
        l
    };
    // (keep Ctrl, keep Shift, keep Alt), most specific first.
    let mut tries: Vec<(bool, bool, bool)> = Vec::new();
    if k.ctrl || k.alt {
        tries.push((k.ctrl, false, k.alt));
    }
    if k.ctrl && k.alt {
        tries.push((true, k.shift, false));
        tries.push((true, false, false));
    }
    if k.ch.is_none() {
        for (c, a) in [(false, k.alt), (false, false)] {
            tries.push((c, k.shift, a));
            tries.push((c, false, a));
        }
        tries.push((k.ctrl, k.shift, false));
        tries.push((k.ctrl, false, false));
    }
    tries
        .into_iter()
        .filter(|&(c, s, a)| (c, s, a) != (k.ctrl, k.shift, k.alt))
        .find_map(|(c, s, a)| map.lookup(&with(c, s, a)))
}

/// The overlay's sections: (heading, rows of keys and what they do), the
/// file view's keys with the notes, then the gallery's.
pub fn help_sections() -> Vec<(&'static str, Vec<(String, &'static str)>)> {
    let mut out: Vec<(&'static str, Vec<(String, &'static str)>)> = Vec::new();
    for s in main().help().into_iter().chain(gallery().help()) {
        let mut rows = s.rows;
        rows.extend(
            NOTES
                .iter()
                .filter(|n| n.0 == s.name)
                .map(|n| (n.1.to_string(), n.2)),
        );
        out.push((s.name, rows));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(sym: u32, ctrl: bool, shift: bool, alt: bool) -> KeyEv {
        KeyEv {
            sym,
            ctrl,
            shift,
            alt,
            logo: false,
            base: if (0x41..=0x5a).contains(&sym) {
                sym + 0x20
            } else {
                sym
            },
            ch: nirukit::shell::keysym_char(sym),
        }
    }

    #[test]
    fn tables_are_clean() {
        assert!(main().problems().is_empty(), "{:?}", main().problems());
        assert!(
            gallery().problems().is_empty(),
            "{:?}",
            gallery().problems()
        );
    }

    #[test]
    fn standard_and_old_keys() {
        let m = main();
        assert_eq!(lookup(&m, &ev(0xffbe, false, false, false)), Some(K::Help));
        assert_eq!(
            lookup(&m, &ev('?' as u32, false, true, false)),
            Some(K::Help)
        );
        assert_eq!(
            lookup(&m, &ev(0xff1b, false, false, false)),
            Some(K::Escape)
        );
        assert_eq!(
            lookup(&m, &ev('q' as u32, true, false, false)),
            Some(K::Quit)
        );
        assert_eq!(
            lookup(&m, &ev('w' as u32, true, false, false)),
            Some(K::CloseTab)
        );
        assert_eq!(
            lookup(&m, &ev('f' as u32, true, false, false)),
            Some(K::Search)
        );
        assert_eq!(
            lookup(&m, &ev('/' as u32, false, false, false)),
            Some(K::PathRoot)
        );
        // The old leniency: Ctrl+Shift+T opens a tab, Ctrl+Down moves.
        assert_eq!(
            lookup(&m, &ev('T' as u32, true, true, false)),
            Some(K::NewTab)
        );
        assert_eq!(lookup(&m, &ev(0xff54, true, false, false)), Some(K::Move));
        assert_eq!(lookup(&m, &ev(0xffff, true, false, false)), Some(K::Trash));
        // Shift is not dropped where it means something else.
        assert_eq!(
            lookup(&m, &ev('N' as u32, true, true, false)),
            Some(K::NewFolder)
        );
        assert_eq!(lookup(&m, &ev('n' as u32, true, false, false)), None);
        assert_eq!(
            lookup(&m, &ev('C' as u32, true, true, false)),
            Some(K::CopyPath)
        );
        assert_eq!(lookup(&m, &ev(0xffff, false, true, false)), Some(K::Delete));
        // Ctrl+Shift+Tab arrives as ISO_Left_Tab.
        assert_eq!(lookup(&m, &ev(0xfe20, true, true, false)), Some(K::NextTab));
        // Shift+Tab, Shift+F2: the key without Shift, as before.
        assert_eq!(
            lookup(&m, &ev(0xfe20, false, true, false)),
            Some(K::OtherPane)
        );
        assert_eq!(lookup(&m, &ev(0xffbf, false, true, false)), Some(K::Rename));
        // Plain letters are not bound: they filter.
        assert_eq!(lookup(&m, &ev('p' as u32, false, false, false)), None);
        let g = gallery();
        assert_eq!(
            lookup(&g, &ev('q' as u32, false, false, false)),
            Some(G::Back)
        );
        assert_eq!(
            lookup(&g, &ev('q' as u32, true, false, false)),
            Some(G::Quit)
        );
        assert_eq!(
            lookup(&g, &ev('w' as u32, false, false, false)),
            Some(G::Wallpaper)
        );
        assert_eq!(
            lookup(&g, &ev('w' as u32, true, false, false)),
            Some(G::Back)
        );
        assert_eq!(
            lookup(&g, &ev('R' as u32, false, true, false)),
            Some(G::Turn)
        );
        assert_eq!(lookup(&g, &ev(0xffc8, false, false, false)), Some(G::Full));
    }

    #[test]
    fn keys_that_worked_before_still_work() {
        let m = main();
        // Ctrl+Alt+letter was Ctrl+letter; Ctrl+Alt+N stays a new file.
        assert_eq!(
            lookup(&m, &ev('t' as u32, true, false, true)),
            Some(K::NewTab)
        );
        assert_eq!(
            lookup(&m, &ev('n' as u32, true, false, true)),
            Some(K::NewFile)
        );
        assert_eq!(
            lookup(&m, &ev('N' as u32, true, true, true)),
            Some(K::NewFile)
        );
        // Alt+Shift+S is Alt+S; Alt+Space previews.
        assert_eq!(
            lookup(&m, &ev('S' as u32, false, true, true)),
            Some(K::FolderSize)
        );
        assert_eq!(lookup(&m, &ev(0x20, false, false, true)), Some(K::Preview));
        // Named keys with more modifiers: Ctrl+Alt+Enter is properties,
        // Ctrl+Alt+Left goes back, Ctrl+Shift+Delete deletes for good,
        // Alt+Shift+Delete too, Ctrl+Shift+F3 compares, Ctrl+Shift+Left
        // extends the selection.
        assert_eq!(lookup(&m, &ev(0xff0d, true, false, true)), Some(K::Props));
        assert_eq!(
            lookup(&m, &ev(0xff51, true, false, true)),
            Some(K::BackForward)
        );
        assert_eq!(lookup(&m, &ev(0xffff, true, true, false)), Some(K::Delete));
        assert_eq!(lookup(&m, &ev(0xffff, false, true, true)), Some(K::Delete));
        assert_eq!(lookup(&m, &ev(0xffc0, true, true, false)), Some(K::Compare));
        assert_eq!(lookup(&m, &ev(0xff51, true, true, false)), Some(K::Move));
        // Ctrl+PgDn is still found (the handler pages when there are files).
        assert_eq!(
            lookup(&m, &ev(0xff56, true, false, false)),
            Some(K::NextTab)
        );
        assert_eq!(lookup(&m, &ev(0xff56, true, true, false)), Some(K::NextTab));
        // Plain Alt+letters stay unbound, as before.
        assert_eq!(lookup(&m, &ev('t' as u32, false, false, true)), None);
    }

    #[test]
    fn help_has_every_section_and_the_notes() {
        let h = help_sections();
        let names: Vec<_> = h.iter().map(|s| s.0).collect();
        assert_eq!(names, ["BROWSE", "FILES", "WINDOW", "GALLERY"]);
        assert!(h[0].1.iter().any(|r| r.0 == "letters"));
        assert!(h[2].1.iter().any(|r| r.0 == "?, F1"));
    }

    #[test]
    fn keys_of_0_13() {
        let m = main();
        assert_eq!(lookup(&m, &ev(0x65, true, false, false)), Some(K::Unpack));
        assert_eq!(
            lookup(&m, &ev(0xffc3, false, true, false)),
            Some(K::MoveAcross)
        );
        assert_eq!(
            lookup(&m, &ev(0xffc3, false, false, false)),
            Some(K::CopyAcross)
        );
        assert_eq!(
            lookup(&m, &ev(0x46, true, true, false)),
            Some(K::SearchContents)
        );
        assert_eq!(lookup(&m, &ev(0x66, true, false, false)), Some(K::Search));
    }
}
