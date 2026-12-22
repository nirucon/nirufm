//! The home server's media folders, from NIRUX's `~/.config/nirux/media.toml`:
//!
//! ```toml
//! [media]
//! server = "nifelheim"        # empty or missing: no media places
//! mount = "/mnt/nifelheim"    # optional
//! photos = ["photos"]         # folders under the mount, optional
//! ```
//!
//! The mount point is an automount of the server's NFS export: listing
//! inside it may wait for the server, so nothing here touches it. The side
//! panel only shows the places; the folder is read off the window's thread
//! when one is opened.
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Media {
    pub server: String,
    pub mount: PathBuf,
    pub photos: Vec<String>,
}

impl Media {
    /// The photo folders: (label, path).
    pub fn photo_places(&self) -> Vec<(String, PathBuf)> {
        let host = short_host(&self.server);
        self.photos
            .iter()
            .map(|f| {
                let name = f.trim_matches('/');
                let mut c = name.rsplit('/').next().unwrap_or(name).chars();
                let word = match c.next() {
                    Some(first) => first.to_uppercase().chain(c).collect::<String>(),
                    None => "Photos".to_string(),
                };
                (format!("{word} on {host}"), self.mount.join(name))
            })
            .collect()
    }

    /// Whether a path is the mount point or below it.
    pub fn holds(&self, p: &Path) -> bool {
        p.starts_with(&self.mount)
    }
}

pub fn file() -> PathBuf {
    crate::theme::config_home().join("nirux/media.toml")
}

/// The media settings, or None when no server is set (or the file is
/// missing or unreadable).
pub fn load() -> Option<Media> {
    parse(&std::fs::read_to_string(file()).ok()?)
}

/// The settings as read the first time they were asked for (for checks
/// made every frame).
pub fn cached() -> Option<&'static Media> {
    static M: std::sync::OnceLock<Option<Media>> = std::sync::OnceLock::new();
    M.get_or_init(load).as_ref()
}

pub fn parse(text: &str) -> Option<Media> {
    let t: toml::Table = text.parse().ok()?;
    let m = t.get("media")?.as_table()?;
    let server = m.get("server")?.as_str()?.trim().to_string();
    if server.is_empty() {
        return None;
    }
    let mount = m
        .get("mount")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| s.starts_with('/'))
        .map(PathBuf::from)
        .unwrap_or_else(|| default_mount(&server));
    let photos: Vec<String> = match m.get("photos") {
        Some(toml::Value::Array(a)) => a
            .iter()
            .filter_map(|v| v.as_str())
            .map(|s| s.trim().trim_matches('/').to_string())
            .filter(|s| !s.is_empty() && !s.split('/').any(|c| c == ".."))
            .collect(),
        Some(toml::Value::String(s)) if !s.trim().is_empty() => {
            vec![s.trim().trim_matches('/').to_string()]
        }
        _ => vec!["photos".to_string()],
    };
    Some(Media {
        server,
        mount,
        photos,
    })
}

/// "/mnt/" + the server's first name label; "/mnt/media" for an address.
pub fn default_mount(server: &str) -> PathBuf {
    if is_address(server) {
        PathBuf::from("/mnt/media")
    } else {
        PathBuf::from("/mnt").join(short_host(server))
    }
}

fn short_host(server: &str) -> String {
    if is_address(server) {
        server.trim_matches(['[', ']']).to_string()
    } else {
        server.split('.').next().unwrap_or(server).to_string()
    }
}

fn is_address(s: &str) -> bool {
    let s = s.trim_matches(['[', ']']);
    s.parse::<std::net::IpAddr>().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_server_name_gives_its_mount_and_photo_place() {
        let m = parse("[media]\nserver = \"nifelheim\"\n").unwrap();
        assert_eq!(m.mount, PathBuf::from("/mnt/nifelheim"));
        assert_eq!(m.photos, ["photos"]);
        assert_eq!(
            m.photo_places(),
            [(
                "Photos on nifelheim".to_string(),
                PathBuf::from("/mnt/nifelheim/photos")
            )]
        );
        let m = parse("[media]\nserver = \"nifelheim.tail1234.ts.net\"\n").unwrap();
        assert_eq!(m.mount, PathBuf::from("/mnt/nifelheim"));
    }

    #[test]
    fn an_address_mounts_at_mnt_media() {
        let m = parse("[media]\nserver = \"100.64.0.7\"\n").unwrap();
        assert_eq!(m.mount, PathBuf::from("/mnt/media"));
        let m = parse("[media]\nserver = \"fd7a:115c::1\"\n").unwrap();
        assert_eq!(m.mount, PathBuf::from("/mnt/media"));
    }

    #[test]
    fn mount_and_several_photo_folders_are_read() {
        let m = parse(
            "[media]\nserver = \"nifelheim\"\nmount = \"/srv/m\"\nphotos = [\"photos\", \"/scans/\", \"../x\"]\nmusic = [\"music\"]\n",
        )
        .unwrap();
        assert_eq!(m.mount, PathBuf::from("/srv/m"));
        assert_eq!(m.photos, ["photos", "scans"]);
        assert_eq!(m.photo_places()[1].0, "Scans on nifelheim");
        assert!(m.holds(Path::new("/srv/m/photos/2024")));
        assert!(!m.holds(Path::new("/srv/mm")));
    }

    #[test]
    fn no_server_means_no_media() {
        assert!(parse("[media]\nserver = \"\"\n").is_none());
        assert!(parse("[media]\nmount = \"/mnt/x\"\n").is_none());
        assert!(parse("").is_none());
        assert!(parse("not toml [").is_none());
    }
}
