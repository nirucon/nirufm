#!/bin/sh
# X11 end-to-end checks in a private Xvfb: first frame, file operations
# (copy, trash, undo, rename) and drag and drop inside a window and between
# two windows, and the clipboard with another program (xclip).
# Usage: tests/xvfb.sh PATH/TO/nirufm [DISPLAY_NUMBER]
set -eu
BIN=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
SB=$(mktemp -d)
PIDS=""
cleanup() { for p in $PIDS; do kill "$p" 2>/dev/null || true; done; if [ -n "${KEEP:-}" ]; then echo "sandbox $SB"; else rm -rf "$SB" 2>/dev/null || true; fi; }
# The test's own result is the exit status, whatever the cleanup meets.
# Once PASS is printed the result stands: a signal, a slow unmount or a
# command that fails while cleaning up (set -e is off there) never turns it
# into a failure.
PASSED=""
trap 'rc=$?; set +e; trap "" INT TERM; [ -n "$PASSED" ] && rc=0; cleanup; exit $rc' EXIT
trap '[ -n "$PASSED" ] && exit 0; exit 1' INT TERM
export HOME=$SB/home XDG_DATA_HOME=$SB/data XDG_CONFIG_HOME=$SB/config XDG_CACHE_HOME=$SB/cache
mkdir -p "$HOME" "$SB/a/photos" "$SB/b" "$XDG_DATA_HOME" "$XDG_CONFIG_HOME"
echo one > "$SB/a/notes.txt"; echo two > "$SB/a/second.txt"
D=:${2:-$((70 + $$ % 20))}
Xvfb "$D" -screen 0 1600x800x24 -nolisten tcp >/dev/null 2>&1 &
PIDS="$PIDS $!"
export DISPLAY=$D
sleep 1
fail() { echo "FAIL: $*" >&2; exit 1; }
k() { xdotool key --delay 60 "$@"; sleep 0.5; }

NIRUFM_TIMING=1 "$BIN" "$SB/a" 2>"$SB/a.err" &
A=$!
PIDS="$PIDS $A"
sleep 1.2
grep -q 'first frame after' "$SB/a.err" || fail "no first frame"
ms=$(sed -n 's/.*after \([0-9]*\)\..*/\1/p' "$SB/a.err")
[ "$ms" -lt 1000 ] || fail "first frame took $ms ms"
rss=$(awk '/VmRSS/ {print $2}' /proc/$A/status)
[ "$rss" -lt 60000 ] || fail "memory $rss kB"
echo "first frame ${ms} ms, ${rss} kB"

# Copy and paste: notes.txt -> "notes (2).txt"; trash it; undo.
k Right ctrl+c ctrl+v
sleep 0.6
[ -f "$SB/a/notes (2).txt" ] || fail "paste did not copy"
k Delete
sleep 0.6
[ ! -e "$SB/a/notes (2).txt" ] && [ -f "$XDG_DATA_HOME/Trash/info/notes (2).txt.trashinfo" ] || fail "trash"
k ctrl+z
sleep 0.6
[ -f "$SB/a/notes (2).txt" ] || fail "undo did not restore"
# Rename the folder with F2.
k Home F2 ctrl+BackSpace
xdotool type --delay 40 "bilder"
k Return
[ -d "$SB/a/bilder" ] || fail "rename"
# A file: the name before ".txt" is selected, so typing replaces just that.
k Right F2
xdotool type --delay 40 "memo"
k Return
[ -f "$SB/a/memo.txt" ] && [ ! -e "$SB/a/notes (2).txt" ] || fail "rename keeps the extension"
k ctrl+z
[ -f "$SB/a/notes (2).txt" ] && [ ! -e "$SB/a/memo.txt" ] || fail "undo of a rename"
# Editing inside the name: End, Left over ".txt", Backspace over " (2)".
k F2 End Left Left Left Left BackSpace BackSpace BackSpace BackSpace
k minus
xdotool type --delay 40 "copy"
k Return
[ -f "$SB/a/notes-copy.txt" ] || fail "cursor keys in the rename field"
k ctrl+z
# A name that exists is refused and the field stays open to correct it.
k F2 ctrl+a
xdotool type --delay 40 "second.txt"
k Return ctrl+a
xdotool type --delay 40 "third.txt"
k Return
[ -f "$SB/a/third.txt" ] && [ "$(cat "$SB/a/second.txt")" = two ] || fail "rename onto an existing name"
k ctrl+z
[ -f "$SB/a/notes (2).txt" ] || fail "undo after a refused name"
# Several at once: find "notes", replace with a number.
k shift+Right F2
xdotool type --delay 40 "notes"
k Tab
xdotool type --delay 40 "{n} day"
k Return
[ -f "$SB/a/01 day (2).txt" ] && [ -f "$SB/a/02 day.txt" ] || fail "batch rename: $(ls "$SB/a")"
k ctrl+z Escape
[ -f "$SB/a/notes (2).txt" ] && [ -f "$SB/a/notes.txt" ] || fail "undo of a batch rename"
echo "file operations ok"

# Drag "notes (2).txt" (second cell) onto the folder: moved inside.
WA=$(xdotool search --sync --onlyvisible --class nirufm | head -1)
xdotool windowmove "$WA" 0 0
sleep 0.3
xdotool mousemove 377 95 mousedown 1
for x in 360 330 300 280 266; do xdotool mousemove $x 95; sleep 0.05; done
sleep 0.2; xdotool mouseup 1; sleep 1
[ -f "$SB/a/bilder/notes (2).txt" ] || fail "internal drag did not move"

# Drag between two windows: copied.
"$BIN" "$SB/b" 2>/dev/null &
PIDS="$PIDS $!"
sleep 1
WB=$(xdotool search --onlyvisible --class nirufm | grep -vx "$WA" | head -1)
[ -n "$WB" ] || fail "second window"
xdotool windowmove "$WB" 800 0; xdotool windowraise "$WA"; sleep 0.5
# Cells after the move: bilder, notes.txt, second.txt
xdotool mousemove 489 95 mousedown 1
for x in 520 700 1000 1200 1350 1400; do xdotool mousemove $x 300; sleep 0.08; done
sleep 0.3; xdotool mouseup 1; sleep 1.2
[ -f "$SB/b/second.txt" ] || fail "drop on the other window"
echo "drag and drop ok"

# The clipboard with another program: files copied (and cut) here are read
# by xclip as x-special/gnome-copied-files, text/uri-list and text; a URI
# list another program offers (only text/uri-list) is pasted here.
if command -v xclip >/dev/null; then
  mkdir -p "$SB/clip/alpha" "$SB/src"
  echo doc > "$SB/clip/doc one.txt"; echo pasted > "$SB/src/from other.txt"
  NIRUFM_PLACES=1 "$BIN" "$SB/clip" 2>"$SB/clip.err" &
  K=$!
  PIDS="$PIDS $K"
  sleep 1.2
  WK=$(xdotool search --pid "$K" | head -1)
  xdotool windowmove "$WK" 0 0; xdotool windowfocus --sync "$WK"; sleep 0.3
  k Right ctrl+c
  got=$(xclip -selection clipboard -o -t TARGETS | tr '\n' ' ')
  [ "$got" = "TARGETS x-special/gnome-copied-files text/uri-list UTF8_STRING STRING " ] || fail "clipboard targets: $got"
  uri="file://$SB/clip/doc%20one.txt"
  got=$(xclip -selection clipboard -o -t x-special/gnome-copied-files)
  [ "$got" = "$(printf 'copy\n%s' "$uri")" ] || fail "gnome-copied-files: $got"
  got=$(xclip -selection clipboard -o -t text/uri-list | od -An -c | tr -s ' ')
  [ "$got" = "$(printf '%s\r\n' "$uri" | od -An -c | tr -s ' ')" ] || fail "uri-list: $got"
  got=$(xclip -selection clipboard -o -t UTF8_STRING)
  [ "$got" = "$SB/clip/doc one.txt" ] || fail "paths as text: $got"
  k ctrl+x
  got=$(xclip -selection clipboard -o -t x-special/gnome-copied-files)
  [ "$got" = "$(printf 'cut\n%s' "$uri")" ] || fail "cut: $got"
  printf 'file://%s\r\n' "$SB/src/from%20other.txt" | xclip -quiet -selection clipboard -t text/uri-list -i >/dev/null 2>&1 &
  X=$!
  PIDS="$PIDS $X"
  sleep 0.5
  k ctrl+v
  sleep 0.6
  [ "$(cat "$SB/clip/from other.txt" 2>/dev/null)" = pasted ] && [ -f "$SB/src/from other.txt" ] || fail "paste of a URI list from xclip: $(ls "$SB/clip")"
  kill "$X" "$K" 2>/dev/null || true
  wait "$K" 2>/dev/null || true
  echo "clipboard with xclip ok"
else
  echo "clipboard with xclip skipped (no xclip)"
fi

# Selecting with the mouse: a band from blank space over three files.
mkdir -p "$SB/c/deep"
for i in 1 2 3 4 5; do echo "$i" > "$SB/c/f$i.txt"; done
NIRUFM_PLACES=1 "$BIN" "$SB/c" 2>"$SB/band.err" &
E=$!
PIDS="$PIDS $E"
sleep 1.2
WE=$(xdotool search --pid "$E" | head -1)
xdotool windowmove "$WE" 0 0; xdotool windowraise "$WE"; sleep 0.5
item() { grep "^item $1 " "$SB/band.err" | tail -1 | awk '{print $3, $4, $5, $6}'; }
sel() { grep '^state ' "$SB/band.err" | tail -1 | awk '{print $2}'; }
# Cells: deep, f1.txt .. f5.txt. From below f1 to the middle of f3.
set -- $(item f1.txt); x1=$1; y1=$2; h1=$4
set -- $(item f3.txt); x3=$(($1 + $3 / 2)); y3=$(($2 + $4 / 2))
[ -n "$x1" ] && [ -n "$x3" ] || fail "items not found: $(tail -3 "$SB/band.err")"
xdotool mousemove $((x1 + 4)) $((y1 + h1 + 40)) mousedown 1
for t in 1 2 3 4 5; do xdotool mousemove $((x1 + 4 + (x3 - x1) * t / 5)) $((y1 + h1 + 40 - (y1 + h1 + 40 - y3) * t / 5)); sleep 0.05; done
sleep 0.2
[ "$(sel)" = 3 ] || fail "band selected $(sel), not 3"
# Esc while drawing puts the selection back (nothing).
xdotool key Escape; sleep 0.3; xdotool mouseup 1; sleep 0.3
[ "$(sel)" = 0 ] || fail "Esc left $(sel) selected"
# Draw it again and let go: three stay selected; Ctrl adds f5.
xdotool mousemove $((x1 + 4)) $((y1 + h1 + 40)) mousedown 1
for t in 1 2 3 4 5; do xdotool mousemove $((x1 + 4 + (x3 - x1) * t / 5)) $((y1 + h1 + 40 - (y1 + h1 + 40 - y3) * t / 5)); sleep 0.05; done
xdotool mouseup 1; sleep 0.3
[ "$(sel)" = 3 ] || fail "band kept $(sel), not 3"
set -- $(item f5.txt); x5=$(($1 + $3 / 2)); y5=$(($2 + $4 / 2)); b5=$(($2 + $4 + 30))
xdotool keydown ctrl mousemove "$x5" "$b5" mousedown 1
xdotool mousemove $((x5 + 20)) $((b5 - 10)); sleep 0.05; xdotool mousemove "$x5" "$y5"; sleep 0.2
xdotool mouseup 1 keyup ctrl; sleep 0.3
[ "$(sel)" = 4 ] || fail "Ctrl band made $(sel), not 4"
# A click on blank space clears it.
xdotool mousemove $((x1 + 4)) $((y1 + h1 + 60)) click 1; sleep 0.3
[ "$(sel)" = 0 ] || fail "a click left $(sel) selected"
echo "band ok"

# A folder held under a drag opens; the drop lands inside it.
set -- $(item f2.txt); fx=$(($1 + $3 / 2)); fy=$(($2 + $4 / 3))
set -- $(item deep); dx=$(($1 + $3 / 2)); dy=$(($2 + $4 / 3))
xdotool mousemove "$fx" "$fy" mousedown 1
for t in 1 2 3 4 5 6; do xdotool mousemove $((fx + (dx - fx) * t / 6)) "$fy"; sleep 0.05; done
xdotool mousemove "$dx" "$dy"; sleep 1.4
grep '^state ' "$SB/band.err" | tail -1 | grep -q "dir $SB/c/deep" || fail "the held folder did not open"
xdotool mousemove $((dx + 30)) $((dy + 200)); sleep 0.3; xdotool mouseup 1; sleep 1
[ -f "$SB/c/deep/f2.txt" ] && [ ! -e "$SB/c/f2.txt" ] || fail "drop after opening the folder"
echo "spring folder ok"

# Many files in the list view: a band from beside a name, held below the
# window, scrolls on and takes in rows that were out of sight.
mkdir -p "$SB/many"
i=0; while [ $i -lt 200 ]; do : > "$SB/many/file$(printf %03d $i)"; i=$((i + 1)); done
NIRUFM_PLACES=1 "$BIN" "$SB/many" 2>"$SB/many.err" &
M=$!
PIDS="$PIDS $M"
sleep 1.2
WM=$(xdotool search --pid "$M" | head -1)
xdotool windowmove "$WM" 0 0; xdotool windowraise "$WM"; sleep 0.4
xdotool key ctrl+4; sleep 0.5
grep "^item file000 " "$SB/many.err" | tail -1 > "$SB/row"
read -r _ _ rx ry rw rh < "$SB/row"
[ -n "$rx" ] || fail "list rows not found"
bx=$((rx + rw * 2 / 5)); by=$((ry + rh / 2))
xdotool mousemove "$bx" "$by" mousedown 1
geo=$(xdotool getwindowgeometry "$WM" | sed -n 's/.*Geometry: \([0-9]*\)x\([0-9]*\).*/\2/p')
for y in $((by + 20)) $((by + 60)) $((geo - 20)) $((geo + 10)); do xdotool mousemove "$bx" "$y"; sleep 0.05; done
sleep 1.5
n=$(grep '^state ' "$SB/many.err" | tail -1 | awk '{print $2}')
xdotool mouseup 1; sleep 0.3
[ "$n" -gt 60 ] || fail "edge scrolling took in only $n rows"
echo "band with scrolling ok ($n rows)"

# Bookmarks are put in order by dragging them in the side panel.
mkdir -p "$XDG_CONFIG_HOME/gtk-3.0"
printf 'file://%s Bravo\nfile://%s Alpha\nfile://%s/photos Photos\n' "$SB/b" "$SB/a" "$SB/a" > "$XDG_CONFIG_HOME/gtk-3.0/bookmarks"
NIRUFM_PLACES=1 "$BIN" "$SB/b" 2>"$SB/c.err" &
C=$!
PIDS="$PIDS $C"
sleep 1.2
WC=$(xdotool search --pid "$C" | head -1)
xdotool windowmove "$WC" 0 0; xdotool windowraise "$WC"; sleep 0.5
row() { grep "^place $1 " "$SB/c.err" | tail -1 | awk '{print $3, $4}'; }
set -- $(row Photos); px=$1; py=$2
set -- $(row Bravo); by=$2
[ -n "$px" ] && [ -n "$by" ] || fail "bookmark rows not found: $(tail -5 "$SB/c.err")"
xdotool mousemove "$px" "$py" mousedown 1
y=$py; while [ "$y" -gt "$by" ]; do y=$((y - 8)); xdotool mousemove "$px" "$y"; sleep 0.03; done
xdotool mousemove "$px" "$by"; sleep 0.2; xdotool mouseup 1; sleep 0.6
first=$(head -1 "$XDG_CONFIG_HOME/gtk-3.0/bookmarks")
[ "$first" = "file://$SB/a/photos Photos" ] || fail "drag did not reorder: $(cat "$XDG_CONFIG_HOME/gtk-3.0/bookmarks")"
[ "$(wc -l < "$XDG_CONFIG_HOME/gtk-3.0/bookmarks")" = 3 ] || fail 'a bookmark was lost'
# A click without moving still opens the bookmark.
set -- $(row Alpha)
xdotool mousemove "$1" "$2" click 1; sleep 0.6
grep -q "^place " "$SB/c.err" || fail 'no rows'
echo "bookmark order ok"

# Text fields: the path bar completes with Tab and edits like any field;
# a click places the cursor; the search field takes Home and typing.
mkdir -p "$SB/t/alpha/inner" "$SB/t/beta"
echo new > "$SB/t/a.txt"; echo old > "$SB/t/beta/a.txt"
NIRUFM_PLACES=1 "$BIN" "$SB/t" 2>"$SB/t.err" &
T=$!
PIDS="$PIDS $T"
sleep 1.2
WT=$(xdotool search --pid "$T" | head -1)
xdotool windowmove "$WT" 0 0; xdotool windowfocus --sync "$WT"; sleep 0.3
field() { grep "^field $1 " "$SB/t.err" | tail -1; }
state() { grep '^state ' "$SB/t.err" | tail -1; }
k ctrl+l End
xdotool type --delay 40 "/al"
k Tab
xdotool type --delay 40 "inn"
k Tab Return
state | grep -q "dir $SB/t/alpha/inner\$" || fail "path bar: $(state)"
k ctrl+l
set -- $(field Path); fx=$3; fy=$4
xdotool mousemove $((fx + 30)) $((fy + 8)) click 1; sleep 0.4
c=$(field Path | sed 's/.* cursor \([0-9]*\) anchor \([0-9]*\) .*/\1 \2/')
set -- $c
[ "$1" = "$2" ] && [ "$1" -gt 0 ] && [ "$1" -lt 10 ] || fail "a click in the path bar: $(field Path)"
k Escape BackSpace BackSpace ctrl+f
xdotool type --delay 40 "nn"
k Home i
field Search | grep -q 'text inn$' || fail "search field: $(field Search)"
sleep 0.5
state | grep -q '^state 0 selected 0 ' && fail "search found nothing"
k Escape
echo "text fields ok"

# A name that exists: asked, and Replace, Keep both, Skip (a click) and
# Esc do what they say; the replaced file comes back with Ctrl+Z.
asked() { grep -c "^ask a.txt " "$SB/t.err" || true; }
k End ctrl+c ctrl+l
xdotool type --delay 30 "$SB/t/beta"
k Return
n=$(asked)
k ctrl+v
[ "$(asked)" -gt "$n" ] || fail "no question for a name that exists"
k r
sleep 0.5
[ "$(cat "$SB/t/beta/a.txt")" = new ] || fail "replace"
ls "$XDG_DATA_HOME/Trash/files" | grep -q '^a.txt' || fail "the replaced file is not in the trash"
k ctrl+z
sleep 0.5
[ "$(cat "$SB/t/beta/a.txt")" = old ] || fail "undo of a replace"
k ctrl+v k
sleep 0.5
[ "$(cat "$SB/t/beta/a (2).txt")" = new ] || fail "keep both"
k ctrl+v
set -- $(grep '^answer Skip ' "$SB/t.err" | tail -1)
xdotool mousemove "$3" "$4" click 1; sleep 0.5
[ ! -e "$SB/t/beta/a (3).txt" ] && [ "$(cat "$SB/t/beta/a.txt")" = old ] || fail "skip"
k ctrl+v Escape
sleep 0.5
[ "$(ls "$SB/t/beta" | wc -l)" = 2 ] || fail "Esc in the question: $(ls "$SB/t/beta")"
echo "name conflicts ok"

# New items: an empty file (Ctrl+Alt+N) and one from ~/Templates (the menu
# on blank space), each straight into renaming with its stem selected.
mkdir -p "$HOME/Templates"; echo Dear > "$HOME/Templates/Letter.txt"
k ctrl+alt+n
xdotool type --delay 40 "todo"
k Return
[ -f "$SB/t/beta/todo" ] || fail "new empty file: $(ls "$SB/t/beta")"
xdotool mousemove 700 600 click 3; sleep 0.4
k Down Down Down Down Return
field Rename | grep -q 'cursor 6 anchor 0 text Letter.txt$' || fail "template rename: $(field Rename)"
xdotool type --delay 40 "Memo"
k Return
[ "$(cat "$SB/t/beta/Memo.txt")" = Dear ] || fail "new from a template: $(ls "$SB/t/beta")"
k ctrl+z
sleep 0.5
[ -f "$SB/t/beta/Letter.txt" ] && [ ! -e "$SB/t/beta/Memo.txt" ] || fail "undo of the name"
k ctrl+z
sleep 0.5
[ ! -e "$SB/t/beta/Letter.txt" ] || fail "undo of a new file"
echo "new items ok"

# Redo: Ctrl+Shift+Z and Ctrl+Y do again what Ctrl+Z took back; a new
# action in between clears what could be redone.
k ctrl+shift+z
sleep 0.5
[ -f "$SB/t/beta/Letter.txt" ] || fail "redo of a new file"
k ctrl+y
sleep 0.5
[ -f "$SB/t/beta/Memo.txt" ] && [ ! -e "$SB/t/beta/Letter.txt" ] || fail "redo of a name"
k ctrl+z
sleep 0.5
[ -f "$SB/t/beta/Letter.txt" ] || fail "undo after redo"
k ctrl+alt+n Escape ctrl+y
sleep 0.5
[ -f "$SB/t/beta/Letter.txt" ] && [ ! -e "$SB/t/beta/Memo.txt" ] || fail "redo after a new action"
echo "redo ok"

# Open with: the list of programs; one opens the file and, with "always"
# ticked, becomes the default in mimeapps.list (the rest of it kept).
mkdir -p "$XDG_DATA_HOME/applications"
printf "[Desktop Entry]\nType=Application\nName=Zz Test Editor\nExec=cp %%f $SB/opened\nMimeType=text/plain;\n" > "$XDG_DATA_HOME/applications/zz-test.desktop"
printf '# keep me\n[Added Associations]\nimage/png=x.desktop;\n' > "$XDG_CONFIG_HOME/mimeapps.list"
echo x > "$SB/t/beta/zz.txt"
sleep 0.5
k End Menu
set -- $(grep '^menuitem Open with… ' "$SB/t.err" | tail -1)
[ -n "${4:-}" ] || fail "no Open with… in the menu"
xdotool mousemove "$4" "$5" click 1; sleep 0.5
set -- $(grep '^program zz-test.desktop ' "$SB/t.err" | tail -1)
[ -n "${3:-}" ] || fail "the program is not in the list"
xdotool mousemove "$3" "$4" click 1; sleep 0.3
k space Return
sleep 0.5
[ "$(cat "$SB/opened" 2>/dev/null)" = x ] || fail "Open with did not open"
grep -q '^text/plain=zz-test.desktop;$' "$XDG_CONFIG_HOME/mimeapps.list" || fail "no default: $(cat "$XDG_CONFIG_HOME/mimeapps.list")"
grep -q '^# keep me$' "$XDG_CONFIG_HOME/mimeapps.list" && grep -q '^image/png=x.desktop;$' "$XDG_CONFIG_HOME/mimeapps.list" || fail "mimeapps.list lost lines"
echo "open with ok"

# Permissions in Properties: X makes a file executable, a click flips one
# box; a file of another owner says why it cannot change.
echo 'echo hi' > "$SB/t/beta/run.sh"; chmod 644 "$SB/t/beta/run.sh"
sleep 0.5
xdotool type --delay 40 "run"
k alt+Return x
[ "$(stat -c %a "$SB/t/beta/run.sh")" = 755 ] || fail "executable: $(stat -c %a "$SB/t/beta/run.sh")"
set -- $(grep '^perm 8 ' "$SB/t.err" | tail -1)
xdotool mousemove "$3" "$4" click 1; sleep 0.4
[ "$(stat -c %a "$SB/t/beta/run.sh")" = 754 ] || fail "a click on others run: $(stat -c %a "$SB/t/beta/run.sh")"
k Escape
if [ "$(id -u)" != 0 ] && [ "$(stat -c %u /etc/hostname 2>/dev/null)" = 0 ]; then
  k ctrl+l ctrl+a
  xdotool type --delay 30 "/etc"
  k Return
  xdotool type --delay 40 "hostname"
  k alt+Return space
  grep '^propsnote ' "$SB/t.err" | tail -1 | grep -q 'Only the owner' || fail "no plain error: $(grep '^propsnote' "$SB/t.err" | tail -1)"
  k Escape
fi
echo "permissions ok"
# Type to filter: letters keep the names that hold them (case and accents
# do not matter), Backspace takes one back, Esc shows all, "/" types a path.
mkdir -p "$SB/f/sub" "$SB/fake"
for n in Älg.txt alpha.txt beta.txt café.md; do echo "$n" > "$SB/f/$n"; done
# Stand-ins for the programs "Send to" runs: they write down how they were called.
for tool in niruprodrive xdg-email; do
  printf '#!/bin/sh\necho "$@" >> "%s/%s.log"\n' "$SB" "$tool" > "$SB/fake/$tool"
done
printf '#!/bin/sh\nif [ "$1" = devices ]; then echo %s; exit 0; fi\necho "$@" >> "%s/nirushare.log"\n' \
  "'[{\"host\": \"laptop\", \"online\": true}, {\"host\": \"desk\", \"online\": true}]'" "$SB" > "$SB/fake/nirushare"
# No Tailscale devices: the server list holds only the test's own host.
printf '#!/bin/sh\necho "{}"\n' > "$SB/fake/tailscale"
chmod +x "$SB/fake/"*
PATH="$SB/fake:$PATH" NIRUFM_PLACES=1 "$BIN" "$SB/f" 2>"$SB/f.err" &
F=$!
PIDS="$PIDS $F"
sleep 1.2
WF=$(xdotool search --pid "$F" | head -1)
xdotool windowmove "$WF" 0 0; xdotool windowfocus --sync "$WF"; sleep 0.3
fstate() { grep '^state ' "$SB/f.err" | tail -1; }
shown() { fstate | awk '{print $4}'; }
xdotool type --delay 60 "alg"; sleep 0.4
[ "$(shown)" = 1 ] || fail "filter alg: $(fstate)"
k BackSpace
[ "$(shown)" = 2 ] || fail "Backspace in the filter: $(fstate)"
k Escape
[ "$(shown)" = 5 ] || fail "Esc did not clear the filter: $(fstate)"
xdotool type --delay 60 "CAFE"; sleep 0.4
[ "$(shown)" = 1 ] && [ "$(fstate | awk '{print $2}')" = 1 ] || fail "filter CAFE: $(fstate)"
k Escape slash
grep '^field Path ' "$SB/f.err" | tail -1 | grep -q 'text /$' || fail "/ does not type a path"
k Escape BackSpace
fstate | grep -q "dir $SB\$" || fail "Backspace with no filter: $(fstate)"
k alt+Left
fstate | grep -q "dir $SB/f\$" || fail "back: $(fstate)"
echo "type to filter ok"

# Folder size on demand (Alt+S) and the SHA-256 in Properties, copied.
want=$(find "$SB/f" -type f -exec stat -c %s {} + | awk '{s += $1} END {print s}')
k alt+s
sleep 0.5
grep '^propssize ' "$SB/f.err" | tail -1 | grep -q "^propssize $want files 4 folders 2 done true stopped false" || fail "folder size: $(grep '^propssize' "$SB/f.err" | tail -1), want $want"
k Escape
n1=$(grep -c '^propssize ' "$SB/f.err")
xdotool type --delay 60 "beta"; sleep 0.3
k alt+Return
[ "$(grep -c '^propssize ' "$SB/f.err")" = "$n1" ] || fail "a size was counted without asking"
k s
sleep 0.6
sum=$(sha256sum "$SB/f/beta.txt" | cut -d' ' -f1)
grep '^propssha ' "$SB/f.err" | tail -1 | grep -q "^propssha $sum\$" || fail "checksum: $(grep '^propssha' "$SB/f.err" | tail -1)"
k ctrl+c Escape Escape ctrl+l ctrl+v
grep '^field Path ' "$SB/f.err" | tail -1 | grep -q "text $sum\$" || fail "the checksum was not copied: $(grep '^field Path' "$SB/f.err" | tail -1)"
k Escape
echo "folder size and checksum ok"

# Send to: Proton Drive and mail only when their programs are there;
# NIRUSHARE to one device or all of them.
xdotool type --delay 60 "alpha"; sleep 0.3
menu_click() {
  k Menu
  set -- $(grep "^menuitem $1 [0-9]* [0-9]*\$" "$SB/f.err" | tail -1 | awk '{print $(NF-1), $NF}')
  [ -n "${2:-}" ] || fail "no menu entry: $(grep '^menuitem' "$SB/f.err" | tail -3)"
  xdotool mousemove "$1" "$2" click 1; sleep 0.6
}
menu_click "Send to Proton Drive"
grep -qx "upload $SB/f/alpha.txt" "$SB/niruprodrive.log" || fail "Proton Drive: $(cat "$SB/niruprodrive.log")"
menu_click "Copy Proton Drive link"
grep -qx "link $SB/f/alpha.txt" "$SB/niruprodrive.log" || fail "Proton Drive link: $(cat "$SB/niruprodrive.log")"
menu_click "Send by email"
grep -qx -- "--attach $SB/f/alpha.txt" "$SB/xdg-email.log" || fail "mail: $(cat "$SB/xdg-email.log")"
menu_click "Send to all my devices"
grep -qx -- "send --all --file $SB/f/alpha.txt" "$SB/nirushare.log" || fail "all devices: $(cat "$SB/nirushare.log")"
menu_click "Send to laptop"
grep -qx -- "send --to laptop --file $SB/f/alpha.txt" "$SB/nirushare.log" || fail "one device: $(cat "$SB/nirushare.log")"
k Escape
echo "send to ok"

# Batch rename: a pattern with a padded number, a regex with a group and
# a change of case, each one Ctrl+Z; a name that exists is refused.
mkdir -p "$SB/r"
for i in 1 2 3; do echo "$i" > "$SB/r/IMG_$i.jpg"; done
echo t > "$SB/r/Trip 01.jpg"
k ctrl+l ctrl+a
xdotool type --delay 30 "$SB/r"
k Return
k Home shift+Right shift+Right F2 Tab
xdotool type --delay 40 "Holiday {n:03}"
k Return
[ -f "$SB/r/Holiday 001.jpg" ] && [ -f "$SB/r/Holiday 003.jpg" ] && [ ! -e "$SB/r/IMG_2.jpg" ] || fail "pattern rename: $(ls "$SB/r")"
k ctrl+z
[ -f "$SB/r/IMG_1.jpg" ] && [ -f "$SB/r/IMG_3.jpg" ] && [ ! -e "$SB/r/Holiday 001.jpg" ] || fail "undo of a pattern rename: $(ls "$SB/r")"
k Home shift+Right shift+Right F2 alt+r
xdotool type --delay 40 'IMG_(\d)'
k Tab
xdotool type --delay 40 'Pic-$1'
k alt+c alt+c Return
[ -f "$SB/r/PIC-1.jpg" ] && [ -f "$SB/r/PIC-3.jpg" ] || fail "regex and case: $(ls "$SB/r")"
k ctrl+z
[ -f "$SB/r/IMG_1.jpg" ] && [ ! -e "$SB/r/PIC-1.jpg" ] || fail "undo of a regex rename: $(ls "$SB/r")"
k Home shift+Right F2 Tab
xdotool type --delay 40 "Trip {n}"
k Return
grep -q '^batch IMG_1.jpg -> Trip 01.jpg problem$' "$SB/f.err" || fail "the name that exists is not flagged"
[ -f "$SB/r/IMG_1.jpg" ] && [ "$(cat "$SB/r/Trip 01.jpg")" = t ] || fail "a name that exists was replaced: $(ls "$SB/r")"
k Escape
echo "batch rename ok"

# Recent: the files of recently-used.xbel that are still there.
printf '<?xml version="1.0"?>\n<xbel version="1.0">\n<bookmark href="file://%s/f/beta.txt" modified="2026-01-02T00:00:00Z"/>\n<bookmark href="file://%s/gone.txt" modified="2026-01-03T00:00:00Z"/>\n</xbel>\n' "$SB" "$SB" > "$XDG_DATA_HOME/recently-used.xbel"
set -- $(grep '^place Recent ' "$SB/f.err" | tail -1)
xdotool mousemove "$3" "$4" click 1; sleep 0.6
[ "$(shown)" = 1 ] && grep -q '^item beta.txt ' "$SB/f.err" || fail "Recent: $(fstate)"
echo "recent ok"

# Compare two panes (Shift+F3): what is only on one side and the newer
# copy are selected; F6 copies them across.
mkdir -p "$SB/L" "$SB/R"
echo same > "$SB/L/a.txt"; cp -p "$SB/L/a.txt" "$SB/R/a.txt"
echo l > "$SB/L/only-l.txt"; echo r > "$SB/R/only-r.txt"
echo new > "$SB/L/new.txt"; echo old > "$SB/R/new.txt"; touch -d 2020-01-01 "$SB/R/new.txt"
k ctrl+l ctrl+a
xdotool type --delay 30 "$SB/L"
k Return F3 Tab ctrl+l ctrl+a
xdotool type --delay 30 "$SB/R"
k Return shift+F3
grep '^compare ' "$SB/f.err" | tail -1 | grep -q '^compare 2 2$' || fail "compare: $(grep '^compare' "$SB/f.err" | tail -1)"
fstate | grep -q "^state 1 selected 3 dir $SB/R\$" || fail "right pane selection: $(fstate)"
k Tab
fstate | grep -q "^state 2 selected 3 dir $SB/L\$" || fail "left pane selection: $(fstate)"
k F6
sleep 0.6
k r
sleep 0.6
[ "$(cat "$SB/R/new.txt")" = new ] && [ -f "$SB/R/only-l.txt" ] || fail "copy across: $(ls "$SB/R")"
grep '^compare ' "$SB/f.err" | tail -1 | grep -q '^compare 0 1$' || fail "compare after the copy: $(grep '^compare' "$SB/f.err" | tail -1)"
k shift+F3
echo "compare ok"

# Move across (Shift+F6), with the panes still there.
echo mv > "$SB/L/mv.txt"
k F5
xdotool type --delay 60 "mv.t"; sleep 0.4
k shift+F6
sleep 0.6
[ -f "$SB/R/mv.txt" ] && [ ! -e "$SB/L/mv.txt" ] || fail "move across: $(ls "$SB/L") / $(ls "$SB/R")"
k Escape F3
echo "move across ok"

# Archives: Enter looks inside (read only), Ctrl+E unpacks, Backspace goes
# back to the archive's folder; Pack as… makes another format.
mkdir -p "$SB/z/src/inner"
echo a > "$SB/z/src/inner/a.txt"; echo b > "$SB/z/src/b.txt"
(cd "$SB/z/src" && tar -czf ../pack.tar.gz inner b.txt)
rm -r "$SB/z/src"
printf 'title\nwe meet at midsommar by the lake\nnothing\n' > "$SB/z/notes.md"
echo data > "$SB/z/x.iso"
echo "$(sha256sum "$SB/z/x.iso" | cut -d' ' -f1)  x.iso" > "$SB/z/SHA256SUMS"
k ctrl+l ctrl+a
xdotool type --delay 30 "$SB/z"
k Return
xdotool type --delay 60 "pack"; sleep 0.3
k Return
sleep 1.2
fstate | grep -q "selected 2 dir $XDG_CACHE_HOME/nirufm/archives/" || fail "look inside: $(fstate)"
k ctrl+shift+n
grep '^message ' "$SB/f.err" | tail -1 | grep -q 'cannot be changed' || fail "a new folder in an archive: $(grep '^message' "$SB/f.err" | tail -1)"
k ctrl+e
sleep 1
[ "$(cat "$SB/z/pack/inner/a.txt")" = a ] || fail "unpack from inside: $(ls -R "$SB/z")"
k BackSpace
fstate | grep -q "dir $SB/z\$" || fail "up from an archive: $(fstate)"
xdotool type --delay 60 "notes"; sleep 0.3
menu_click "Pack as…"
grep '^pack ' "$SB/f.err" | tail -1 | grep -q '^pack notes ' || fail "pack dialog: $(grep '^pack ' "$SB/f.err" | tail -1)"
xdotool type --delay 40 "bundle"
k Return
sleep 1
ls "$SB/z"/bundle.* >/dev/null 2>&1 || fail "pack as: $(ls "$SB/z")"
k Escape
echo "archives ok"

# Searching the text in files (Ctrl+Shift+F); Tab goes back to names.
k ctrl+shift+f
xdotool type --delay 40 "MIDSOMMAR lake"
sleep 1
grep -q '^item notes.md:2  we meet at midsommar by the lake ' "$SB/f.err" || fail "text search: $(grep '^item' "$SB/f.err" | tail -2)"
k Tab
sleep 0.8
[ "$(shown)" = 0 ] || fail "names search: $(fstate)"
k Escape
echo "text search ok"

# Your own menu actions (~/.config/nirufm/actions.toml), quoted for sh.
mkdir -p "$XDG_CONFIG_HOME/nirufm"
printf '[[action]]\nname = "Note it"\ncommand = "echo %%f >> %s/act.log"\nextensions = ["md"]\n' "$SB" > "$XDG_CONFIG_HOME/nirufm/actions.toml"
xdotool type --delay 60 "notes"; sleep 0.3
menu_click "Note it"
sleep 0.5
grep -qx "$SB/z/notes.md" "$SB/act.log" || fail "user action: $(cat "$SB/act.log" 2>&1)"
k Escape
echo "user actions ok"

# The checksum is checked against SHA256SUMS beside the file.
xdotool type --delay 60 "x.iso"; sleep 0.3
k alt+Return s
sleep 0.6
grep -q '^propscheck ✓ matches SHA256SUMS$' "$SB/f.err" || fail "checksum file: $(grep '^props' "$SB/f.err" | tail -2)"
k Escape Escape
echo "checksum file ok"

# Servers: ~/.ssh/config hosts are offered; an address nothing answers
# on is told at once.
mkdir -p "$HOME/.ssh"
printf 'Host testbox\n  HostName 127.0.0.1\n  Port 1\n' > "$HOME/.ssh/config"
k ctrl+k
grep -q '^server testbox sftp://testbox SSH$' "$SB/f.err" || fail "server list: $(grep '^server' "$SB/f.err" | tail -2)"
k Down Return
sleep 1.5
grep '^message ' "$SB/f.err" | tail -1 | grep -q 'nothing answers on port 1' || fail "offline server: $(grep '^message' "$SB/f.err" | tail -1)"
echo "servers ok"

# Photos with shared thumbnails (.sh_thumbnails, as a server makes them):
# shown as they are, in their own colours, without a thumbnailer and
# without a file in the personal cache; year and month headings.
P=$SB/p/photos/2024
mkdir -p "$P/2024-03" "$P/2024-04"
python3 - "$P" <<'PY'
import hashlib, os, struct, sys, zlib
root = sys.argv[1]
def chunk(kind, body):
    c = kind + body
    return struct.pack(">I", len(body)) + c + struct.pack(">I", zlib.crc32(c) & 0xffffffff)
def png(path, w, h, rgb, text):
    raw = b"".join(b"\0" + bytes(rgb) * w for _ in range(h))
    out = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
    for k, v in text:
        out += chunk(b"tEXt", k.encode() + b"\0" + v.encode())
    out += chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b"")
    open(path, "wb").write(out)
colours = {"2024-03": (220, 30, 40), "2024-04": (30, 200, 60)}
for month, n in (("2024-03", 6), ("2024-04", 2)):
    d = os.path.join(root, month)
    for i in range(n):
        name = "IMG_%04d.jpg" % i
        f = os.path.join(d, name)
        open(f, "wb").write(b"not really a jpeg")
        os.utime(f, (1700000000, 1700000000))
        md5 = hashlib.md5(name.encode()).hexdigest()
        for flavour, w in (("normal", 128), ("large", 256), ("x-large", 512)):
            t = os.path.join(d, ".sh_thumbnails", flavour)
            os.makedirs(t, exist_ok=True)
            # The last one has no Thumb::MTime: still valid.
            text = [("Thumb::URI", name), ("Thumb::Size", "17"), ("Thumb::Mimetype", "image/jpeg")]
            if i < n - 1:
                text.append(("Thumb::MTime", "1700000000"))
            png(os.path.join(t, md5 + ".png"), w, w * 3 // 4, colours[month], text)
PY
rm -rf "$XDG_CACHE_HOME/thumbnails"
# The windows before could cover this one's pictures (no window manager).
kill $F 2>/dev/null || true
NIRUFM_PLACES=1 "$BIN" "$P" 2>"$SB/p.err" &
G=$!
PIDS="$PIDS $G"
sleep 1.2
WG=$(xdotool search --pid "$G" | head -1)
xdotool windowmove "$WG" 0 0; xdotool windowraise "$WG"; xdotool windowfocus --sync "$WG"; sleep 0.3
grep '^sections ' "$SB/p.err" | tail -1 | grep -qx 'sections 2024' || fail "year heading: $(grep '^sections' "$SB/p.err" | tail -1)"
k Return
sleep 1.5
grep '^sections ' "$SB/p.err" | tail -1 | grep -qx 'sections March 2024' || fail "month heading: $(grep '^sections' "$SB/p.err" | tail -1)"
pixel() { import -window root -crop "1x1+$1+$2" -depth 8 txt:- | sed -n 's/.*#\([0-9A-F]\{6\}\).*/\1/p'; }
xdotool mousemove 1590 790
sleep 0.5
for name in IMG_0000.jpg IMG_0005.jpg; do
  set -- $(grep "^item $name " "$SB/p.err" | tail -1 | awk '{print $3, $4, $5, $6}')
  [ -n "${4:-}" ] || fail "no item $name"
  c=$(pixel $(($1 + $3 / 2)) $(($2 + $4 * 2 / 5)))
  [ "$c" = DC1E28 ] || { import -window root "$SB/shared.png"; fail "shared thumbnail of $name not shown: $c at $1 $2 $3 $4 ($(grep '^state ' "$SB/p.err" | tail -1))"; }
done
[ -z "$(find "$XDG_CACHE_HOME/thumbnails" -type f 2>/dev/null)" ] || fail "personal thumbnails made: $(find "$XDG_CACHE_HOME/thumbnails" -type f)"
echo "shared thumbnails ok"

# A server that hangs (sshfs whose sftp-server is stopped; no root needed):
# the window comes first and stays usable, the folder is read off its
# thread, and F5 reads it once the server is back. Skipped without sshfs.
SFTP=$(ls /usr/lib/openssh/sftp-server /usr/lib/sftp-server /usr/libexec/sftp-server 2>/dev/null | head -1)
if command -v sshfs >/dev/null && [ -n "$SFTP" ] && [ -e /dev/fuse ]; then
  H=$SB/hang; mkdir -p "$H/src/photos/2024" "$H/mnt"
  echo x > "$H/src/photos/2024/a.txt"
  printf '#!/bin/sh\nexec %s\n' "$SFTP" > "$H/ssh"; chmod +x "$H/ssh"
  if sshfs -o ssh_command="$H/ssh" "x:$H/src" "$H/mnt" 2>/dev/null; then
    SPID=$(pgrep -n -f "^$SFTP")
    kill -STOP "$SPID"
    unhang() { kill -CONT "$SPID" 2>/dev/null || true; fusermount -uz "$H/mnt" 2>/dev/null || fusermount3 -uz "$H/mnt" 2>/dev/null || true; }
    trap 'rc=$?; set +e; trap "" INT TERM; [ -n "$PASSED" ] && rc=0; unhang; cleanup; exit $rc' EXIT
    M=$H/mnt/photos
    mkdir -p "$XDG_CONFIG_HOME/nirux" "$XDG_DATA_HOME" "$HOME/.local/state/nirufm"
    printf '[media]\nserver = "testserver"\nmount = "%s"\n' "$H/mnt" > "$XDG_CONFIG_HOME/nirux/media.toml"
    printf '%s\tthumbnails\t3\tname\t0\n' "$M" > "$HOME/.local/state/nirufm/folders.tsv"
    printf '<?xml version="1.0"?>\n<xbel version="1.0">\n<bookmark href="file://%s/2024/a.txt" modified="2026-12-22T10:00:00Z"/>\n</xbel>\n' "$M" > "$XDG_DATA_HOME/recently-used.xbel"
    kill ${G:-} 2>/dev/null || true
    NIRUFM_TIMING=1 NIRUFM_PLACES=1 "$BIN" "$M" 2>"$SB/h.err" &
    HP=$!
    PIDS="$PIDS $HP"
    sleep 1.5
    grep -q 'first frame after' "$SB/h.err" || { unhang; fail "no window while the server hangs"; }
    hstate() { grep '^state ' "$SB/h.err" | tail -1; }
    hstate | grep -q "^state 0 selected 0 dir $M\$" || { unhang; fail "start folder on a hanging server: $(hstate)"; }
    WH=$(xdotool search --pid "$HP" | head -1)
    xdotool windowmove "$WH" 0 0; xdotool windowraise "$WH"; xdotool windowfocus --sync "$WH"; sleep 0.3
    # Still usable: a local folder, Back into the hanging one, Ctrl+L to it,
    # the side panel's photo place and Recent.
    k ctrl+l ctrl+a; xdotool type --delay 20 "$SB/b"; k Return
    hstate | grep -q "dir $SB/b\$" || { unhang; fail "window stuck on a hanging server: $(hstate)"; }
    k alt+Left
    hstate | grep -q "dir $M\$" || { unhang; fail "back into a hanging folder: $(hstate)"; }
    k ctrl+l ctrl+a; xdotool type --delay 20 "$SB/b"; k Return
    k ctrl+l ctrl+a; xdotool type --delay 20 "$M/2024"; k Return
    hstate | grep -q "dir $M/2024\$" || { unhang; fail "Ctrl+L to a hanging folder: $(hstate)"; }
    set -- $(grep '^place Photos on testserver ' "$SB/h.err" | tail -1 | awk '{print $(NF-1), $NF}')
    [ -n "${2:-}" ] || { unhang; fail "no photo place: $(grep '^place' "$SB/h.err" | tail -3)"; }
    xdotool mousemove "$1" "$2" click 1; sleep 0.6
    hstate | grep -q "dir $M\$" || { unhang; fail "photo place on a hanging server: $(hstate)"; }
    set -- $(grep '^place Recent ' "$SB/h.err" | tail -1 | awk '{print $(NF-1), $NF}')
    xdotool mousemove "$1" "$2" click 1; sleep 0.6
    grep -q '^item a.txt ' "$SB/h.err" || { unhang; fail "Recent with a file on a hanging server"; }
    xdotool mousemove "$(grep '^place Photos on testserver ' "$SB/h.err" | tail -1 | awk '{print $(NF-1)}')" "$(grep '^place Photos on testserver ' "$SB/h.err" | tail -1 | awk '{print $NF}')" click 1
    sleep 5.5
    # The server comes back: F5 reads the folder.
    kill -CONT "$SPID"; sleep 0.5
    k F5
    sleep 1
    hstate | grep -q "^state 0 selected 1 dir $M\$" || { unhang; fail "F5 after the server came back: $(hstate)"; }
    kill $HP 2>/dev/null; unhang
    echo "hanging server ok"
  else
    echo "hanging server skipped (sshfs could not mount)"
  fi
else
  echo "hanging server skipped (no sshfs)"
fi
PASSED=1
echo "PASS"
