//! SHA-256 (FIPS 180-4) of a file, read in pieces so a large file can show
//! how far it got and be stopped.
use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

pub struct Sha256 {
    h: [u32; 8],
    buf: [u8; 64],
    fill: usize,
    len: u64,
}

impl Default for Sha256 {
    fn default() -> Self {
        Self {
            h: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
                0x5be0cd19,
            ],
            buf: [0; 64],
            fill: 0,
            len: 0,
        }
    }
}

impl Sha256 {
    pub fn update(&mut self, mut data: &[u8]) {
        self.len += data.len() as u64;
        if self.fill > 0 {
            let take = (64 - self.fill).min(data.len());
            self.buf[self.fill..self.fill + take].copy_from_slice(&data[..take]);
            self.fill += take;
            data = &data[take..];
            if self.fill < 64 {
                return;
            }
            let b = self.buf;
            self.block(&b);
            self.fill = 0;
        }
        let mut chunks = data.chunks_exact(64);
        for c in &mut chunks {
            self.block(c.try_into().unwrap());
        }
        let rest = chunks.remainder();
        self.buf[..rest.len()].copy_from_slice(rest);
        self.fill = rest.len();
    }

    pub fn hex(mut self) -> String {
        let bits = self.len.wrapping_mul(8);
        self.update(&[0x80]);
        while self.fill != 56 {
            self.update(&[0]);
        }
        self.update(&bits.to_be_bytes());
        self.h.iter().map(|w| format!("{w:08x}")).collect()
    }

    fn block(&mut self, b: &[u8; 64]) {
        let mut w = [0u32; 64];
        for (i, c) in b.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([c[0], c[1], c[2], c[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b2, mut c, mut d, mut e, mut f, mut g, mut h] = self.h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b2) ^ (a & c) ^ (b2 & c);
            let t2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b2;
            b2 = a;
            a = t1.wrapping_add(t2);
        }
        for (s, v) in self.h.iter_mut().zip([a, b2, c, d, e, f, g, h]) {
            *s = s.wrapping_add(v);
        }
    }
}

/// The checksum of a file as hex. `done` counts the bytes read so far;
/// `stop` set ends it early with `None`.
pub fn file(path: &Path, done: &AtomicU64, stop: &AtomicBool) -> std::io::Result<Option<String>> {
    let mut f = std::fs::File::open(path)?;
    let mut h = Sha256::default();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let n = match f.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        h.update(&buf[..n]);
        done.fetch_add(n as u64, Ordering::Relaxed);
    }
    Ok(Some(h.hex()))
}

/// The SHA-256 a checksum file beside `path` gives for it, and that
/// file's name: `NAME.sha256`, `SHA256SUMS` and the like, in the GNU
/// (`HASH  NAME`, `HASH *NAME`), BSD (`SHA256 (NAME) = HASH`) or bare-hash
/// form. Downloads often come with one.
pub fn expected(path: &Path) -> Option<(String, String)> {
    let dir = path.parent()?;
    let name = path.file_name()?.to_string_lossy().into_owned();
    let mut candidates: Vec<std::path::PathBuf> = Vec::new();
    for ext in ["sha256", "sha256sum", "sha256.txt"] {
        candidates.push(dir.join(format!("{name}.{ext}")));
    }
    if let Ok(rd) = std::fs::read_dir(dir) {
        let mut others: Vec<std::path::PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                let n = p
                    .file_name()
                    .map(|n| n.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                (n.contains("sha256") || n == "checksums" || n == "checksums.txt")
                    && !n.ends_with(".asc")
                    && !n.ends_with(".sig")
                    && !n.ends_with(".gpg")
            })
            .take(20)
            .collect();
        others.sort();
        candidates.extend(others);
    }
    candidates.dedup();
    for c in candidates {
        let Ok(meta) = std::fs::metadata(&c) else {
            continue;
        };
        if !meta.is_file() || meta.len() > 1 << 20 || c == path {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&c) else {
            continue;
        };
        let own = c
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let only_this = own.starts_with(&format!("{name}."));
        if let Some(h) = find_hash(&text, &name, only_this) {
            return Some((h, own));
        }
    }
    None
}

fn is_hash(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// The hash for `name` in a checksum file's text. `only_this`: the file is
/// for this one file, so a bare hash counts.
fn find_hash(text: &str, name: &str, only_this: bool) -> Option<String> {
    for l in text.lines() {
        let l = l.trim();
        // BSD: SHA256 (name) = hash
        if let Some(rest) = l.strip_prefix("SHA256 (") {
            if let Some((n, h)) = rest.rsplit_once(") = ") {
                if n == name && is_hash(h.trim()) {
                    return Some(h.trim().to_lowercase());
                }
            }
            continue;
        }
        let mut parts = l.splitn(2, char::is_whitespace);
        let (Some(h), rest) = (parts.next(), parts.next()) else {
            continue;
        };
        if !is_hash(h) {
            continue;
        }
        let n = rest.unwrap_or("").trim_start();
        let n = n.strip_prefix('*').unwrap_or(n);
        let n = n.strip_prefix("./").unwrap_or(n);
        if n == name || (only_this && (n.is_empty() || n.ends_with(&format!("/{name}")))) {
            return Some(h.to_lowercase());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(data: &[u8]) -> String {
        let mut h = Sha256::default();
        h.update(data);
        h.hex()
    }

    #[test]
    fn known_digests() {
        assert_eq!(
            of(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            of(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            of(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        // A million "a", fed in uneven pieces.
        let mut h = Sha256::default();
        let a = vec![b'a'; 1_000_000];
        for c in a.chunks(997) {
            h.update(c);
        }
        assert_eq!(
            h.hex(),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
    }

    #[test]
    fn a_file_counts_its_bytes_and_can_be_stopped() {
        let d = std::env::temp_dir().join(format!("nirufm-sha-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("f");
        std::fs::write(&p, b"abc").unwrap();
        let (done, stop) = (AtomicU64::new(0), AtomicBool::new(false));
        let sum = file(&p, &done, &stop).unwrap().unwrap();
        assert_eq!(sum, of(b"abc"));
        assert_eq!(done.load(Ordering::Relaxed), 3);
        stop.store(true, Ordering::Relaxed);
        assert_eq!(file(&p, &done, &stop).unwrap(), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn checksum_files_beside_a_download_are_found() {
        let h = "ab".repeat(32);
        let other = "cd".repeat(32);
        assert_eq!(
            find_hash(&format!("{other}  a.iso\n{h} *b.iso\n"), "b.iso", false),
            Some(h.clone())
        );
        assert_eq!(
            find_hash(
                &format!("SHA256 (b.iso) = {}\n", h.to_uppercase()),
                "b.iso",
                false
            ),
            Some(h.clone())
        );
        assert_eq!(find_hash(&format!("{h}\n"), "b.iso", true), Some(h.clone()));
        assert_eq!(find_hash(&format!("{h}\n"), "b.iso", false), None);
        let d = std::env::temp_dir().join(format!("nirufm-sums-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("x.iso"), "data").unwrap();
        std::fs::write(
            d.join("SHA256SUMS"),
            format!("{other}  y.iso\n{h}  x.iso\n"),
        )
        .unwrap();
        assert_eq!(
            expected(&d.join("x.iso")),
            Some((h.clone(), "SHA256SUMS".to_string()))
        );
        assert_eq!(expected(&d.join("SHA256SUMS")), None);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
