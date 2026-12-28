# Changelog

## 0.14.4 (2026-12-28)

(0.14.2 and 0.14.3 were tagged but never published: their checks failed in
cleanup after the tests had passed.)

- **Big zip archives unpack whole.** Unpack here stopped after a while on
  zip archives over 4 GB (Zip64), with "invalid zip file with overlapped
  components (possible zip bomb)": Info-ZIP's unzip 6.0 misreads them.
  Zip archives are now unpacked by 7-Zip first, and when a tool fails the
  next one that reads the format tries again from a clean folder (7-Zip,
  bsdtar, then unzip). An error names the tool that gave it.
- **Unpacking shows how far it has come and can be stopped.** The status
  bar shows the percentage as the files are written (it stayed at 0%), and
  Esc stops the unpacking at once and leaves nothing behind ("Unpacking
  cancelled").
- **The space is checked first.** An archive that needs more room than the
  folder's disk has is refused before anything is written, with both sizes.
- Each unpacking has its own hidden work folder, so one left behind by a
  crash never stops the next.
- The end-to-end test's result stands once it prints PASS: a signal or a
  slow unmount met while cleaning up no longer fails it.

## 0.14.1 (2026-12-22)

- **The window comes first, whatever folder it is given.** Started on a
  folder whose server does not answer (an NFS automount, sshfs, gvfs),
  NIRUFM 0.14.0 showed no window at all: it looked at the folder before
  opening. Now a folder on a network file system is not touched before
  the first frame; it is read off the window's thread ("Reading", then "No
  answer"), F5 reads it again when the server is back, and a file given
  there opens its folder once the server answers.
- The same for typing such a path in the path bar (Ctrl+L), Tab completion
  there (left alone on a server), and Recent: items on a server are listed
  by name without asking the server.
- The end-to-end test hangs a server on purpose (sshfs with its
  sftp-server stopped, no root needed) and checks the start folder, Back,
  Ctrl+L, the "Photos on" place, Recent and F5 after the server is back.

## 0.14.0 (2026-12-22)

Photos on the home server.

- **Photos on the server in the side panel.** With NIRUX's
  `~/.config/nirux/media.toml` (`server`, optional `mount` and `photos`)
  the side panel lists "Photos on SERVER". Drawing the panel never touches
  the automount; the folder is read off the window's thread when opened,
  and an offline server shows "No answer". The automount is no longer
  listed as a drive.
- **Shared thumbnails.** A folder's `.sh_thumbnails/{normal,large,x-large}`
  (the freedesktop shared thumbnail repository, named by the MD5 of the
  file name) is used after your own cache: checked against the file's
  time when it has `Thumb::MTime`, never written, never copied. Pictures
  that have one are never thumbnailed here.
- **Thumbnails on screen first.** Work queued for pictures scrolled away
  or in a folder left is dropped and asked for again when they come back
  into view. The `x-large` size (512) is used when pictures are drawn over
  256 pixels (HiDPI, big zoom), `large` over 128, and a smaller shared
  size stands in when the bigger one is missing. Any picture type can take
  a shared thumbnail, even without a system thumbnailer.
- **Network folders never freeze the window.** Any folder on NFS, SMB,
  FUSE (sshfs, gvfs, rclone), 9p, WebDAV or an automount is read off the
  window's thread ("Reading", then "No answer" after 5 seconds), its view
  is chosen when its items are in (no look inside first), and a failed
  automount says "The server does not answer. F5 tries again."
- **Year and month headings** in the icon and thumbnail views for photo
  trees kept as `YEAR/YEAR-MONTH/` ("2024", "March 2024"), when the items
  are grouped by them (a month, or a listing by date). Up and Down move
  across the headings by column.
- **Gallery:** when the photo was taken (EXIF DateTimeOriginal) and, with
  GPS tags, where (`57.7089 N, 11.9746 E`, no lookup) in the title row and
  the info box (I). The next and the previous photo are decoded and fitted
  to the window on two background threads, most wanted first, so stepping
  with the arrow keys or the slideshow is instant; at most three photos
  are kept. A photo still being read from a server shows its thumbnail
  scaled up, the keys never wait for it, and the slideshow waits for the
  next photo instead of showing "LOADING". EXIF is no longer read on the
  window's thread.

## 0.13.0 (2026-12-20)

Servers, archives, two panes and search grow up.

- **Servers in a few keys.** Ctrl+K (or "Connect to server…") lists the
  servers to pick: the ones connected to lately, the hosts of
  `~/.ssh/config` and the devices of your Tailscale network (such as
  `yggdrasil` or `macmini`), each with Tailscale's online or offline mark.
  Up and Down (or a click) take one into the address, Enter or a
  double-click connects. SFTP goes through your own SSH config, keys and
  agent, exactly as `ssh HOST` in a terminal; SMB shares (`smb://host/share`)
  ask for a login when the server wants one. "Add to bookmarks" (Alt+B)
  keeps the server in the side panel once connected.
- **Addresses with a folder** (`sftp://yggdrasil/srv/media`,
  `smb://nas/music/rock`) open that folder, and Ctrl+D in a folder on a
  server bookmarks its address, so the bookmark connects again when the
  server is not mounted.
- **Offline servers are told at once.** Before mounting, NIRUFM checks that
  the server answers (following `~/.ssh/config` aliases; a jump host is
  left to SSH) and says in plain words whether the name is unknown, the
  machine is off or asleep, or the service does not answer, instead of
  waiting for gio's long time-outs. A folder on a server is read off the
  window's thread: the window never freezes, it shows "Reading", then "No
  answer" with what to do (F5 tries again, the side panel disconnects).
  inotify and the free-space line, which could wait on a lost server, are
  skipped there.
- **Server and archive names in the path bar and title:** `niru@yggdrasil
  (sftp) / srv / media` instead of `/run/user/1000/gvfs/sftp:host=...`;
  Backspace at the top of a server stays there.
- **Look inside archives.** Enter (or "Look inside") on a zip, 7z, rar,
  iso or tar (gz, bz2, xz, zst) opens it like a folder, read only: preview,
  gallery, copy out, drag out and F6 to the other pane all work. The path
  bar shows `Downloads / photos.zip / sub`; Backspace at its top goes back
  to the archive with it chosen. Ctrl+E (or "Unpack the whole archive")
  unpacks it beside the archive. Space on an archive previews its listing
  (files, unpacked size) without unpacking. Up to 4 GB unpacked; the look
  is unpacked into `~/.cache/nirufm/archives` and removed when NIRUFM
  closes (leftovers after a day).
- **Pack as…** a dialog with the name and the format: zip, tar.gz, tar.xz,
  tar.zst (the default, small and fast) and 7z (with 7-Zip). Packing and
  unpacking use 7-Zip when there is no bsdtar, so 7z works on every NIRUX
  machine; `.zst` single files and `.tar.zst` unpack too.
- **Two panes:** Shift+F6 moves the selection to the other pane (F6
  copies), and the menu offers copy, move and "Unpack to the other pane".
- **Search the text in files:** Ctrl+Shift+F, or Tab in the search field
  (Ctrl+F) to switch between names and text. Like the name search, case
  and accents do not matter and every word must be on the same line; each
  hit is listed as `folder/file:LINE  the line` with how many more lines
  match. Binary files, files over 50 MB and `.git`, `node_modules` and
  `target` are skipped.
- **Batch rename:** counters with a start and a step (`{n:03:10:5}` gives
  010, 015, 020; `{n::7}` counts from 7), `{taken}` the day a photo was
  taken (EXIF, else the file's day) and `{parent}` the folder's name.
- **Your own menu actions** in `~/.config/nirufm/actions.toml`: a name, a
  command with `%f` (each file), `%F` (all), `%n` (without extension) and
  `%d` (the folder), all quoted for the shell, and `types` (MIME, such as
  `audio/*`) or `extensions` to say where they show; `multiple`,
  `folders` and `terminal` (run in a terminal to see the output). A
  failure shows the last line the command printed.
- **Checksum check:** the SHA-256 in Properties is compared with a
  checksum file beside it (`SHA256SUMS`, `NAME.sha256`, GNU or BSD form)
  and says "✓ matches" or "✗ DIFFERS".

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
