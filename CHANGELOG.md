# Changelog

## 0.12.0 (2026-12-20)

- **Pictures and PDFs in the menu**, through NIRUEDITVIEW 0.7.0 when it is
  installed: "Batch edit pictures…" (NIRUEDITVIEW's batch panel for the
  pictures chosen), "Make one PDF of them" (`nirueditview topdf`) and, on a
  PDF, "Make searchable (OCR)" (`nirueditview ocr`). The originals are never
  changed; the results are new files beside them.

## 0.11.0 (2026-12-12)

Nirufont is NIRUFM's font, with the old fonts as fallback. Built on NIRUKIT
0.11.0.

- **Nirufont.** The text is Nirufont Mono when it is installed (NIRUKIT
  0.11.0 puts it first in the suite's monospace pattern), else JetBrains
  Mono or DejaVu Sans Mono as before; NIRUWM's `font_path` still wins.
- **Nirufont icons in the sidebar and the small views.** With Nirufont
  installed and the NIRUX icons (`icons = "nirux"`, the default), the
  places (`folder-home`, `folder-desktop`, `folder-documents`,
  `folder-downloads`, `folder-music`, `folder-pictures`, `folder-videos`,
  `folder-nextcloud`, `folder-git`, `trash`, `recent`, the drives, servers)
  and the rows of the list and compact views (folders and file types:
  `file-pdf`, `file-image`, `file-video`, `file-audio`, `file-archive`,
  `file-code`, `file-sheet`, `file-doc`, ...) are Nirufont icons in the
  text's colours; the place you are in has the solid drawing in the
  accent colour, folders the accent when it reads well. The icon and
  thumbnail views keep the larger NIRUX icon art and the thumbnails.
  Without Nirufont, or with `icons = "theme"`, every view draws the
  pictures as before. The eject button is Nirufont's `eject` icon.

## 0.10.0 (2026-12-07)

The suite's key standard and look (NIRUKIT 0.6.0, NIRUX roadmap phase 5).

- The keys are one table (`src/keys.rs`, `nirukit::keys::Keymap`) for the
  file view and one for the gallery; the key handlers read them and the key
  sheet is drawn from them, so the sheet and the bindings cannot drift
  apart. The sheet keeps its look (two columns, the same headings).
- `?` opens the key sheet as well as F1 (while a filter is being typed, `?`
  still types). The sheet now also shows `?`, Esc, `/`, Ctrl+A, F5 or
  Ctrl+R and the full screen and back keys of the gallery, and it opens
  over the gallery too.
- Every key works as before, with the leniency NIRUFM always had
  (Ctrl+Shift+T and Ctrl+Alt+T are Ctrl+T, Ctrl+Down moves like Down,
  Ctrl+Alt+Enter is Alt+Enter); Ctrl+PgDn and Ctrl+PgUp still page in a
  folder with files and switch tabs in an empty one, and in the gallery
  every key still reads as before (Ctrl, Shift and Alt are ignored there).
  The only changes are the standard's: in the gallery Ctrl+Q quits and
  Ctrl+W closes the gallery (before they acted as the plain letter:
  closing it and setting the wallpaper), and Shift+Tab also goes to the
  other pane. `/` keeps its NIRUFM meaning (type a path); Ctrl+F is the
  find key of the standard. Ctrl+W keeps closing the tab.
- A keyboard layout change (MappingNotify) is followed at once: keys are
  read with the new layout without a restart.
- HiDPI: the whole window scales by `NIRU_UI_SCALE`, `ui_scale` in
  `~/.config/niruwm/appearance.toml` or `Xft.dpi` (the suite's rule), on
  top of NIRUWM's `font_size`. At scale 1 nothing changes.

## 0.9.0

- Built on the NIRUKIT X layer: the window, presenting frames (MIT-SHM or
  `PutImage`), the clipboard (file lists as `x-special/gnome-copied-files`,
  `text/uri-list` and text, and text from fields), drag and drop both ways
  (XDND version 5) and the drag label window come from the kit. NIRUFM's own
  `src/x.rs` (722 lines) is gone; the event loop stays NIRUFM's.
- Same keys, mouse and look: the 36 golden images (every view and dialog in
  three themes) are identical, pixel for pixel, to 0.8.0.
- Large clipboard contents and drops now go with INCR, so a long list of
  files copied here pastes in other programs (and the other way round).
- A paste request NIRUFM cannot answer (the clipboard emptied by moving cut
  files) is now refused at once instead of left without an answer.
- One behaviour change: a dropped or pasted `file://otherhost/path` now
  gives `/path`; before, `otherhost/path` was taken as a relative path (a
  bug never seen with local file managers).
- Percent escapes in `file://` arguments and bookmarks are decoded byte for
  byte by the kit (a non-UTF-8 name keeps its bytes; a `%` before a
  multi-byte character no longer crashes NIRUFM).
- Tests: `tests/xvfb.sh` takes an optional display number and checks the
  clipboard with another program: files copied and cut here read back with
  xclip as `x-special/gnome-copied-files`, `text/uri-list` and text, with
  the TARGETS list, and a URI list offered by xclip pastes here. Its drag
  between two NIRUFM windows now runs on the kit on both sides; drags
  between an 0.8.0 and an 0.9.0 window were also checked both ways.
- Numbers (othala, median of 21 starts in Xvfb, 40 files): first frame
  36.8 ms before, 36.2 ms now; memory after the first frame 11.5 MB before,
  9.4 MB now (the shared segment is one 1 MiB tile, not the whole window);
  binary 3,015,536 bytes before, 3,056,472 now (1.4 % larger: INCR and the
  general selection code).

## 0.8.0

- Built on NIRUKIT (the shared toolkit of the NIRUX GUI apps): the theme
  files, the built-in base colours, drawing (canvas, images, dashed frames)
  and text (the suite font, mapped instead of read, with direct ASCII tables
  and a cached `fc-match` answer) come from the kit; NIRUFM's own copies of
  `canvas.rs` and `text.rs` are gone and `theme.rs` keeps only the palette
  NIRUFM derives.
- Same look: the new golden images (36: every view and dialog in three
  themes) are identical, pixel for pixel, to 0.7.0.
- Numbers (othala, median of 21 starts): first frame 11.0 ms before, 10.6 ms
  now; memory after the first frame about 11.5 MB, unchanged; binary
  3,052,160 bytes before, 3,015,680 now (1.2 % smaller).
- The window, the clipboard, drag and drop and the event loop are still
  NIRUFM's own (they hold what the kit does not have yet: XDND, file lists
  on the clipboard, the drag label window).
