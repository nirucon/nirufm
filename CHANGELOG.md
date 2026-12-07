# Changelog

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
