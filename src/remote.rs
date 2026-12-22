//! Servers (sftp, ftp, smb, dav) through gvfs: `gio mount URI`, after which
//! the files are ordinary files under `/run/user/UID/gvfs` (gvfsd-fuse), so
//! every operation of the file manager works on them. SSH keys work as in a
//! terminal; a password is asked for only when the server wants one.
//!
//! Bookmarks are the GTK list (`~/.config/gtk-3.0/bookmarks`), shared with
//! the GTK file chooser and other file managers.
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub fn gvfs_root() -> PathBuf {
    let uid = unsafe { libc::getuid() };
    std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(format!("/run/user/{uid}")))
        .join("gvfs")
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mounted {
    pub label: String,
    pub path: PathBuf,
    pub uri: String,
}

/// "sftp:host=othala,user=niru" -> ("sftp", [("host","othala"),("user","niru")])
fn split_name(name: &str) -> Option<(String, Vec<(String, String)>)> {
    let (scheme, rest) = name.split_once(':')?;
    let kv = rest
        .split(',')
        .filter_map(|p| p.split_once('=').map(|(k, v)| (k.to_string(), unescape(v))))
        .collect();
    Some((scheme.to_string(), kv))
}

/// gvfs escapes "%" and "," in values as %XX.
fn unescape(s: &str) -> String {
    crate::ops::decode_path(s).to_string_lossy().into_owned()
}

pub fn uri_of(name: &str) -> Option<(String, String)> {
    let (scheme, kv) = split_name(name)?;
    let get = |k: &str| kv.iter().find(|(a, _)| a == k).map(|(_, b)| b.clone());
    let host = get("host").or_else(|| get("server"))?;
    let user = get("user").map(|u| format!("{u}@")).unwrap_or_default();
    let port = get("port").map(|p| format!(":{p}")).unwrap_or_default();
    let (scheme, path) = match scheme.as_str() {
        "smb-share" => (
            "smb".to_string(),
            format!("/{}", get("share").unwrap_or_default()),
        ),
        "dav" | "davs" => (scheme.clone(), get("prefix").unwrap_or_default()),
        _ => (scheme.clone(), String::new()),
    };
    let label = format!(
        "{user}{host}{}",
        if path.is_empty() {
            String::new()
        } else {
            path.clone()
        }
    );
    Some((
        format!("{scheme}://{user}{host}{port}{path}"),
        format!("{label} ({scheme})"),
    ))
}

pub fn mounted() -> Vec<Mounted> {
    let Ok(rd) = std::fs::read_dir(gvfs_root()) else {
        return Vec::new();
    };
    let mut v: Vec<Mounted> = rd
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let (uri, label) = uri_of(&name)?;
            Some(Mounted {
                label,
                path: e.path(),
                uri,
            })
        })
        .collect();
    v.sort_by(|a, b| a.label.cmp(&b.label));
    v
}

#[derive(Debug)]
pub enum ConnectError {
    /// The server wants a user name and password.
    NeedsLogin,
    Failed(String),
}

/// Mount `uri`; `login` answers gio's prompts. Returns the local folder.
pub fn connect(uri: &str, login: Option<(&str, &str)>) -> Result<PathBuf, ConnectError> {
    if !crate::archive::have("gio") {
        return Err(ConnectError::Failed(
            "gio is missing (install gvfs-backends and gvfs-fuse)".into(),
        ));
    }
    // A server that is off answers nothing: say so in seconds instead of
    // letting gio wait for its own long time-outs.
    reachable(uri, std::time::Duration::from_secs(4)).map_err(ConnectError::Failed)?;
    let root = mount(uri, login)?;
    remember_server(uri);
    // sftp://host/some/folder opens that folder, smb://host/share/sub too.
    let inner = inner_path(uri);
    let target = root.join(inner.trim_start_matches('/'));
    if !inner.is_empty() && target.is_dir() {
        return Ok(target);
    }
    // sftp://host without a folder: the home folder there, as ssh would.
    if uri.starts_with("sftp://") && inner.trim_matches('/').is_empty() {
        if let Some(home) = remote_home(uri).map(|h| root.join(h.trim_start_matches('/'))) {
            if home.is_dir() {
                return Ok(home);
            }
        }
    }
    Ok(root)
}

/// Where the user's home folder most likely is on an SSH server: the user
/// of the address, else the one ~/.ssh/config gives, else this one.
fn remote_home(uri: &str) -> Option<String> {
    let ep = endpoint(uri)?;
    let user = ep
        .user
        .or_else(|| ssh_resolve(&ep.host).and_then(|t| t.user))
        .or_else(|| std::env::var("USER").ok())?;
    let candidates = if user == "root" {
        vec!["/root".to_string()]
    } else {
        vec![format!("/home/{user}"), format!("/Users/{user}")]
    };
    let root = local_for_uri(&mount_uri(uri))?;
    candidates
        .into_iter()
        .find(|c| root.join(c.trim_start_matches('/')).is_dir())
}

/// The folder an address points at inside its mount: the path of an sftp
/// or ftp address, what follows the share of an smb address.
fn inner_path(uri: &str) -> String {
    let Some(ep) = endpoint(uri) else {
        return String::new();
    };
    let path = crate::ops::decode_path(&ep.path)
        .to_string_lossy()
        .into_owned();
    match ep.scheme.as_str() {
        "sftp" | "ssh" | "ftp" | "ftps" => path,
        "smb" => {
            let rest = path.trim_start_matches('/');
            rest.split_once('/')
                .map(|(_, r)| format!("/{r}"))
                .unwrap_or_default()
        }
        _ => String::new(),
    }
}

fn mount(uri: &str, login: Option<(&str, &str)>) -> Result<PathBuf, ConnectError> {
    let before: Vec<PathBuf> = mounted().into_iter().map(|m| m.path).collect();
    let mut child = Command::new("gio")
        .args(["mount", uri])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| ConnectError::Failed(e.to_string()))?;
    {
        use std::io::Write;
        let mut stdin = child.stdin.take();
        if let (Some(si), Some((user, pass))) = (stdin.as_mut(), login) {
            // gio asks "User", for smb also "Domain", then "Password".
            let domain = if uri.starts_with("smb://") {
                "WORKGROUP\n"
            } else {
                ""
            };
            let _ = write!(si, "{user}\n{domain}{pass}\n");
        }
        drop(stdin);
    }
    let out = child
        .wait_with_output()
        .map_err(|e| ConnectError::Failed(e.to_string()))?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let already = text.contains("already mounted");
    if !out.status.success() && !already {
        let lower = text.to_lowercase();
        let msg = text
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("failed")
            .trim()
            .to_string();
        if login.is_none()
            && (lower.contains("password")
                || lower.contains("permission denied")
                || lower.contains("login"))
        {
            return Err(ConnectError::NeedsLogin);
        }
        return Err(ConnectError::Failed(msg));
    }
    let now = mounted();
    if let Some(m) = now.iter().find(|m| !before.contains(&m.path)) {
        return Ok(m.path.clone());
    }
    // Mounted before: find it by its host.
    let host = uri
        .split("://")
        .nth(1)
        .unwrap_or("")
        .split(['/', ':'])
        .next()
        .unwrap_or("");
    let host = host.rsplit('@').next().unwrap_or(host);
    let base = mount_uri(uri);
    now.iter()
        .find(|m| m.uri == base)
        .or_else(|| now.iter().find(|m| m.uri.contains(host)))
        .cloned()
        .map(|m| m.path)
        .ok_or_else(|| {
            ConnectError::Failed(
                "mounted, but its folder was not found (is gvfsd-fuse running?)".into(),
            )
        })
}

pub fn disconnect(uri: &str) -> Result<(), String> {
    let out = Command::new("gio")
        .args(["mount", "-u", uri])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// The parts of a server address: `sftp://user@host:port/path`.
#[derive(Clone, Debug, PartialEq)]
pub struct Endpoint {
    pub scheme: String,
    pub user: Option<String>,
    pub host: String,
    pub port: Option<u16>,
    /// Starts with "/" when there is one; still percent-encoded.
    pub path: String,
}

pub fn endpoint(uri: &str) -> Option<Endpoint> {
    let (scheme, rest) = uri.trim().split_once("://")?;
    let (auth, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, ""),
    };
    let (user, hostport) = match auth.rsplit_once('@') {
        // A password in the address is never kept.
        Some((u, h)) => (Some(u.split(':').next().unwrap_or(u).to_string()), h),
        None => (None, auth),
    };
    let (host, port) = if let Some(r) = hostport.strip_prefix('[') {
        let (h, after) = r.split_once(']')?;
        (h, after.strip_prefix(':').and_then(|p| p.parse().ok()))
    } else {
        match hostport.rsplit_once(':') {
            Some((h, p)) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) => {
                (h, p.parse().ok())
            }
            _ => (hostport, None),
        }
    };
    if host.is_empty() {
        return None;
    }
    Some(Endpoint {
        scheme: scheme.to_ascii_lowercase(),
        user: user.filter(|u| !u.is_empty()),
        host: host.to_string(),
        port,
        path: path.to_string(),
    })
}

/// The address of the mount an address lands in: the server, and for smb
/// also its share.
pub fn mount_uri(uri: &str) -> String {
    let Some(ep) = endpoint(uri) else {
        return uri.to_string();
    };
    let user = ep.user.map(|u| format!("{u}@")).unwrap_or_default();
    let port = ep.port.map(|p| format!(":{p}")).unwrap_or_default();
    let share = if ep.scheme == "smb" {
        ep.path
            .trim_start_matches('/')
            .split('/')
            .next()
            .filter(|s| !s.is_empty())
            .map(|s| format!("/{s}"))
            .unwrap_or_default()
    } else {
        String::new()
    };
    format!("{}://{user}{}{port}{share}", ep.scheme, ep.host)
}

fn default_port(scheme: &str) -> Option<u16> {
    Some(match scheme {
        "sftp" | "ssh" => 22,
        "smb" => 445,
        "ftp" => 21,
        "ftps" => 990,
        "dav" => 80,
        "davs" => 443,
        "afp" => 548,
        "nfs" => 2049,
        _ => return None,
    })
}

/// What `ssh -G HOST` says: the real host name and port of an alias in
/// ~/.ssh/config, and whether a jump host or proxy is in the way.
struct SshTarget {
    hostname: String,
    port: Option<u16>,
    user: Option<String>,
    proxied: bool,
}

fn ssh_resolve(host: &str) -> Option<SshTarget> {
    if host.starts_with('-') || !have_ssh() {
        return None;
    }
    // The same config the host list is read from.
    let cfg = crate::theme::home().join(".ssh/config");
    let mut cmd = Command::new("ssh");
    if cfg.is_file() {
        cmd.arg("-F").arg(&cfg);
    }
    let out = cmd
        .args(["-G", "--", host])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut t = SshTarget {
        hostname: host.to_string(),
        port: None,
        user: None,
        proxied: false,
    };
    for l in text.lines() {
        let Some((k, v)) = l.split_once(' ') else {
            continue;
        };
        match k {
            "hostname" => t.hostname = v.trim().to_string(),
            "port" => t.port = v.trim().parse().ok(),
            "user" => t.user = Some(v.trim().to_string()),
            "proxyjump" | "proxycommand" if v.trim() != "none" => t.proxied = true,
            _ => {}
        }
    }
    Some(t)
}

fn have_ssh() -> bool {
    crate::archive::have("ssh")
}

/// Whether the server of `uri` answers on its port, within `timeout` for
/// each address it has. The error says what is wrong in plain words.
pub fn reachable(uri: &str, timeout: std::time::Duration) -> Result<(), String> {
    let Some(ep) = endpoint(uri) else {
        return Err("type an address like sftp://host or smb://host/share".into());
    };
    let mut host = ep.host.clone();
    let mut port = ep.port.or_else(|| default_port(&ep.scheme));
    if ep.scheme == "sftp" || ep.scheme == "ssh" {
        if let Some(t) = ssh_resolve(&ep.host) {
            if t.proxied {
                // Reached through another host: let ssh find its way.
                return Ok(());
            }
            host = t.hostname;
            if ep.port.is_none() {
                port = t.port.or(port);
            }
        }
    }
    let Some(port) = port else {
        return Ok(());
    };
    check_port(&ep.host, &host, port, timeout)
}

fn check_port(
    shown: &str,
    host: &str,
    port: u16,
    timeout: std::time::Duration,
) -> Result<(), String> {
    use std::net::ToSocketAddrs;
    let addrs: Vec<std::net::SocketAddr> = (host, port)
        .to_socket_addrs()
        .map_err(|_| format!("{shown} is not known here (no such name on this network)"))?
        .collect();
    let mut refused = false;
    for a in addrs.iter().take(4) {
        match std::net::TcpStream::connect_timeout(a, timeout) {
            Ok(_) => return Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::ConnectionRefused => refused = true,
            Err(_) => {}
        }
    }
    Err(if refused {
        format!("{shown} is on, but nothing answers on port {port} (is the service running?)")
    } else {
        format!("{shown} does not answer: it is off, asleep or out of reach")
    })
}

/// A server offered in the Connect form.
#[derive(Clone, Debug, PartialEq)]
pub struct Server {
    pub name: String,
    pub uri: String,
    /// Where it comes from: "recent", "SSH", "Tailscale".
    pub note: String,
    /// Tailscale's view of it, when it is a Tailscale device.
    pub online: Option<bool>,
}

fn servers_file() -> PathBuf {
    std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| crate::theme::home().join(".local/state"))
        .join("nirufm/servers")
}

/// The servers connected to lately, newest first (addresses only, never a
/// password).
pub fn recent_servers() -> Vec<String> {
    std::fs::read_to_string(servers_file())
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|l| l.contains("://"))
        .map(str::to_string)
        .collect()
}

fn remember_server(uri: &str) {
    let Some(ep) = endpoint(uri) else {
        return;
    };
    let user = ep.user.map(|u| format!("{u}@")).unwrap_or_default();
    let port = ep.port.map(|p| format!(":{p}")).unwrap_or_default();
    let clean = format!("{}://{user}{}{port}{}", ep.scheme, ep.host, ep.path);
    let mut list = recent_servers();
    list.retain(|u| u != &clean);
    list.insert(0, clean);
    list.truncate(8);
    let file = servers_file();
    if let Some(d) = file.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(file, list.join("\n") + "\n");
}

/// Devices of this Tailscale network (`tailscale status --json`): short
/// name and whether it is online. Phones and tablets are left out (no
/// SFTP there). Empty when Tailscale is not running.
pub fn tailscale_peers() -> Vec<(String, bool)> {
    if !crate::archive::have("tailscale") {
        return Vec::new();
    }
    let Some(text) = output_within(
        Command::new("tailscale").args(["status", "--json"]),
        std::time::Duration::from_millis(1500),
    ) else {
        return Vec::new();
    };
    parse_tailscale(&text)
}

fn parse_tailscale(text: &str) -> Vec<(String, bool)> {
    let Some(j) = crate::json::parse(text) else {
        return Vec::new();
    };
    let Some(peers) = j.get("Peer") else {
        return Vec::new();
    };
    let mut v: Vec<(String, bool)> = peers
        .values()
        .into_iter()
        .filter(|p| {
            let os = p
                .get("OS")
                .and_then(crate::json::Json::as_str)
                .unwrap_or("");
            !matches!(os, "iOS" | "android" | "tvOS")
        })
        .filter_map(|p| {
            let dns = p.get("DNSName").and_then(crate::json::Json::as_str)?;
            let name = dns.split('.').next().filter(|n| !n.is_empty())?;
            let online = p
                .get("Online")
                .and_then(crate::json::Json::as_bool)
                .unwrap_or(false);
            Some((name.to_string(), online))
        })
        .collect();
    v.sort();
    v.dedup_by(|a, b| a.0 == b.0);
    v
}

/// Run a program and take what it prints, giving up after `limit`.
fn output_within(cmd: &mut Command, limit: std::time::Duration) -> Option<String> {
    use std::io::Read;
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut out = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = out.read_to_string(&mut s);
        s
    });
    let start = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(st)) => {
                let s = reader.join().ok()?;
                return st.success().then_some(s);
            }
            Ok(None) if start.elapsed() < limit => {
                std::thread::sleep(std::time::Duration::from_millis(15))
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

/// The servers to offer: recent ones, the hosts of ~/.ssh/config and the
/// devices of the Tailscale network, each once.
pub fn servers() -> Vec<Server> {
    let mut v: Vec<Server> = Vec::new();
    for uri in recent_servers() {
        let name = uri.split_once("://").map_or(uri.as_str(), |x| x.1);
        v.push(Server {
            name: name.trim_end_matches('/').to_string(),
            uri: uri.clone(),
            note: "recent".into(),
            online: None,
        });
    }
    let has = |v: &[Server], host: &str| {
        v.iter()
            .position(|s| endpoint(&s.uri).is_some_and(|e| e.host == host))
    };
    for h in ssh_hosts() {
        if has(&v, &h).is_none() {
            v.push(Server {
                name: h.clone(),
                uri: format!("sftp://{h}"),
                note: "SSH".into(),
                online: None,
            });
        }
    }
    for (h, online) in tailscale_peers() {
        match has(&v, &h) {
            Some(i) => {
                v[i].online = Some(online);
                if !v[i].note.contains("Tailscale") {
                    v[i].note.push_str(", Tailscale");
                }
            }
            None => v.push(Server {
                name: h.clone(),
                uri: format!("sftp://{h}"),
                note: "Tailscale".into(),
                online: Some(online),
            }),
        }
    }
    // Recent ones first, then what is online, then the rest (stable).
    v.sort_by_key(|s| {
        (
            !s.note.starts_with("recent"),
            match s.online {
                Some(true) => 0,
                None => 1,
                Some(false) => 2,
            },
        )
    });
    v
}

/// The server mount a path is in: its folder, address and label.
pub fn mount_of(p: &Path) -> Option<Mounted> {
    let root = gvfs_root();
    let rest = p.strip_prefix(&root).ok()?;
    let first = rest.components().next()?;
    let name = first.as_os_str().to_string_lossy();
    let (uri, label) = uri_of(&name)?;
    Some(Mounted {
        label,
        path: root.join(first.as_os_str()),
        uri,
    })
}

/// The address of a folder on a server (`sftp://host/home/me/x`), for
/// bookmarks that connect again when the server is not mounted.
pub fn uri_for_path(p: &Path) -> Option<String> {
    use std::os::unix::ffi::OsStrExt;
    let m = mount_of(p)?;
    let rel = p.strip_prefix(&m.path).ok()?;
    let mut s = m.uri.trim_end_matches('/').to_string();
    for c in rel.components() {
        s.push('/');
        for &b in c.as_os_str().as_bytes() {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                s.push(b as char);
            } else {
                s.push_str(&format!("%{b:02X}"));
            }
        }
    }
    Some(s)
}

/// The local folder of a server address when its server is mounted.
pub fn local_for_uri(uri: &str) -> Option<PathBuf> {
    let m = mounted().into_iter().find(|m| same_mount(&m.uri, uri))?;
    let inner = inner_path(uri);
    Some(m.path.join(inner.trim_start_matches('/')))
}

/// Whether `uri` lands in the mount at `mount`: same scheme, server, port
/// and (smb) share; a user name counts only when both have one.
pub fn same_mount(mount: &str, uri: &str) -> bool {
    let (Some(a), Some(b)) = (endpoint(&mount_uri(mount)), endpoint(&mount_uri(uri))) else {
        return false;
    };
    a.scheme == b.scheme
        && a.host.eq_ignore_ascii_case(&b.host)
        && a.port == b.port
        && a.path == b.path
        && (a.user.is_none() || b.user.is_none() || a.user == b.user)
}

/// Whether reading `p` can wait on a network: a server mount (gvfs), sshfs,
/// NFS or SMB. Such folders are read off the window's thread.
pub fn is_remote(p: &Path) -> bool {
    if p.starts_with(gvfs_root()) || crate::media::cached().is_some_and(|m| m.holds(p)) {
        return true;
    }
    let text = std::fs::read_to_string("/proc/self/mounts").unwrap_or_default();
    let mut best: Option<(usize, bool)> = None;
    for line in text.lines() {
        let mut f = line.split_whitespace();
        let (_, Some(mnt), Some(fs)) = (f.next(), f.next(), f.next()) else {
            continue;
        };
        let mnt = mnt.replace("\\040", " ");
        if p.starts_with(&mnt) && best.is_none_or(|(len, _)| mnt.len() >= len) {
            let net = network_fs(fs);
            best = Some((mnt.len(), net));
        }
    }
    best.is_some_and(|(_, net)| net)
}

/// File systems that may wait on a network (or on an automount that has
/// still to reach its server): NFS, SMB, FUSE (sshfs, rclone, gvfs...),
/// 9p, WebDAV and autofs.
pub fn network_fs(fs: &str) -> bool {
    matches!(
        fs,
        "nfs"
            | "nfs4"
            | "cifs"
            | "smb3"
            | "smbfs"
            | "fuse"
            | "9p"
            | "davfs"
            | "autofs"
            | "ceph"
            | "glusterfs"
            | "afs"
    ) || fs.starts_with("fuse.")
}

/// Host aliases from ~/.ssh/config, offered as sftp:// suggestions.
pub fn ssh_hosts() -> Vec<String> {
    let text =
        std::fs::read_to_string(crate::theme::home().join(".ssh/config")).unwrap_or_default();
    let mut v: Vec<String> = text
        .lines()
        .filter_map(|l| {
            let l = l.trim();
            let rest = l
                .strip_prefix("Host ")
                .or_else(|| l.strip_prefix("Host\t"))?;
            Some(
                rest.split_whitespace()
                    .filter(|h| !h.contains(['*', '?', '!']))
                    .map(str::to_string)
                    .collect::<Vec<_>>(),
            )
        })
        .flatten()
        .collect();
    v.dedup();
    v
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bookmark {
    pub uri: String,
    pub label: String,
}

fn bookmarks_file() -> PathBuf {
    crate::theme::config_home().join("gtk-3.0/bookmarks")
}

pub fn bookmarks() -> Vec<Bookmark> {
    let text = std::fs::read_to_string(bookmarks_file()).unwrap_or_default();
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let (uri, label) = l
                .split_once(' ')
                .map(|(u, n)| (u.to_string(), n.to_string()))
                .unwrap_or((l.to_string(), String::new()));
            let label = if label.is_empty() {
                let path = uri.trim_end_matches('/');
                let last = path.rsplit('/').next().unwrap_or(path);
                crate::ops::decode_path(last).to_string_lossy().into_owned()
            } else {
                label
            };
            Bookmark { uri, label }
        })
        .collect()
}

/// Add a folder to the bookmarks (once).
pub fn add_bookmark(path: &Path) -> std::io::Result<bool> {
    // A folder on a server is kept by its address, so the bookmark also
    // works when the server is not mounted (it connects first).
    let uri = uri_for_path(path).unwrap_or_else(|| nirukit::clip::file_uri(path));
    add_bookmark_uri(&uri)
}

/// Add an address (file:// or a server's) to the bookmarks, once.
pub fn add_bookmark_uri(uri: &str) -> std::io::Result<bool> {
    let file = bookmarks_file();
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    if text.lines().any(|l| l.split(' ').next() == Some(uri)) {
        return Ok(false);
    }
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut body = text;
    if !body.is_empty() && !body.ends_with('\n') {
        body.push('\n');
    }
    body.push_str(uri);
    body.push('\n');
    std::fs::write(&file, body)?;
    Ok(true)
}

pub fn remove_bookmark(uri: &str) -> std::io::Result<()> {
    let file = bookmarks_file();
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    let kept: Vec<&str> = text
        .lines()
        .filter(|l| l.split(' ').next() != Some(uri))
        .collect();
    std::fs::write(
        &file,
        if kept.is_empty() {
            String::new()
        } else {
            kept.join("\n") + "\n"
        },
    )
}

fn write_bookmark_lines(lines: &[String]) -> std::io::Result<()> {
    let file = bookmarks_file();
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let body = if lines.is_empty() {
        String::new()
    } else {
        lines.join("\n") + "\n"
    };
    // Written beside and renamed, so GTK programs never read half a list.
    let tmp = file.with_extension("nirufm-tmp");
    std::fs::write(&tmp, body)?;
    std::fs::rename(&tmp, &file)
}

fn bookmark_lines() -> Vec<String> {
    std::fs::read_to_string(bookmarks_file())
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(str::to_string)
        .collect()
}

/// Move the bookmark at position `from` to position `to` (in list order).
pub fn move_bookmark(from: usize, to: usize) -> std::io::Result<()> {
    let mut lines = bookmark_lines();
    if from >= lines.len() || from == to {
        return Ok(());
    }
    let to = to.min(lines.len() - 1);
    let l = lines.remove(from);
    lines.insert(to, l);
    write_bookmark_lines(&lines)
}

/// Give a bookmark its own name; an empty name goes back to the folder name.
pub fn rename_bookmark(uri: &str, label: &str) -> std::io::Result<()> {
    let label = label.trim().replace(['\n', '\r'], " ");
    let lines: Vec<String> = bookmark_lines()
        .into_iter()
        .map(|l| {
            if l.split(' ').next() == Some(uri) {
                if label.is_empty() {
                    uri.to_string()
                } else {
                    format!("{uri} {label}")
                }
            } else {
                l
            }
        })
        .collect();
    write_bookmark_lines(&lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bookmarks_move_and_get_names() {
        let dir = std::env::temp_dir().join(format!("nirufm-bm-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("gtk-3.0")).unwrap();
        std::env::set_var("XDG_CONFIG_HOME", &dir);
        std::fs::write(
            dir.join("gtk-3.0/bookmarks"),
            "file:///a\nfile:///b Bee\nsftp://h/c\n",
        )
        .unwrap();
        move_bookmark(2, 0).unwrap();
        rename_bookmark("file:///a", "Alpha one").unwrap();
        rename_bookmark("file:///b", "").unwrap();
        let text = std::fs::read_to_string(dir.join("gtk-3.0/bookmarks")).unwrap();
        assert_eq!(text, "sftp://h/c\nfile:///a Alpha one\nfile:///b\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn network_file_systems_are_known() {
        for fs in [
            "nfs4",
            "nfs",
            "cifs",
            "smb3",
            "autofs",
            "fuse.sshfs",
            "fuse.gvfsd-fuse",
        ] {
            assert!(network_fs(fs), "{fs}");
        }
        for fs in ["ext4", "btrfs", "tmpfs", "fuseblk", "vfat", "overlay"] {
            assert!(!network_fs(fs), "{fs}");
        }
    }

    #[test]
    fn gvfs_folder_names_become_uris() {
        assert_eq!(
            uri_of("sftp:host=othala,user=niru").unwrap(),
            (
                "sftp://niru@othala".to_string(),
                "niru@othala (sftp)".to_string()
            )
        );
        assert_eq!(
            uri_of("ftp:host=ftp.example.com,port=2121").unwrap().0,
            "ftp://ftp.example.com:2121"
        );
        assert_eq!(
            uri_of("smb-share:server=nas,share=music,user=niru")
                .unwrap()
                .0,
            "smb://niru@nas/music"
        );
        assert!(uri_of("nonsense").is_none());
    }

    #[test]
    fn addresses_split_into_their_parts() {
        let e = endpoint("sftp://niru:secret@yggdrasil:2222/home/niru/My%20Files").unwrap();
        assert_eq!(e.scheme, "sftp");
        assert_eq!(e.user.as_deref(), Some("niru"));
        assert_eq!(e.host, "yggdrasil");
        assert_eq!(e.port, Some(2222));
        assert_eq!(e.path, "/home/niru/My%20Files");
        assert_eq!(
            inner_path("sftp://h/home/niru/My%20Files"),
            "/home/niru/My Files"
        );
        assert_eq!(inner_path("smb://nas/music/rock/80s"), "/rock/80s");
        assert_eq!(inner_path("smb://nas/music"), "");
        assert_eq!(mount_uri("smb://u@nas/music/rock"), "smb://u@nas/music");
        assert_eq!(mount_uri("sftp://macmini/Users/x"), "sftp://macmini");
        let v6 = endpoint("sftp://[fd7a::1]:22/").unwrap();
        assert_eq!((v6.host.as_str(), v6.port), ("fd7a::1", Some(22)));
        assert!(endpoint("sftp://").is_none() && endpoint("nonsense").is_none());
        assert!(same_mount("sftp://niru@othala", "sftp://othala/home"));
        assert!(!same_mount("smb://nas/music", "smb://nas/photos/x"));
        assert!(same_mount("smb://nas/music", "smb://nas/music/x"));
        assert!(!same_mount("sftp://a@h", "sftp://b@h"));
    }

    #[test]
    fn tailscale_devices_without_phones() {
        let v = parse_tailscale(
            r#"{"Self":{"DNSName":"othala.t.ts.net."},"Peer":{
            "a":{"DNSName":"yggdrasil.t.ts.net.","OS":"linux","Online":true},
            "b":{"DNSName":"macmini.t.ts.net.","OS":"macOS","Online":false},
            "c":{"DNSName":"pixel.t.ts.net.","OS":"android","Online":true}}}"#,
        );
        assert_eq!(
            v,
            vec![
                ("macmini".to_string(), false),
                ("yggdrasil".to_string(), true)
            ]
        );
        assert!(parse_tailscale("not json").is_empty());
    }

    #[test]
    fn an_offline_port_is_told_quickly() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let t = std::time::Duration::from_secs(2);
        assert!(check_port("here", "127.0.0.1", port, t).is_ok());
        drop(l);
        let e = check_port("here", "127.0.0.1", port, t).unwrap_err();
        assert!(e.contains("nothing answers on port"), "{e}");
        let e = check_port("nowhere", "no-such-host.invalid", 22, t).unwrap_err();
        assert!(e.contains("not known"), "{e}");
    }
}
