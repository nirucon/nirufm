# NIRUFM

The file manager of the NIRU suite: fast, light and drawn in the NIRU theme.

**Status: beta** · Part of the [NIRUX](https://github.com/nirucon/nirux) suite · [MIT License](LICENSE)

## About

NIRUFM opens in a few hundredths of a second and uses around 15 MB of memory,
so it can be opened and closed as often as a terminal. It draws everything
itself on X11, like NIRUWM and NIRULAUNCHER, so it follows the NIRU theme
exactly and changes with it live, with pixel touches in the NIRUX style.

| | NIRUFM | PCManFM 1.3 |
|---|---|---|
| Window shown (home folder) | 61 ms | 299 ms |
| Memory | 14 MB | 102 MB |

Measured on the same machine in the same X server (Debian 13). A folder of
8,365 files: NIRUFM 67 ms and 16 MB.

## Features

- **Four views:** icons, thumbnails, compact and a detailed list, switched
  with the buttons at the top right or Ctrl+1 to Ctrl+4. Each folder remembers
  its view, zoom and sort; a folder of photos opens as thumbnails.
- **Gallery** for photos and films: film strip, slideshow, full screen, zoom
  and pan, turning, EXIF facts, "set as wallpaper", trash. Enter on a photo or
  Ctrl+G. The next and the previous photo are read and fitted to the window
  in the background, so the arrow keys and the slideshow step at once; a
  photo still on its way from a server shows its thumbnail meanwhile.
- **NIRUX icons:** retro pixel icons from
  [NIRUICONS](https://github.com/nirucon/niruicons) for folders, places,
  drives and the common file types, in the colours of the NIRU theme. A theme
  change recolours them at once. Types the set has no picture for take the
  icon theme's (Papirus) icon in grey. `icons = "theme"` in
  `~/.config/nirufm/config.toml` uses the icon theme alone, in its own
  colours.
- **Nirufont:** the text is Nirufont Mono when it is installed (NIRUX
  installs it), else JetBrains Mono or DejaVu Sans Mono. With Nirufont the
  sidebar's places and the rows of the list and compact views use Nirufont
  icons (folder-home, folder-downloads, trash, recent, the drives, file-pdf,
  file-image, file-archive and the other file types) in the text's colours,
  sharp at any scale; the icon and thumbnail views keep the larger NIRUX
  icon art. Without Nirufont, or with `icons = "theme"`, every view uses the
  pictures.
- **Preview** with Space: pictures, the first page of a PDF, text.
- **Thumbnails** through the freedesktop cache and the system's thumbnailers,
  shared with every other program. A folder's shared thumbnails
  (`.sh_thumbnails`, see below) are used as they are. The pictures on
  screen come first; work for pictures scrolled away is dropped. On HiDPI
  screens and at big zoom the larger sizes (`large`, `x-large`) are used.
- **Photos on the home server:** with NIRUX's `~/.config/nirux/media.toml`
  the side panel lists "Photos on SERVER" (see below). Photo trees kept as
  `YEAR/YEAR-MONTH/` get year and month headings ("2024", "March 2024") in
  the icon and thumbnail views. The gallery shows when a photo was taken
  and, when it has GPS tags, where (as `57.7089 N, 11.9746 E`; nothing is
  looked up on the internet).
- **File operations** on a background thread with progress: copy, move,
  trash (freedesktop trash, restorable), delete, undo, redo, rename. A copy
  is written to a partial file first and nothing is overwritten unasked.
  Ctrl+Z undoes renames, moves, copies, trashing and new items, and
  Ctrl+Shift+Z (or Ctrl+Y) redoes them until something new is done.
- **Names that exist** when pasting, moving or dropping: you choose Replace,
  Keep both (the new one gets " (2)"), Skip or, for a folder onto a folder,
  Merge (asking again for names inside), with "apply to all remaining" for
  the rest. A replaced item goes to the trash only after the new one is
  complete, and Ctrl+Z brings it back.
- **Rename** in place with F2: the name before the extension is selected,
  the field works like any text field (cursor keys, Ctrl+Left and
  Ctrl+Right, Shift to select, a click places the cursor, a double-click
  takes a word, Ctrl+C, Ctrl+X, Ctrl+V and Ctrl+Z) and Tab goes on to the
  next name. A name that exists, is empty or has "/" in it is refused and
  the field stays open; nothing is ever replaced and Ctrl+Z undoes it. The
  path bar (Ctrl+L), search (Ctrl+F) and the Connect form are the same kind
  of field.
- **Batch rename** with F2 on several items: a pattern such as
  `Holiday {n:03}` for the whole name, or find and replace in the names
  (Alt+R makes the find a regex, with `$1` for its groups). `{n}` is a
  running number (`{n:03}` with three digits, `{n:03:10:5}` from 10 in
  steps of 5), `{name}` the old name, `{ext}` its extension, `{date}` its
  date, `{taken}` the day a photo was taken (EXIF) and `{parent}` the
  folder's name. Alt+C changes the case:
  lower, UPPER or Title. A preview shows every old and new name and marks
  the ones that clash with a name that exists or with each other; nothing
  is replaced, and one Ctrl+Z puts all the names back.
- **Type to filter:** typing in a folder keeps only the names that hold
  what you typed, whatever the case or accents ("cafe" finds "Café").
  Backspace takes a letter back, Esc shows everything again, and `/`
  starts typing a path. Enter, F2 and the other keys work on what is left.
- **New items** from the menu on blank space: a folder (Ctrl+Shift+N), an
  empty file (Ctrl+Alt+N) or a copy of any file in `~/Templates` (or the
  folder `XDG_TEMPLATES_DIR` names in `user-dirs.dirs`). The new item opens
  in renaming with its name selected.
- **Clipboard** shared with other file managers, and **drag and drop** in and
  out (XDND), onto folders, places, tabs and the other pane. A label beside
  the pointer says how many files and whether they move or copy, a folder
  held under the pointer opens so the drop can go deeper, the folder scrolls
  when the pointer nears its edge, and Esc cancels.
- **Select with the mouse:** drag a band from blank space, or from beside a
  name, over the files (in the list view it takes whole rows). Ctrl adds to
  the selection, Shift flips what the band covers, Esc puts it back; the
  folder scrolls on when the band reaches its edge.
- **Tabs and two panes** (F3): F6 copies the selection to the other pane,
  Shift+F6 moves it, and the menu also unpacks archives into it. A
  **properties** sheet with Alt+Enter.
- **Search** below a folder: names with Ctrl+F, the text inside the files
  with Ctrl+Shift+F (Tab in the field switches). Case and accents do not
  matter; a text hit is listed as `folder/file:LINE  the line`, with how
  many more lines match. Binary files, files over 50 MB and `.git`,
  `node_modules` and `target` are skipped.
- **Compare two panes** with Shift+F3: items only on one side and files
  that differ in size or time get a mark ("+" only here, an arrow on the
  newer copy), and what the other side lacks is selected, ready for F6,
  which copies the selection to the other pane (asking for names that
  exist).
- **Folder size on demand:** Alt+S (or "Folder size" in the menu, or
  "Count size" in Properties) counts a folder on a thread of its own,
  showing the total as it grows; C or the button stops it, and closing the
  sheet does too. Nothing is counted unless you ask.
- **SHA-256** of a file in Properties: S or the button computes it in the
  background with its progress, and Ctrl+C or "Copy checksum" copies it.
  A checksum file beside it (`SHA256SUMS`, `NAME.sha256`) is compared at
  once: "✓ matches" or "✗ DIFFERS".
- **Permissions** in the properties sheet: boxes for who may read, write
  and run (for a folder: open) the item, applied at once, and X to make a
  file executable in one go. When a change is not possible it says why in
  plain words.
- **Archives:** Enter on a zip, 7z, rar, iso or tar (gz, bz2, xz, zst)
  looks inside it like a folder, read only (preview, gallery, copy and
  drag out work; the path bar shows `Downloads / photos.zip / sub`), and
  Ctrl+E unpacks it. Space previews what is inside without unpacking.
  "Pack as…" makes zip, tar.gz, tar.xz, tar.zst or 7z.
- **Drives:** USB sticks and SD cards mount with a click and eject with ⏏
  (udisks2).
- **Servers:** sftp, smb, ftp and dav through gvfs (Ctrl+K). The form lists
  the servers you used lately, the hosts of `~/.ssh/config` and your
  Tailscale devices with their online state; Up and Down pick one, Enter
  connects. SFTP uses your own SSH config, keys and agent, as in a
  terminal, and opens your home folder there; `sftp://host/folder` and
  `smb://host/share/folder` open that folder. "Add to bookmarks" (Alt+B)
  keeps a server in the side panel, and a bookmark of a server folder
  connects again by itself. A server that is off is told at once, and a
  folder on a slow or lost server is read without freezing the window.
- **Nextcloud:** copy the public or internal link, share, open in the
  browser, and sync badges on items, all through the desktop client.
- **Bookmarks** (the GTK list, shared with other programs): Ctrl+D or "Add to
  bookmarks" on folders; drag them in the side panel to put them in order;
  right-click to move up or down, rename, open in a new tab or remove.
- **Open with** any program for the file type: the menu lists the first
  six, and "Open with…" all of them, with "Always open … files with it" to
  make the choice the default (written to `~/.config/mimeapps.list`, the
  rest of that file kept).
- **Recent** in the side panel: the files and folders other programs
  opened lately (`recently-used.xbel`), read only when you open it.
- **Send to** in the menu: a NIRUSHARE device or all of them, Proton Drive
  (when `niruprodrive` is installed: send the files or copy a public link)
  and a new mail with the files attached (`xdg-email`, or Thunderbird).
  Each entry shows only when its program is there.
- **Your own actions** in the menu, from `~/.config/nirufm/actions.toml`:

  ```toml
  [[action]]
  name = "Convert to MP3"
  command = "ffmpeg -n -i %f %n.mp3"   # %f each file, %F all, %n no extension, %d folder
  types = ["audio/*"]                  # or extensions = ["wav", "flac"]
  multiple = true                      # also folders = true, terminal = true
  ```

  Every value is quoted for the shell, so any file name is safe; a failure
  shows the last line the command printed.
- **Pictures and PDFs** in the menu, through NIRUEDITVIEW when it is
  installed: "Batch edit pictures…" opens its batch panel for the pictures
  chosen (resize, convert, rename, leave out the location, upright), "Make
  one PDF of them" puts the pictures in one PDF beside them, and "Make
  searchable (OCR)" writes a searchable copy of a scanned PDF.
- Also a sound when a long copy ends, and the key sheet on F1 or `?`.

## Network photo folders and shared thumbnails

Folders on network file systems (NFS, SMB, sshfs and other FUSE mounts,
gvfs, automounts) are read off the window's thread: the window never
freezes, it shows "Reading", then "No answer" after 5 seconds, and the
folder appears when the server answers (an automount may take a while the
first time). Nothing in them is watched or measured for free space.

NIRUX's `~/.config/nirux/media.toml` names the home server:

```toml
[media]
server = "nifelheim"        # empty or missing: nothing is shown
mount = "/mnt/nifelheim"    # optional; default /mnt/ + the server's name
photos = ["photos"]         # optional; folders under the mount
```

Each photos folder is a place in the side panel ("Photos on nifelheim").
Drawing the side panel never touches the mount; the folder is read when
you open it, and an offline server shows "No answer".

A server can keep thumbnails beside the photos so no computer has to make
them: the freedesktop shared thumbnail repository,
`FOLDER/.sh_thumbnails/{normal,large,x-large}/MD5.png`, where MD5 is the
MD5 of the file's name (for example `md5("IMG_0001.jpg")`), at most 128,
256 and 512 pixels. NIRUFM looks in your own thumbnail cache first, then
there. A shared thumbnail is used when its `Thumb::MTime` matches the
file's time (or it has none); it is never changed and never copied into
your cache. Only when a picture has no valid one is a thumbnail made, a
few at a time, for the pictures on screen.

## Using it

```text
nirufm [FOLDER]
```

Press F1 or `?` in the window for every key (the sheet is drawn from the
same table the keys are read from). NIRUFM follows the suite's key
standard: `?`/F1 the keys, Esc closes the top layer, Ctrl+Q quits, Ctrl+W
closes the tab (the window with the last one), Ctrl+F finds; `/` keeps
its NIRUFM meaning (type a path from the root). The most used:

| Keys | |
|---|---|
| Enter, double-click | open (photos open in the gallery) |
| Backspace, Alt+Left, Alt+Right | parent, back, forward |
| Ctrl+C, Ctrl+X, Ctrl+V, Delete | copy, cut, paste, trash |
| Ctrl+Z, Ctrl+Shift+Z or Ctrl+Y | undo, redo |
| F2, Ctrl+Shift+N, Ctrl+Alt+N | rename (several: batch rename), new folder, new file |
| letters, Esc | filter the names, show all again |
| Space, Ctrl+G | preview, gallery |
| Ctrl+F, Ctrl+Shift+F, Ctrl+L | search names, search the text in files, type a path |
| Enter on an archive, Ctrl+E | look inside, unpack |
| Ctrl+K, Ctrl+D | connect to a server, bookmark |
| Alt+Enter, Alt+S | properties, folder size |
| Ctrl+T, F3 | new tab, two panes |
| Shift+F3, F6, Shift+F6 | compare the panes, copy or move to the other pane |
| Ctrl+1 to Ctrl+4, Ctrl+wheel | views, zoom |
| F1 or ?, Ctrl+W, Ctrl+Q | the keys, close the tab, quit |

## Building

```sh
cargo build --release
sh tests/xvfb.sh target/release/nirufm [DISPLAY]   # end-to-end test in a private Xvfb
sh tests/server.sh target/release/nirufm sftp://HOST  # a real server, by hand (own gvfs, read only)
```

Needs Rust 1.82 or later. On a HiDPI screen it scales itself by
`NIRU_UI_SCALE`, `ui_scale` in `~/.config/niruwm/appearance.toml` or
`Xft.dpi`, like the rest of the suite. At run time: an X server, fontconfig (`fc-match`),
the shared MIME database and an icon theme for the types the NIRUX set does
not draw. Optional: gdk-pixbuf and
ffmpegthumbnailer (thumbnails), poppler-utils (PDF preview), udisks2 (drives),
gvfs with gvfs-fuse and its sftp and smb backends (servers), ssh, tar,
zstd, xz, zip, unzip, 7-Zip or bsdtar (archives). NIRUX installs all of
them.
