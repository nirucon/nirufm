# Changelog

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
