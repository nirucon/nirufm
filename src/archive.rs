//! Packing, unpacking and looking inside archives through the tools the
//! system has: bsdtar (libarchive: zip, 7z, tar.*, rar, iso and more), then
//! GNU tar, unzip, 7-Zip (7z, 7zz or 7za) and zip. Zip archives are unpacked by
//! 7-Zip first (unzip 6.0 fails on big Zip64 archives), and when a tool fails
//! the next one tries. Unpacking goes to a hidden temporary folder first;
//! a single top-level item is then moved out, so "photos.zip" with a
//! "photos" folder inside does not end up as photos/photos.
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub fn have(tool: &str) -> bool {
    std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).any(|d| d.join(tool).is_file()))
        .unwrap_or(false)
}

const ARCHIVE_EXT: [&str; 19] = [
    ".zip", ".7z", ".rar", ".tar", ".tar.gz", ".tgz", ".tar.bz2", ".tbz2", ".tar.xz", ".txz",
    ".tar.zst", ".tzst", ".gz", ".bz2", ".xz", ".zst", ".iso", ".cpio", ".jar",
];

/// 7-Zip under the name the system gives it.
pub fn seven() -> Option<&'static str> {
    ["7z", "7zz", "7za"].into_iter().find(|t| have(t))
}

/// A tar archive, maybe compressed (GNU tar reads all of these).
fn is_tar(lower: &str) -> bool {
    lower.contains(".tar.")
        || [".tar", ".tgz", ".tbz2", ".txz", ".tzst"]
            .iter()
            .any(|e| lower.ends_with(e))
}

/// A single compressed file (notes.txt.gz), not an archive of many.
fn is_single(lower: &str) -> bool {
    [".gz", ".bz2", ".xz", ".zst"]
        .iter()
        .any(|e| lower.ends_with(e))
        && !lower.contains(".tar.")
}

pub fn is_archive(name: &str) -> bool {
    let l = name.to_lowercase();
    ARCHIVE_EXT.iter().any(|e| l.ends_with(e))
}

fn run(mut c: Command) -> Result<(), String> {
    let out = c
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        let msg = String::from_utf8_lossy(&out.stderr);
        Err(msg.lines().last().unwrap_or("failed").trim().to_string())
    }
}

/// A unique hidden working name in `dst` (two unpacks, or one left by a
/// crash, never share a folder).
fn work_dir(dst: &Path, what: &str) -> PathBuf {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    dst.join(format!(".nirufm-{what}-{}-{n}", std::process::id()))
}

/// Unpack `archive` into `dst`. Returns the created file or folder.
/// `tick(done, total)` is called while it works (bytes written so far and
/// the unpacked size, when the archive tells it); returning false cancels,
/// and nothing is left behind.
pub fn extract(
    archive: &Path,
    dst: &Path,
    tick: &mut dyn FnMut(u64, u64) -> bool,
) -> Result<PathBuf, String> {
    let name = archive
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    // The unpacked size, to show progress and to check the space first.
    let total: u64 = list(archive)
        .map(|v| v.iter().map(|i| i.size).sum())
        .unwrap_or(0);
    if let Some((free, _)) = crate::dir::space(dst) {
        if total > free {
            return Err(format!(
                "not enough space here: it needs {}, {} is free",
                crate::dir::human_size(total),
                crate::dir::human_size(free)
            ));
        }
    }
    let tmp = work_dir(dst, "unpack");
    std::fs::create_dir(&tmp).map_err(|e| e.to_string())?;
    let result = unpack_raw(archive, &tmp, total, tick);
    if let Err(e) = result {
        let _ = std::fs::remove_dir_all(&tmp);
        return Err(e);
    }
    let items: Vec<PathBuf> = std::fs::read_dir(&tmp)
        .map_err(|e| e.to_string())?
        .flatten()
        .map(|e| e.path())
        .collect();
    let made = if items.len() == 1 {
        let target = crate::ops::free_name(dst, &items[0]);
        std::fs::rename(&items[0], &target).map_err(|e| e.to_string())?;
        let _ = std::fs::remove_dir(&tmp);
        target
    } else {
        let (stem, _) = crate::ops::split_ext(&name, false);
        let target = crate::ops::free_name(dst, Path::new(&stem));
        std::fs::rename(&tmp, &target).map_err(|e| e.to_string())?;
        target
    };
    Ok(made)
}

/// Run `c` (stdout to `out`, or nowhere), telling `tick` how much is in
/// `watch` as it grows; a false from `tick` stops the tool.
fn run_watched(
    mut c: Command,
    out: Option<std::fs::File>,
    watch: &Path,
    total: u64,
    tick: &mut dyn FnMut(u64, u64) -> bool,
) -> Result<(), String> {
    use std::io::Read;
    c.stdin(Stdio::null()).stderr(Stdio::piped());
    match out {
        Some(f) => c.stdout(f),
        None => c.stdout(Stdio::null()),
    };
    let mut child = c.spawn().map_err(|e| e.to_string())?;
    // Read stderr on its own thread: a tool that warns about every file
    // must never block on a full pipe.
    let mut err = child.stderr.take();
    let reader = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(e) = err.as_mut() {
            let _ = e.read_to_string(&mut s);
        }
        s
    });
    let mut last = std::time::Instant::now();
    let status = loop {
        if let Some(st) = child.try_wait().map_err(|e| e.to_string())? {
            break st;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
        if last.elapsed() >= std::time::Duration::from_millis(250) {
            last = std::time::Instant::now();
            let done = crate::ops::tree_size(watch).min(total);
            if !tick(done, total) {
                let _ = child.kill();
                let _ = child.wait();
                let _ = reader.join();
                return Err("cancelled".into());
            }
        }
    };
    let msg = reader.join().unwrap_or_default();
    if status.success() {
        tick(total, total);
        Ok(())
    } else {
        Err(msg
            .lines()
            .rfind(|l| !l.trim().is_empty())
            .unwrap_or("failed")
            .trim()
            .to_string())
    }
}

/// The tools that can unpack `lower`, best first: each command unpacks into
/// `tmp`. For zip, 7-Zip leads: Info-ZIP's unzip 6.0 stops halfway through
/// big Zip64 archives (over 4 GB) with "overlapped components (possible zip
/// bomb)".
fn unpackers(archive: &Path, lower: &str, tmp: &Path) -> Vec<(&'static str, Command)> {
    let mut v: Vec<(&'static str, Command)> = Vec::new();
    let seven_cmd = |sz: &'static str| {
        let mut c = Command::new(sz);
        c.arg("x")
            .arg("-y")
            .arg("-bd")
            .arg(format!("-o{}", tmp.display()))
            .arg("--")
            .arg(archive);
        (sz, c)
    };
    let bsdtar = || {
        let mut c = Command::new("bsdtar");
        c.arg("-xf").arg(archive).arg("-C").arg(tmp);
        ("bsdtar", c)
    };
    let tar = || {
        let mut c = Command::new("tar");
        c.arg("-xf").arg(archive).arg("-C").arg(tmp);
        ("tar", c)
    };
    let zip = lower.ends_with(".zip") || lower.ends_with(".jar");
    if zip {
        if let Some(sz) = seven() {
            v.push(seven_cmd(sz));
        }
        if have("bsdtar") {
            v.push(bsdtar());
        }
        if have("unzip") {
            let mut c = Command::new("unzip");
            c.arg("-q").arg(archive).arg("-d").arg(tmp);
            v.push(("unzip", c));
        }
    } else if is_tar(lower) {
        if have("bsdtar") {
            v.push(bsdtar());
        }
        if have("tar") {
            v.push(tar());
        }
    } else {
        if have("bsdtar") {
            v.push(bsdtar());
        }
        if let Some(sz) = seven() {
            v.push(seven_cmd(sz));
        }
        if have("tar") {
            v.push(tar());
        }
    }
    v
}

/// Unpack `archive` into the (empty) folder `tmp`, as it is laid out. When a
/// tool fails, the next one that can read the format tries from a clean
/// folder.
fn unpack_raw(
    archive: &Path,
    tmp: &Path,
    total: u64,
    tick: &mut dyn FnMut(u64, u64) -> bool,
) -> Result<(), String> {
    let name = archive
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let lower = name.to_lowercase();
    if is_single(&lower) {
        // A compressed single file (notes.txt.gz): decompress beside it.
        let (tool, flag) = if lower.ends_with(".gz") {
            ("gzip", "-dc")
        } else if lower.ends_with(".bz2") {
            ("bzip2", "-dc")
        } else if lower.ends_with(".zst") {
            ("zstd", "-dcq")
        } else {
            ("xz", "-dc")
        };
        let stem = &name[..name.rfind('.').unwrap_or(name.len())];
        let f = std::fs::File::create(tmp.join(stem)).map_err(|e| e.to_string())?;
        let mut c = Command::new(tool);
        c.arg(flag).arg(archive);
        return run_watched(c, Some(f), tmp, total, tick).map_err(|e| {
            if e == "cancelled" {
                e
            } else {
                format!("{tool}: {e}")
            }
        });
    }
    let tools = unpackers(archive, &lower, tmp);
    if tools.is_empty() {
        return Err("no tool to unpack this archive (install 7zip or libarchive-tools)".into());
    }
    let mut first_err = None;
    for (i, (tool, c)) in tools.into_iter().enumerate() {
        if i > 0 {
            // A clean folder for the next tool.
            let _ = std::fs::remove_dir_all(tmp);
            std::fs::create_dir(tmp).map_err(|e| e.to_string())?;
        }
        match run_watched(c, None, tmp, total, tick) {
            Ok(()) => return Ok(()),
            Err(e) if e == "cancelled" => return Err(e),
            Err(e) => {
                first_err.get_or_insert(format!("{tool}: {e}"));
            }
        }
    }
    Err(first_err.unwrap_or_else(|| "failed".into()))
}

/// The formats NIRUFM can pack into here: (extension, label). zip and the
/// tar kinds need only what every system has; 7z needs 7-Zip or bsdtar.
pub fn pack_formats() -> Vec<(&'static str, &'static str)> {
    let mut v = Vec::new();
    if have("zip") || seven().is_some() || have("bsdtar") {
        v.push((".zip", "zip: opens everywhere"));
    }
    if have("tar") || have("bsdtar") {
        v.push((".tar.gz", "tar.gz: Linux classic"));
        if have("xz") || have("bsdtar") {
            v.push((".tar.xz", "tar.xz: smallest, slower"));
        }
        if have("zstd") || have("bsdtar") {
            v.push((".tar.zst", "tar.zst: small and fast"));
        }
    }
    if seven().is_some() || have("bsdtar") {
        v.push((".7z", "7z: small, for Windows too"));
    }
    v
}

/// Pack `paths` (all in one folder) into `out`; the format follows its
/// extension (.zip, .tar.gz, .tar.xz, .tar.zst, .7z...).
pub fn compress(paths: &[PathBuf], out: &Path) -> Result<(), String> {
    let dir = paths
        .first()
        .and_then(|p| p.parent())
        .ok_or("nothing to pack")?;
    let names: Vec<_> = paths.iter().filter_map(|p| p.file_name()).collect();
    let file_name = out.file_name().unwrap_or_default().to_string_lossy();
    let lower = file_name.to_lowercase();
    // The part file keeps the real extension at its end, so every tool
    // sees the format it is asked for; it is renamed when complete.
    let part = out.with_file_name(format!(".nirufm-part-{}-{file_name}", std::process::id()));
    let result = if lower.ends_with(".zip") && have("zip") {
        let mut c = Command::new("zip");
        c.current_dir(dir)
            .arg("-r")
            .arg("-q")
            .arg("-y")
            .arg(&part)
            .arg("--")
            .args(&names);
        run(c)
    } else if (lower.ends_with(".7z") || lower.ends_with(".zip")) && seven().is_some() {
        let mut c = Command::new(seven().unwrap_or("7z"));
        c.current_dir(dir)
            .arg("a")
            .arg(if lower.ends_with(".7z") {
                "-t7z"
            } else {
                "-tzip"
            })
            .arg("-y")
            .arg("-bd")
            .arg(&part)
            .arg("--")
            .args(&names);
        run(c)
    } else if is_tar(&lower) && have("tar") {
        let flag = if lower.ends_with(".xz") || lower.ends_with(".txz") {
            "-J"
        } else if lower.ends_with(".bz2") || lower.ends_with(".tbz2") {
            "-j"
        } else if lower.ends_with(".zst") || lower.ends_with(".tzst") {
            "--zstd"
        } else if lower.ends_with(".tar") {
            "--no-auto-compress"
        } else {
            "-z"
        };
        let mut c = Command::new("tar");
        c.current_dir(dir)
            .arg("-c")
            .arg(flag)
            .arg("-f")
            .arg(&part)
            .arg("--")
            .args(&names);
        run(c)
    } else if have("bsdtar") {
        let mut c = Command::new("bsdtar");
        let fmt = if lower.ends_with(".zip") {
            vec!["--format", "zip"]
        } else if lower.ends_with(".7z") {
            vec!["--format", "7zip"]
        } else if lower.ends_with(".tar.xz") {
            vec!["--format", "pax", "-J"]
        } else if lower.ends_with(".tar.zst") {
            vec!["--format", "pax", "--zstd"]
        } else if lower.ends_with(".tar.bz2") {
            vec!["--format", "pax", "-j"]
        } else {
            vec!["--format", "pax", "-z"]
        };
        c.current_dir(dir)
            .arg("-c")
            .args(fmt)
            .arg("-f")
            .arg(&part)
            .arg("--")
            .args(&names);
        run(c)
    } else {
        Err("no tool to pack this format (install zip, 7zip or libarchive-tools)".into())
    };
    match result {
        Ok(()) => std::fs::rename(&part, out).map_err(|e| e.to_string()),
        Err(e) => {
            let _ = std::fs::remove_file(&part);
            Err(e)
        }
    }
}

/// One item listed inside an archive.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub path: String,
    pub size: u64,
    pub dir: bool,
}

/// What `tool` prints, or its last error line.
fn capture(mut c: Command) -> Result<String, String> {
    let out = c
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let msg = String::from_utf8_lossy(&out.stderr);
        Err(msg
            .lines()
            .rfind(|l| !l.trim().is_empty())
            .unwrap_or("could not read the archive")
            .trim()
            .to_string())
    }
}

/// What is inside `archive`, without unpacking it.
pub fn list(archive: &Path) -> Result<Vec<Item>, String> {
    let lower = archive
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if is_single(&lower) {
        let stem = archive
            .file_stem()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        return Ok(vec![Item {
            path: stem,
            size: 0,
            dir: false,
        }]);
    }
    if is_tar(&lower) && have("tar") {
        let mut c = Command::new("tar");
        c.arg("-tvf").arg(archive);
        return Ok(parse_tar_listing(&capture(c)?));
    }
    if let Some(sz) = seven() {
        let mut c = Command::new(sz);
        c.arg("l").arg("-slt").arg("-ba").arg("--").arg(archive);
        if let Ok(text) = capture(c) {
            let items = parse_7z_listing(&text);
            if !items.is_empty() {
                return Ok(items);
            }
        }
    }
    if lower.ends_with(".zip") && have("unzip") {
        let mut c = Command::new("unzip");
        c.arg("-Z").arg("-l").arg(archive);
        return Ok(parse_zipinfo(&capture(c)?));
    }
    if have("bsdtar") {
        let mut c = Command::new("bsdtar");
        c.arg("-tvf").arg(archive);
        return Ok(parse_tar_listing(&capture(c)?));
    }
    Err("no tool to read this archive (install 7zip or libarchive-tools)".into())
}

/// `rest` after `n` words separated by spaces.
fn after_words(line: &str, n: usize) -> Option<(Vec<&str>, &str)> {
    let mut words = Vec::with_capacity(n);
    let mut rest = line;
    for _ in 0..n {
        rest = rest.trim_start();
        let end = rest.find(' ')?;
        words.push(&rest[..end]);
        rest = &rest[end..];
    }
    Some((words, rest.strip_prefix(' ').unwrap_or(rest)))
}

/// GNU tar and bsdtar `-tv`: "drwxr-xr-x user/group 0 2024-01-01 10:00 name"
/// (bsdtar: "drwxr-xr-x 0 user group 0 Jan 1 10:00 name").
fn parse_tar_listing(text: &str) -> Vec<Item> {
    text.lines()
        .filter_map(|l| {
            let dir = l.starts_with('d');
            let (w, name) = if l.split_whitespace().nth(1)?.contains('/') {
                after_words(l, 5)?
            } else {
                after_words(l, 8)?
            };
            let size = if w[1].contains('/') { w[2] } else { w[4] };
            let name = name.split(" -> ").next().unwrap_or(name);
            let name = name.split(" link to ").next().unwrap_or(name);
            let path = name.trim_start_matches("./").trim_end_matches('/');
            (!path.is_empty()).then(|| Item {
                path: path.to_string(),
                size: size.parse().unwrap_or(0),
                dir,
            })
        })
        .collect()
}

/// 7-Zip `l -slt -ba`: blocks of "Key = value" lines.
fn parse_7z_listing(text: &str) -> Vec<Item> {
    let mut v = Vec::new();
    let mut cur: Option<Item> = None;
    for l in text.lines() {
        if let Some(p) = l.strip_prefix("Path = ") {
            if let Some(it) = cur.take() {
                v.push(it);
            }
            cur = Some(Item {
                path: p.trim_end_matches('/').to_string(),
                size: 0,
                dir: false,
            });
        } else if let Some(it) = cur.as_mut() {
            if let Some(s) = l.strip_prefix("Size = ") {
                it.size = s.trim().parse().unwrap_or(0);
            } else if let Some(a) = l.strip_prefix("Attributes = ") {
                it.dir = a.starts_with('D') || a.contains("drwx") || a.contains(" d");
            } else if l == "Folder = +" {
                it.dir = true;
            }
        }
    }
    v.extend(cur);
    v
}

/// `unzip -Z -l`: "-rw-r--r--  3.0 unx  12 tx  12 stor 24-Jan-01 10:00 name".
fn parse_zipinfo(text: &str) -> Vec<Item> {
    text.lines()
        .filter(|l| l.len() > 10 && matches!(l.as_bytes()[0], b'-' | b'd' | b'l'))
        .filter_map(|l| {
            let (w, name) = after_words(l, 9)?;
            Some(Item {
                path: name.trim_end_matches('/').to_string(),
                size: w[3].parse().unwrap_or(0),
                dir: l.starts_with('d') || name.ends_with('/'),
            })
        })
        .collect()
}

/// The archive is looked inside by unpacking it into the cache, so every
/// part of the file manager works there (preview, gallery, copy out, drag).
/// Nothing in it can be changed; the folder goes when NIRUFM closes.
pub fn views_root() -> PathBuf {
    std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| crate::theme::home().join(".cache"))
        .join("nirufm/archives")
}

/// Bigger than this unpacked, an archive is not opened as a folder.
pub const VIEW_LIMIT: u64 = 4 << 30;

/// Unpack `archive` for looking inside; returns the folder. A view of the
/// same archive (unchanged) is used again.
pub fn open_view(archive: &Path) -> Result<PathBuf, String> {
    use std::os::unix::fs::MetadataExt;
    let meta = std::fs::metadata(archive).map_err(|e| e.to_string())?;
    let key = format!("{}\0{}\0{}", archive.display(), meta.len(), meta.mtime());
    let root = views_root();
    let id = crate::thumbs::md5_hex(key.as_bytes());
    let dir = root.join(&id);
    if dir.is_dir() && root.join(format!("{id}.src")).is_file() {
        let _ = std::fs::write(
            root.join(format!("{id}.src")),
            archive.as_os_str().as_encoded_bytes(),
        );
        return Ok(dir);
    }
    let items = list(archive)?;
    let total: u64 = items.iter().map(|i| i.size).sum();
    if total > VIEW_LIMIT {
        return Err(format!(
            "{} unpacked: too big to look inside. Unpack it instead (Ctrl+E)",
            crate::dir::human_size(total)
        ));
    }
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    if let Some((free, _)) = crate::dir::space(&root) {
        if free < total + (256 << 20) {
            return Err("not enough free space to look inside; unpack it somewhere else".into());
        }
    }
    let part = root.join(format!("{id}.part"));
    let _ = remove_tree(&part);
    std::fs::create_dir_all(&part).map_err(|e| e.to_string())?;
    match unpack_raw(archive, &part, total, &mut |_, _| true) {
        Ok(()) => {
            std::fs::write(
                root.join(format!("{id}.src")),
                archive.as_os_str().as_encoded_bytes(),
            )
            .map_err(|e| e.to_string())?;
            let _ = remove_tree(&dir);
            std::fs::rename(&part, &dir).map_err(|e| e.to_string())?;
            Ok(dir)
        }
        Err(e) => {
            let _ = remove_tree(&part);
            Err(e)
        }
    }
}

/// The view folder `p` is in and the archive it shows.
pub fn view_of(p: &Path) -> Option<(PathBuf, PathBuf)> {
    let root = views_root();
    let rest = p.strip_prefix(&root).ok()?;
    let id = rest
        .components()
        .next()?
        .as_os_str()
        .to_string_lossy()
        .into_owned();
    if id.ends_with(".part") || id.ends_with(".src") {
        return None;
    }
    let src = std::fs::read(root.join(format!("{id}.src"))).ok()?;
    use std::os::unix::ffi::OsStrExt;
    let archive = PathBuf::from(std::ffi::OsStr::from_bytes(&src));
    Some((root.join(id), archive))
}

/// Take a view away (also items made read-only by the archive).
pub fn remove_view(dir: &Path) {
    let _ = remove_tree(dir);
    let _ = std::fs::remove_file(dir.with_extension("src"));
}

/// Views not used for `age` (left by a NIRUFM that did not close) go.
pub fn sweep_views(age: std::time::Duration) {
    let Ok(rd) = std::fs::read_dir(views_root()) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        let old = e
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|el| el > age);
        if old && p.extension().is_none_or(|x| x != "src") {
            remove_view(&p);
        }
    }
}

/// Remove a folder tree, first giving its folders write permission (an
/// archive may hold read-only folders).
fn remove_tree(p: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    if std::fs::symlink_metadata(p).is_err() {
        return Ok(());
    }
    fn open_up(p: &Path) {
        if let Ok(m) = std::fs::symlink_metadata(p) {
            if m.is_dir() {
                let _ = std::fs::set_permissions(
                    p,
                    std::fs::Permissions::from_mode(m.permissions().mode() | 0o700),
                );
                if let Ok(rd) = std::fs::read_dir(p) {
                    for e in rd.flatten() {
                        open_up(&e.path());
                    }
                }
            }
        }
    }
    open_up(p);
    if p.is_dir() && !p.is_symlink() {
        std::fs::remove_dir_all(p)
    } else {
        std::fs::remove_file(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_and_unpack_round_trip_without_nesting() {
        if !have("tar") {
            return;
        }
        let d = std::env::temp_dir().join(format!("nirufm-arch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("photos/sub")).unwrap();
        std::fs::write(d.join("photos/sub/a.txt"), "a").unwrap();
        let out = d.join("photos.tar.gz");
        compress(&[d.join("photos")], &out).unwrap();
        assert!(out.is_file());
        let made = extract(&out, &d, &mut |_, _| true).unwrap();
        // One top-level folder: it is not nested, and the name is free.
        assert_eq!(made, d.join("photos (2)"));
        assert_eq!(
            std::fs::read_to_string(made.join("sub/a.txt")).unwrap(),
            "a"
        );
        assert!(is_archive("X.TAR.GZ") && !is_archive("notes.txt"));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn zip_goes_to_seven_zip_first_and_has_fallbacks() {
        let d = Path::new("/nowhere");
        let names: Vec<_> = unpackers(Path::new("/x/a.zip"), "a.zip", d)
            .into_iter()
            .map(|(t, _)| t)
            .collect();
        if let Some(sz) = seven() {
            assert_eq!(names.first(), Some(&sz), "7-Zip leads for zip: {names:?}");
        }
        if have("unzip") {
            assert_eq!(
                names.last(),
                Some(&"unzip"),
                "unzip is the last resort: {names:?}"
            );
        }
    }

    #[test]
    fn a_watched_tool_is_stopped_when_cancelled() {
        let d = std::env::temp_dir().join(format!("nirufm-watch-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let mut c = Command::new("sleep");
        c.arg("30");
        let t = std::time::Instant::now();
        let mut calls = 0;
        let r = run_watched(c, None, &d, 100, &mut |_, _| {
            calls += 1;
            false
        });
        assert_eq!(r, Err("cancelled".to_string()));
        assert_eq!(calls, 1);
        assert!(t.elapsed() < std::time::Duration::from_secs(3));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_failing_tool_reports_its_last_error_line() {
        let d = std::env::temp_dir().join(format!("nirufm-fail-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let mut c = Command::new("sh");
        c.arg("-c")
            .arg("for i in $(seq 20000); do echo warning $i >&2; done; echo boom >&2; exit 3");
        let r = run_watched(c, None, &d, 0, &mut |_, _| true);
        assert_eq!(r, Err("boom".to_string()));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn unpacking_reports_progress_and_ends_at_the_full_size() {
        if !have("zip") || !(seven().is_some() || have("unzip") || have("bsdtar")) {
            return;
        }
        let d = std::env::temp_dir().join(format!("nirufm-prog-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("in")).unwrap();
        std::fs::write(d.join("in/a.bin"), vec![7u8; 300_000]).unwrap();
        std::fs::write(d.join("in/b.bin"), vec![9u8; 200_000]).unwrap();
        let out = d.join("in.zip");
        compress(&[d.join("in/a.bin"), d.join("in/b.bin")], &out).unwrap();
        let mut last = (0, 0);
        let made = extract(&out, &d, &mut |a, b| {
            last = (a, b);
            true
        })
        .unwrap();
        assert_eq!(last, (500_000, 500_000));
        assert_eq!(
            std::fs::metadata(made.join("a.bin")).unwrap().len(),
            300_000
        );
        std::fs::remove_dir_all(d).unwrap();
    }

    /// A stored zip over 4 GB (Zip64) unpacks whole. Slow and needs about
    /// 10 GB free: `cargo test -- --ignored zip64`.
    #[test]
    #[ignore]
    fn a_zip64_archive_over_4_gb_unpacks_whole() {
        if !have("zip") {
            return;
        }
        let d = std::env::temp_dir().join(format!("nirufm-zip64-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("in")).unwrap();
        let mb = vec![0x5au8; 1 << 20];
        for n in 0..5 {
            use std::io::Write;
            let mut f = std::fs::File::create(d.join(format!("in/{n}.wav"))).unwrap();
            for _ in 0..1000 {
                f.write_all(&mb).unwrap();
            }
        }
        let st = Command::new("zip")
            .current_dir(d.join("in"))
            .args([
                "-0",
                "-q",
                "../big.zip",
                "0.wav",
                "1.wav",
                "2.wav",
                "3.wav",
                "4.wav",
            ])
            .status()
            .unwrap();
        assert!(st.success());
        std::fs::remove_dir_all(d.join("in")).unwrap();
        let made = extract(&d.join("big.zip"), &d, &mut |_, _| true).unwrap();
        for n in 0..5 {
            assert_eq!(
                std::fs::metadata(made.join(format!("{n}.wav")))
                    .unwrap()
                    .len(),
                1000 << 20
            );
        }
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn listings_of_each_tool_are_read() {
        let tar = "drwxr-xr-x niru/niru         0 2026-12-20 10:00 photos/\n-rw-r--r-- niru/niru      1234 2026-12-20 10:00 photos/a b.jpg\nlrwxrwxrwx niru/niru 0 2026-12-20 10:00 photos/l -> a b.jpg\n";
        let v = parse_tar_listing(tar);
        assert_eq!(v.len(), 3);
        assert_eq!(
            v[0],
            Item {
                path: "photos".into(),
                size: 0,
                dir: true
            }
        );
        assert_eq!(
            v[1],
            Item {
                path: "photos/a b.jpg".into(),
                size: 1234,
                dir: false
            }
        );
        assert_eq!(v[2].path, "photos/l");
        let bsd = "-rw-r--r--  0 niru   niru      42 Dec 20 10:00 notes.txt\n";
        assert_eq!(
            parse_tar_listing(bsd)[0],
            Item {
                path: "notes.txt".into(),
                size: 42,
                dir: false
            }
        );
        let sz = "Path = docs\nFolder = +\nSize = 0\n\nPath = docs/x.txt\nFolder = -\nSize = 7\nAttributes = A -rw-r--r--\n";
        let v = parse_7z_listing(sz);
        assert_eq!(
            v,
            vec![
                Item {
                    path: "docs".into(),
                    size: 0,
                    dir: true
                },
                Item {
                    path: "docs/x.txt".into(),
                    size: 7,
                    dir: false
                }
            ]
        );
        let zi = "Archive:  x.zip\nZip file size: 1 bytes, number of entries: 2\ndrwxr-xr-x  3.0 unx        0 bx        0 stor 26-Dec-20 10:00 dir/\n-rw-r--r--  3.0 unx       12 tx       12 stor 26-Dec-20 10:00 dir/my file.txt\n2 files, 12 bytes uncompressed\n";
        let v = parse_zipinfo(zi);
        assert_eq!(
            v[1],
            Item {
                path: "dir/my file.txt".into(),
                size: 12,
                dir: false
            }
        );
        assert!(v[0].dir);
    }

    #[test]
    fn every_offered_format_packs_lists_and_opens() {
        let d = std::env::temp_dir().join(format!("nirufm-fmt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("src/inner")).unwrap();
        std::fs::write(d.join("src/inner/a.txt"), "hello").unwrap();
        std::fs::write(d.join("src/b.txt"), "b").unwrap();
        std::env::set_var("XDG_CACHE_HOME", d.join("cache"));
        for (ext, _) in pack_formats() {
            let out = d.join(format!("pack{ext}"));
            compress(&[d.join("src/inner"), d.join("src/b.txt")], &out)
                .unwrap_or_else(|e| panic!("{ext}: {e}"));
            assert!(out.is_file(), "{ext}");
            let items = list(&out).unwrap_or_else(|e| panic!("{ext}: {e}"));
            assert!(
                items.iter().any(|i| i.path == "inner/a.txt" && i.size == 5),
                "{ext}: {items:?}"
            );
            assert!(items.iter().any(|i| i.path == "b.txt"), "{ext}");
            // Looked inside: the archive's own top level, reused when asked again.
            let view = open_view(&out).unwrap_or_else(|e| panic!("{ext}: {e}"));
            assert_eq!(
                std::fs::read_to_string(view.join("inner/a.txt")).unwrap(),
                "hello"
            );
            assert_eq!(
                view_of(&view.join("inner")).unwrap(),
                (view.clone(), out.clone())
            );
            assert_eq!(open_view(&out).unwrap(), view);
            remove_view(&view);
            assert!(!view.exists());
            // No part files are left beside the archive.
            assert!(std::fs::read_dir(&d)
                .unwrap()
                .flatten()
                .all(|e| !e.file_name().to_string_lossy().contains("nirufm-part")));
        }
        std::fs::remove_dir_all(&d).unwrap();
    }
}
