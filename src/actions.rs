//! Your own entries in the right-click menu, from
//! `~/.config/nirufm/actions.toml`:
//!
//! ```toml
//! [[action]]
//! name = "Convert to MP3"
//! command = "ffmpeg -n -i %f %n.mp3"
//! types = ["audio/*"]          # MIME types; or extensions = ["wav", "flac"]
//! multiple = true              # shown for several files too (run once each)
//! ```
//!
//! In `command`: `%f` the file (the command runs once per file), `%F` all
//! the files chosen (once), `%n` the file without its extension, `%d` the
//! folder. Every value is quoted for the shell, so any name is safe.
//! `folders = true` offers it on folders, `terminal = true` runs it in a
//! terminal (to see what it prints).
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Action {
    pub name: String,
    pub command: String,
    pub types: Vec<String>,
    pub extensions: Vec<String>,
    pub multiple: bool,
    pub folders: bool,
    pub terminal: bool,
}

pub fn file() -> PathBuf {
    crate::theme::config_home().join("nirufm/actions.toml")
}

/// The actions of the file, or why it cannot be read.
pub fn load() -> Result<Vec<Action>, String> {
    match std::fs::read_to_string(file()) {
        Ok(text) => parse(&text),
        Err(_) => Ok(Vec::new()),
    }
}

pub fn parse(text: &str) -> Result<Vec<Action>, String> {
    let t: toml::Table = text
        .parse()
        .map_err(|e: toml::de::Error| format!("actions.toml: {}", e.message()))?;
    let Some(list) = t.get("action").and_then(|a| a.as_array()) else {
        return Ok(Vec::new());
    };
    let strs = |v: Option<&toml::Value>| -> Vec<String> {
        match v {
            Some(toml::Value::String(s)) => vec![s.to_lowercase()],
            Some(toml::Value::Array(a)) => a
                .iter()
                .filter_map(|x| x.as_str().map(|s| s.trim_start_matches('.').to_lowercase()))
                .collect(),
            _ => Vec::new(),
        }
    };
    let mut out = Vec::new();
    for (i, a) in list.iter().enumerate() {
        let Some(a) = a.as_table() else { continue };
        let get = |k: &str| a.get(k).and_then(|v| v.as_str()).map(str::to_string);
        let (Some(name), Some(command)) = (get("name"), get("command")) else {
            return Err(format!(
                "actions.toml: action {} needs name and command",
                i + 1
            ));
        };
        let flag = |k: &str| a.get(k).and_then(|v| v.as_bool()).unwrap_or(false);
        out.push(Action {
            name,
            command,
            types: strs(a.get("types")),
            extensions: strs(a.get("extensions")),
            multiple: flag("multiple"),
            folders: flag("folders"),
            terminal: flag("terminal"),
        });
    }
    Ok(out)
}

impl Action {
    /// Whether it is offered for these items: (path, MIME type, folder).
    pub fn fits(&self, items: &[(PathBuf, String, bool)]) -> bool {
        if items.is_empty() || (items.len() > 1 && !self.multiple) {
            return false;
        }
        items.iter().all(|(p, mime, dir)| {
            if *dir {
                return self.folders;
            }
            let any = self.types.is_empty() && self.extensions.is_empty();
            let by_type = self.types.iter().any(|t| match t.strip_suffix("/*") {
                Some(top) => mime.split('/').next() == Some(top),
                None => t == mime || t == "*",
            });
            let ext = p
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            any || by_type || self.extensions.contains(&ext)
        })
    }

    /// The shell lines to run for `files` in `dir`.
    pub fn lines(&self, files: &[PathBuf], dir: &Path) -> Vec<String> {
        let all: Vec<String> = files.iter().map(|f| quote(&f.to_string_lossy())).collect();
        let d = quote(&dir.to_string_lossy());
        if self.command.contains("%f") || self.command.contains("%n") {
            files
                .iter()
                .map(|f| {
                    let stem = f.with_extension("");
                    expand(
                        &self.command,
                        &[
                            ('f', quote(&f.to_string_lossy())),
                            ('n', quote(&stem.to_string_lossy())),
                            ('F', all.join(" ")),
                            ('d', d.clone()),
                        ],
                    )
                })
                .collect()
        } else {
            vec![expand(
                &self.command,
                &[('F', all.join(" ")), ('d', d.clone())],
            )]
        }
    }
}

fn expand(cmd: &str, vals: &[(char, String)]) -> String {
    let mut out = String::new();
    let mut it = cmd.chars().peekable();
    while let Some(c) = it.next() {
        if c == '%' {
            match it.peek().copied() {
                Some('%') => {
                    it.next();
                    out.push('%');
                    continue;
                }
                Some(k) => {
                    if let Some((_, v)) = vals.iter().find(|(c, _)| *c == k) {
                        it.next();
                        out.push_str(v);
                        continue;
                    }
                }
                None => {}
            }
        }
        out.push(c);
    }
    out
}

/// `s` in single quotes for sh.
pub fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actions_are_read_matched_and_quoted() {
        let v = parse(
            r#"
[[action]]
name = "To MP3"
command = "ffmpeg -i %f %n.mp3 # 100%%"
types = ["audio/*"]
multiple = true

[[action]]
name = "Count"
command = "wc -l %F > %d/count.txt"
extensions = [".TXT"]
"#,
        )
        .unwrap();
        assert_eq!(v.len(), 2);
        let a = (
            PathBuf::from("/m/it's.wav"),
            "audio/x-wav".to_string(),
            false,
        );
        let t = (PathBuf::from("/m/b.txt"), "text/plain".to_string(), false);
        assert!(v[0].fits(&[a.clone(), a.clone()]) && !v[0].fits(std::slice::from_ref(&t)));
        assert!(v[1].fits(std::slice::from_ref(&t)) && !v[1].fits(&[t.clone(), t.clone()]));
        assert!(!v[1].fits(&[(PathBuf::from("/m"), "inode/directory".into(), true)]));
        assert_eq!(
            v[0].lines(std::slice::from_ref(&a.0), Path::new("/m")),
            ["ffmpeg -i '/m/it'\\''s.wav' '/m/it'\\''s'.mp3 # 100%"]
        );
        assert_eq!(
            v[1].lines(std::slice::from_ref(&t.0), Path::new("/m")),
            ["wc -l '/m/b.txt' > '/m'/count.txt"]
        );
        assert!(parse("[[action]]\nname = \"x\"\n").is_err());
        assert!(parse("").unwrap().is_empty());
    }
}
