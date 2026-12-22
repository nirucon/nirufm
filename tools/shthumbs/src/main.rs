//! nirufm-shthumbs: fills freedesktop shared thumbnail repositories for a
//! photo tree, so file managers that read the tree over the network (NIRUFM
//! over NFS) show thumbnails at once instead of making them on every client.
//!
//! For every picture `DIR/NAME` it writes
//! `DIR/.sh_thumbnails/{normal,large,x-large}/MD5(NAME).png` (128, 256 and
//! 512 pixels on the long edge, EXIF orientation applied, never enlarged),
//! with the PNG keys Thumb::URI (the bare file name), Thumb::MTime,
//! Thumb::Size, Thumb::Mimetype, Thumb::Image::Width/Height and Software.
//! Thumbnails that exist and carry the picture's modification time are kept;
//! thumbnails of pictures that are gone are removed (unless --no-prune).
//! Thumbnail Managing Standard 0.9, chapter "Shared thumbnail repositories".
use std::collections::HashSet;
use std::io::{BufReader, Read};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;

use image::metadata::Orientation;
use image::{DynamicImage, GenericImageView, ImageDecoder};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const SHARED: &str = ".sh_thumbnails";
const FLAVOURS: [(&str, u32); 4] = [
    ("normal", 128),
    ("large", 256),
    ("x-large", 512),
    ("xx-large", 1024),
];

fn mime_of(name: &str) -> Option<&'static str> {
    let ext = name.rsplit_once('.')?.1.to_ascii_lowercase();
    Some(match ext.as_str() {
        "jpg" | "jpeg" | "jpe" | "jfif" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "tif" | "tiff" => "image/tiff",
        "webp" => "image/webp",
        _ => return None,
    })
}

/// The thumbnail file name of a picture: MD5 of its bare name, as hex.
pub fn thumb_name(file_name: &[u8]) -> String {
    use md5::{Digest, Md5};
    let d = Md5::digest(file_name);
    let mut s = String::with_capacity(36);
    for b in d {
        s.push_str(&format!("{b:02x}"));
    }
    s.push_str(".png");
    s
}

struct Opts {
    roots: Vec<PathBuf>,
    jobs: usize,
    flavours: Vec<(&'static str, u32)>,
    prune: bool,
    dry: bool,
    progress: bool,
}

fn usage() -> ! {
    eprintln!(
        "usage: nirufm-shthumbs [--jobs N] [--sizes normal,large,x-large] [--no-prune] [--dry-run] [--progress] DIR...\n\
         Fills DIR/**/.sh_thumbnails (freedesktop shared thumbnail repositories)."
    );
    std::process::exit(2)
}

fn parse_args() -> Opts {
    let mut o = Opts {
        roots: Vec::new(),
        // Two threads: a home server stays quiet; --jobs for more.
        jobs: 2,
        flavours: FLAVOURS[..3].to_vec(),
        prune: true,
        dry: false,
        progress: false,
    };
    let mut args = std::env::args_os().skip(1);
    while let Some(a) = args.next() {
        match a.to_str() {
            Some("--jobs" | "-j") => {
                o.jobs = args
                    .next()
                    .and_then(|v| v.to_str().and_then(|v| v.parse().ok()))
                    .filter(|n: &usize| *n > 0)
                    .unwrap_or_else(|| usage());
            }
            Some("--sizes") => {
                let v = args.next().unwrap_or_else(|| usage());
                let mut f = Vec::new();
                for s in v.to_string_lossy().split(',') {
                    match FLAVOURS.iter().find(|(n, _)| *n == s.trim()) {
                        Some(fl) => f.push(*fl),
                        None => usage(),
                    }
                }
                o.flavours = f;
            }
            Some("--no-prune") => o.prune = false,
            Some("--dry-run" | "-n") => o.dry = true,
            Some("--progress") => o.progress = true,
            Some("--version") => {
                println!("nirufm-shthumbs {VERSION}");
                std::process::exit(0)
            }
            Some("--help" | "-h") => usage(),
            Some(s) if s.starts_with('-') => usage(),
            _ => o.roots.push(PathBuf::from(a)),
        }
    }
    if o.roots.is_empty() {
        usage()
    }
    o
}

struct Job {
    dir: PathBuf,
    name: std::ffi::OsString,
    thumb: String,
    mime: &'static str,
    mtime: i64,
    size: u64,
    /// Indexes into the flavour list that are missing or out of date.
    need: Vec<usize>,
}

#[derive(Default)]
struct Stats {
    dirs: AtomicU64,
    pictures: AtomicU64,
    fresh: AtomicU64,
    made: AtomicU64,
    failed: AtomicU64,
    pruned: AtomicU64,
}

/// The Thumb::MTime of a PNG thumbnail, read from the text chunks in front
/// of the image data (the first few kilobytes).
fn png_mtime(p: &Path) -> Option<i64> {
    let mut f = std::fs::File::open(p).ok()?;
    let mut buf = vec![0u8; 4096];
    let mut n = 0;
    while n < buf.len() {
        match f.read(&mut buf[n..]) {
            Ok(0) => break,
            Ok(k) => n += k,
            Err(_) => return None,
        }
    }
    png_text(&buf[..n], "Thumb::MTime")?.parse().ok()
}

fn png_text(data: &[u8], key: &str) -> Option<String> {
    if data.len() < 8 || &data[..8] != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    let mut i = 8;
    while i + 8 <= data.len() {
        let len = u32::from_be_bytes(data[i..i + 4].try_into().ok()?) as usize;
        let kind = &data[i + 4..i + 8];
        if kind == b"IDAT" || kind == b"IEND" {
            return None;
        }
        let body = data.get(i + 8..i + 8 + len)?;
        if kind == b"tEXt" {
            if let Some(z) = body.iter().position(|b| *b == 0) {
                if &body[..z] == key.as_bytes() {
                    return Some(String::from_utf8_lossy(&body[z + 1..]).into_owned());
                }
            }
        }
        i += 12 + len;
    }
    None
}

/// Every directory below the roots (hidden ones left out), roots first.
fn directories(roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack: Vec<PathBuf> = roots.iter().rev().cloned().collect();
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            eprintln!("nirufm-shthumbs: cannot read {}", d.display());
            continue;
        };
        let mut subs: Vec<PathBuf> = rd
            .flatten()
            .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
            .filter(|e| !e.file_name().as_encoded_bytes().starts_with(b"."))
            .map(|e| e.path())
            .collect();
        subs.sort();
        stack.extend(subs.into_iter().rev());
        out.push(d);
    }
    out
}

/// Looks at one directory: queues the pictures whose thumbnails are missing
/// or old, and removes thumbnails of pictures that are gone.
fn scan_dir(dir: &Path, o: &Opts, st: &Stats, jobs: &mut Vec<Job>) {
    st.dirs.fetch_add(1, Ordering::Relaxed);
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let mut keep: HashSet<String> = HashSet::new();
    for e in rd.flatten() {
        let name = e.file_name();
        // macOS resource forks ("._NAME", AppleDouble) are not pictures.
        if name.as_encoded_bytes().starts_with(b"._") {
            continue;
        }
        // Names that are not UTF-8 still get thumbnails, named by their bytes.
        let Some(mime) = mime_of(&name.to_string_lossy()) else {
            continue;
        };
        queue(dir, &e, name.clone(), mime, o, st, jobs, &mut keep);
    }
    if o.prune {
        prune(dir, &keep, o, st);
    }
}

#[allow(clippy::too_many_arguments)]
fn queue(
    dir: &Path,
    e: &std::fs::DirEntry,
    name: std::ffi::OsString,
    mime: &'static str,
    o: &Opts,
    st: &Stats,
    jobs: &mut Vec<Job>,
    keep: &mut HashSet<String>,
) {
    let Ok(md) = e.metadata() else { return };
    if !md.is_file() {
        return;
    }
    st.pictures.fetch_add(1, Ordering::Relaxed);
    let thumb = thumb_name(name.as_encoded_bytes());
    keep.insert(thumb.clone());
    let mtime = md.mtime();
    let base = dir.join(SHARED);
    let need: Vec<usize> = o
        .flavours
        .iter()
        .enumerate()
        .filter(|(_, (fl, _))| png_mtime(&base.join(fl).join(&thumb)) != Some(mtime))
        .map(|(i, _)| i)
        .collect();
    if need.is_empty() {
        st.fresh.fetch_add(1, Ordering::Relaxed);
        return;
    }
    jobs.push(Job {
        dir: dir.to_path_buf(),
        name,
        thumb,
        mime,
        mtime,
        size: md.len(),
        need,
    });
}

/// Removes thumbnails (and our unfinished temporary files) whose picture is
/// gone, and the repository itself when nothing is left in it.
fn prune(dir: &Path, keep: &HashSet<String>, o: &Opts, st: &Stats) {
    let base = dir.join(SHARED);
    let Ok(rd) = std::fs::read_dir(&base) else {
        return;
    };
    for fl in rd.flatten() {
        let fl_name = fl.file_name();
        let Some(fl_name) = fl_name.to_str() else {
            continue;
        };
        if !FLAVOURS.iter().any(|(n, _)| *n == fl_name) {
            continue;
        }
        let Ok(files) = std::fs::read_dir(fl.path()) else {
            continue;
        };
        for f in files.flatten() {
            let n = f.file_name().to_string_lossy().into_owned();
            let ours = n.ends_with(".png") && n.len() == 36;
            let tmp = n.starts_with('.') && n.contains(".tmp-");
            if (ours && !keep.contains(&n)) || tmp {
                st.pruned.fetch_add(1, Ordering::Relaxed);
                if !o.dry {
                    let _ = std::fs::remove_file(f.path());
                }
            }
        }
        if !o.dry {
            let _ = std::fs::remove_dir(fl.path());
        }
    }
    if !o.dry {
        let _ = std::fs::remove_dir(&base);
    }
}

/// A picture decoded small enough for the largest wanted thumbnail, turned
/// upright, with its full size.
fn decode(path: &Path, mime: &str, want: u32) -> Result<(DynamicImage, u32, u32), String> {
    if mime == "image/jpeg" {
        if let Ok(r) = decode_jpeg(path, want) {
            return Ok(r);
        }
    }
    // Camera raw files (Canon CR2, Nikon NEF and other TIFF-based ones, often
    // under a .jpg name) carry a full-size JPEG preview.
    if let Ok(r) = decode_raw_preview(path, want) {
        return Ok(r);
    }
    let reader = image::ImageReader::open(path)
        .map_err(|e| e.to_string())?
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let mut dec = reader.into_decoder().map_err(|e| e.to_string())?;
    let orientation = dec.orientation().unwrap_or(Orientation::NoTransforms);
    let mut img = DynamicImage::from_decoder(dec).map_err(|e| e.to_string())?;
    let (w, h) = img.dimensions();
    if w.max(h) > want * 2 {
        img = img.thumbnail(want * 2, want * 2);
    }
    img.apply_orientation(orientation);
    Ok((img, w, h))
}

/// JPEG through libjpeg-style DCT scaling: decoding at 1/2, 1/4 or 1/8 of the
/// size is several times faster than a full decode.
fn decode_jpeg(path: &Path, want: u32) -> Result<(DynamicImage, u32, u32), String> {
    let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut d = jpeg_decoder::Decoder::new(BufReader::with_capacity(256 * 1024, f));
    d.read_info().map_err(|e| e.to_string())?;
    let info = d.info().ok_or("no info")?;
    let (w, h) = (info.width as u32, info.height as u32);
    let (sw, sh) = d
        .scale(
            want.min(u16::MAX as u32) as u16,
            want.min(u16::MAX as u32) as u16,
        )
        .map_err(|e| e.to_string())?;
    let px = d.decode().map_err(|e| e.to_string())?;
    let info = d.info().ok_or("no info")?;
    let (sw, sh) = (sw as u32, sh as u32);
    let img = match info.pixel_format {
        jpeg_decoder::PixelFormat::RGB24 => {
            DynamicImage::ImageRgb8(image::RgbImage::from_raw(sw, sh, px).ok_or("size")?)
        }
        jpeg_decoder::PixelFormat::L8 => {
            DynamicImage::ImageLuma8(image::GrayImage::from_raw(sw, sh, px).ok_or("size")?)
        }
        // CMYK and 16-bit greys: the general decoder handles them.
        _ => return Err("pixel format".into()),
    };
    let orientation = d
        .exif_data()
        .and_then(exif_orientation)
        .and_then(Orientation::from_exif)
        .unwrap_or(Orientation::NoTransforms);
    let mut img = img;
    img.apply_orientation(orientation);
    Ok((img, w, h))
}

/// The JPEG preview of a TIFF-based camera raw file: IFD0's strip (CR2) or
/// its JPEGInterchangeFormat, turned by IFD0's orientation.
fn decode_raw_preview(path: &Path, want: u32) -> Result<(DynamicImage, u32, u32), String> {
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    let le = match data.get(..4) {
        Some(b"II*\0") => true,
        Some(b"MM\0*") => false,
        _ => return Err("not a TIFF-based file".into()),
    };
    let u16_at = |i: usize| -> Option<u32> {
        let s: [u8; 2] = data.get(i..i + 2)?.try_into().ok()?;
        Some(if le {
            u16::from_le_bytes(s)
        } else {
            u16::from_be_bytes(s)
        } as u32)
    };
    let u32_at = |i: usize| -> Option<u32> {
        let s: [u8; 4] = data.get(i..i + 4)?.try_into().ok()?;
        Some(if le {
            u32::from_le_bytes(s)
        } else {
            u32::from_be_bytes(s)
        })
    };
    let val = |e: usize| -> Option<u32> {
        // SHORT values sit in the first two bytes of the value field.
        if u16_at(e + 2)? == 3 {
            u16_at(e + 8)
        } else {
            u32_at(e + 8)
        }
    };
    let ifd = u32_at(4).ok_or("short file")? as usize;
    let n = u16_at(ifd).ok_or("short file")? as usize;
    let (mut off, mut len) = (None, None);
    for k in 0..n.min(512) {
        let e = ifd + 2 + k * 12;
        match u16_at(e).ok_or("short file")? {
            0x0111 | 0x0201 => off = val(e),
            0x0117 | 0x0202 => len = val(e),
            _ => {}
        }
    }
    let (off, len) = (
        off.ok_or("no preview")? as usize,
        len.ok_or("no preview")? as usize,
    );
    let jpeg = data.get(off..off + len).ok_or("preview out of range")?;
    if !jpeg.starts_with(&[0xff, 0xd8]) {
        return Err("preview is not a JPEG".into());
    }
    let mut d = jpeg_decoder::Decoder::new(jpeg);
    d.read_info().map_err(|e| e.to_string())?;
    let info = d.info().ok_or("no info")?;
    let (w, h) = (info.width as u32, info.height as u32);
    let s = want.min(u16::MAX as u32) as u16;
    let (sw, sh) = d.scale(s, s).map_err(|e| e.to_string())?;
    let px = d.decode().map_err(|e| e.to_string())?;
    let mut img = match d.info().ok_or("no info")?.pixel_format {
        jpeg_decoder::PixelFormat::RGB24 => DynamicImage::ImageRgb8(
            image::RgbImage::from_raw(sw as u32, sh as u32, px).ok_or("size")?,
        ),
        jpeg_decoder::PixelFormat::L8 => DynamicImage::ImageLuma8(
            image::GrayImage::from_raw(sw as u32, sh as u32, px).ok_or("size")?,
        ),
        _ => return Err("preview pixel format".into()),
    };
    if let Some(o) =
        exif_orientation(&data[..data.len().min(64 * 1024)]).and_then(Orientation::from_exif)
    {
        img.apply_orientation(o);
    }
    Ok((img, w, h))
}

/// The Orientation tag (0x0112) of IFD0 in an EXIF block (starting at the
/// TIFF header, as jpeg-decoder gives it).
fn exif_orientation(b: &[u8]) -> Option<u8> {
    let b = b.strip_prefix(b"Exif\0\0").unwrap_or(b);
    let le = match b.get(..2)? {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let u16_at = |i: usize| -> Option<u16> {
        let s: [u8; 2] = b.get(i..i + 2)?.try_into().ok()?;
        Some(if le {
            u16::from_le_bytes(s)
        } else {
            u16::from_be_bytes(s)
        })
    };
    let u32_at = |i: usize| -> Option<u32> {
        let s: [u8; 4] = b.get(i..i + 4)?.try_into().ok()?;
        Some(if le {
            u32::from_le_bytes(s)
        } else {
            u32::from_be_bytes(s)
        })
    };
    let ifd = u32_at(4)? as usize;
    let n = u16_at(ifd)? as usize;
    for k in 0..n.min(512) {
        let e = ifd + 2 + k * 12;
        if u16_at(e)? == 0x0112 {
            let v = u16_at(e + 8)?;
            return (1..=8).contains(&v).then_some(v as u8);
        }
    }
    None
}

/// The image fitted into a `px` square, never enlarged.
fn fit(img: &DynamicImage, px: u32) -> DynamicImage {
    let (w, h) = img.dimensions();
    if w <= px && h <= px {
        return img.clone();
    }
    img.resize(px, px, image::imageops::FilterType::Triangle)
}

fn write_thumb(
    job: &Job,
    flavour: &str,
    img: &DynamicImage,
    full: (u32, u32),
) -> Result<(), String> {
    let dir = job.dir.join(SHARED).join(flavour);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let tmp = dir.join(format!(
        ".{}.tmp-{}-{:?}",
        job.thumb,
        std::process::id(),
        std::thread::current().id()
    ));
    let res = (|| -> Result<(), String> {
        let f = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
        let (w, h) = img.dimensions();
        let mut enc = png::Encoder::new(std::io::BufWriter::new(f), w, h);
        let (color, data) = if img.color().has_alpha() {
            (png::ColorType::Rgba, img.to_rgba8().into_raw())
        } else {
            (png::ColorType::Rgb, img.to_rgb8().into_raw())
        };
        enc.set_color(color);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_adaptive_filter(png::AdaptiveFilterType::Adaptive);
        let name = job.name.to_string_lossy();
        for (k, v) in [
            ("Thumb::URI", name.to_string()),
            ("Thumb::MTime", job.mtime.to_string()),
            ("Thumb::Size", job.size.to_string()),
            ("Thumb::Mimetype", job.mime.to_string()),
            ("Thumb::Image::Width", full.0.to_string()),
            ("Thumb::Image::Height", full.1.to_string()),
            ("Software", format!("nirufm-shthumbs {VERSION}")),
        ] {
            enc.add_text_chunk(k.to_string(), v)
                .map_err(|e| e.to_string())?;
        }
        let mut w = enc.write_header().map_err(|e| e.to_string())?;
        w.write_image_data(&data).map_err(|e| e.to_string())?;
        w.finish().map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, dir.join(&job.thumb)).map_err(|e| e.to_string())
    })();
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res
}

fn make(job: &Job, o: &Opts) -> Result<(), String> {
    let want = job
        .need
        .iter()
        .map(|i| o.flavours[*i].1)
        .max()
        .unwrap_or(128);
    let path = job.dir.join(&job.name);
    let (img, fw, fh) = decode(&path, job.mime, want)?;
    // Largest first, each made from the decoded picture.
    let mut need = job.need.clone();
    need.sort_by_key(|i| std::cmp::Reverse(o.flavours[*i].1));
    for i in need {
        let (fl, px) = o.flavours[i];
        write_thumb(job, fl, &fit(&img, px), (fw, fh))?;
    }
    Ok(())
}

fn main() {
    let o = parse_args();
    let start = Instant::now();
    let st = Arc::new(Stats::default());
    let mut jobs = Vec::new();
    for d in directories(&o.roots) {
        scan_dir(&d, &o, &st, &mut jobs);
    }
    let total = jobs.len();
    eprintln!(
        "nirufm-shthumbs: {} folders, {} pictures, {} up to date, {} to make, {} pruned ({:.1} s)",
        st.dirs.load(Ordering::Relaxed),
        st.pictures.load(Ordering::Relaxed),
        st.fresh.load(Ordering::Relaxed),
        total,
        st.pruned.load(Ordering::Relaxed),
        start.elapsed().as_secs_f64()
    );
    if !o.dry && total > 0 {
        let jobs = Arc::new(jobs);
        let o = Arc::new(o);
        let next = Arc::new(AtomicUsize::new(0));
        let mut handles = Vec::new();
        for _ in 0..o.jobs.min(total) {
            let (jobs, o, next, st) = (jobs.clone(), o.clone(), next.clone(), st.clone());
            handles.push(std::thread::spawn(move || loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(job) = jobs.get(i) else { return };
                // A broken file must never stop the run (decoders may panic).
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| make(job, &o)))
                    .unwrap_or_else(|_| Err("decoder panicked".into()));
                match r {
                    Ok(()) => st.made.fetch_add(1, Ordering::Relaxed),
                    Err(e) => {
                        eprintln!(
                            "nirufm-shthumbs: {}: {e}",
                            job.dir.join(&job.name).display()
                        );
                        st.failed.fetch_add(1, Ordering::Relaxed)
                    }
                };
                if o.progress && (i + 1) % 1000 == 0 {
                    eprintln!("nirufm-shthumbs: {}/{}", i + 1, jobs.len());
                }
            }));
        }
        for h in handles {
            let _ = h.join();
        }
    }
    println!(
        "nirufm-shthumbs: {} folders, {} pictures: {} made, {} up to date, {} failed, {} pruned, {:.1} s",
        st.dirs.load(Ordering::Relaxed),
        st.pictures.load(Ordering::Relaxed),
        st.made.load(Ordering::Relaxed),
        st.fresh.load(Ordering::Relaxed),
        st.failed.load(Ordering::Relaxed),
        st.pruned.load(Ordering::Relaxed),
        start.elapsed().as_secs_f64()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_md5_of_the_bare_file_name() {
        assert_eq!(thumb_name(b""), "d41d8cd98f00b204e9800998ecf8427e.png");
        assert_eq!(thumb_name(b"abc"), "900150983cd24fb0d6963f7d28e17f72.png");
    }

    #[test]
    fn types_by_extension() {
        assert_eq!(mime_of("A.JPG"), Some("image/jpeg"));
        assert_eq!(mime_of("b.tif"), Some("image/tiff"));
        assert_eq!(mime_of("c.mov"), None);
        assert_eq!(mime_of("noext"), None);
    }

    #[test]
    fn exif_orientation_both_byte_orders() {
        // II, 42, IFD at 8, one entry: 0x0112 SHORT 1 value 6.
        let le = [
            b'I', b'I', 42, 0, 8, 0, 0, 0, 1, 0, 0x12, 0x01, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, 0, 0,
        ];
        assert_eq!(exif_orientation(&le), Some(6));
        let be = [
            b'M', b'M', 0, 42, 0, 0, 0, 8, 0, 1, 0x01, 0x12, 0, 3, 0, 0, 0, 1, 0, 3, 0, 0, 0, 0,
        ];
        assert_eq!(exif_orientation(&be), Some(3));
        assert_eq!(exif_orientation(b"junk"), None);
    }

    #[test]
    fn raw_files_give_their_jpeg_preview() {
        let mut jpeg = Vec::new();
        image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
            640,
            480,
            image::Rgb([9, 99, 199]),
        ))
        .write_to(
            &mut std::io::Cursor::new(&mut jpeg),
            image::ImageFormat::Jpeg,
        )
        .unwrap();
        // II*, IFD0 at 8: StripOffsets (LONG) and StripByteCounts (LONG), then the JPEG.
        let off = 8 + 2 + 2 * 12 + 4;
        let mut f = b"II*\0\x08\0\0\0".to_vec();
        f.extend_from_slice(&2u16.to_le_bytes());
        for (tag, v) in [(0x0111u16, off as u32), (0x0117, jpeg.len() as u32)] {
            f.extend_from_slice(&tag.to_le_bytes());
            f.extend_from_slice(&4u16.to_le_bytes());
            f.extend_from_slice(&1u32.to_le_bytes());
            f.extend_from_slice(&v.to_le_bytes());
        }
        f.extend_from_slice(&0u32.to_le_bytes());
        f.extend_from_slice(&jpeg);
        let p = std::env::temp_dir().join(format!("shthumbs-raw-{}.jpg", std::process::id()));
        std::fs::write(&p, &f).unwrap();
        let (img, w, h) = decode(&p, "image/jpeg", 256).unwrap();
        std::fs::remove_file(&p).unwrap();
        assert_eq!((w, h), (640, 480));
        assert!(img.width() >= 256 && img.width() <= 640);
    }

    #[test]
    fn makes_keeps_and_prunes() {
        let root = std::env::temp_dir().join(format!("shthumbs-test-{}", std::process::id()));
        let month = root.join("2024/2024-03");
        std::fs::create_dir_all(&month).unwrap();
        let img = image::RgbImage::from_fn(800, 400, |x, _| image::Rgb([(x % 256) as u8, 10, 200]));
        img.save(month.join("a.png")).unwrap();
        image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(100, 50, image::Rgb([1, 2, 3])))
            .save(month.join("small.jpg"))
            .unwrap();
        let o = Opts {
            roots: vec![root.clone()],
            jobs: 2,
            flavours: FLAVOURS[..3].to_vec(),
            prune: true,
            dry: false,
            progress: false,
        };
        let run = |o: &Opts| {
            let st = Stats::default();
            let mut jobs = Vec::new();
            for d in directories(&o.roots) {
                scan_dir(&d, o, &st, &mut jobs);
            }
            for j in &jobs {
                make(j, o).unwrap();
            }
            (
                jobs.len(),
                st.fresh.load(Ordering::Relaxed),
                st.pruned.load(Ordering::Relaxed),
            )
        };
        assert_eq!(run(&o), (2, 0, 0));
        let t = month
            .join(".sh_thumbnails/large")
            .join(thumb_name(b"a.png"));
        let data = std::fs::read(&t).unwrap();
        assert_eq!(png_text(&data, "Thumb::URI").as_deref(), Some("a.png"));
        assert_eq!(
            png_text(&data, "Thumb::Image::Width").as_deref(),
            Some("800")
        );
        let dim = image::image_dimensions(&t).unwrap();
        assert_eq!(dim, (256, 128));
        // Never enlarged.
        let s = month
            .join(".sh_thumbnails/x-large")
            .join(thumb_name(b"small.jpg"));
        assert_eq!(image::image_dimensions(&s).unwrap(), (100, 50));
        // Second run: nothing to do.
        assert_eq!(run(&o), (0, 2, 0));
        // A picture goes: its three thumbnails go.
        std::fs::remove_file(month.join("a.png")).unwrap();
        assert_eq!(run(&o), (0, 1, 3));
        assert!(!t.exists());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
