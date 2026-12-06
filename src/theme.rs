//! NIRU suite colours, on NIRUKIT: its theme files, helpers and built-in
//! base colours; the palette NIRUFM derives from them is its own.
//!
//! The same contract as the other NIRU components: the theme named in
//! `~/.config/niruwm/config.toml`, a user theme file in
//! `~/.config/niruwm/themes/NAME.toml` before the built-in palette, and the
//! optional `[colors]` of `~/.config/niruwm/appearance.toml`. NIRUWM publishes
//! the theme in effect as `_NIRUWM_THEME` on the root window; a change of that
//! property reloads the palette live.
pub use nirukit::theme::{config_home, home};
use nirukit::theme::{luminance, parse_hex, read_toml};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub background: u32,
    pub surface: u32,
    pub foreground: u32,
    pub muted: u32,
    pub border: u32,
    pub accent: u32,
    pub selected: u32,
    pub warning: u32,
    pub error: u32,
}

impl Default for Palette {
    fn default() -> Self {
        builtin("niru-noir").unwrap()
    }
}

impl Palette {
    /// A light theme (Carl Larsson) needs the light icon set.
    pub fn is_light(&self) -> bool {
        luminance(self.background) > 0.5
    }
}

/// NIRUFM's mix of two colours (`x + (y - x) * amount` per channel; it
/// rounds a few channels one step apart from NIRUKIT's `blend`, so the
/// colours stay exactly what they were).
pub fn blend(a: u32, b: u32, amount: f32) -> u32 {
    let mix = |x: u32, y: u32| {
        let x = (x & 0xff) as f32;
        let y = (y & 0xff) as f32;
        (x + (y - x) * amount).round().clamp(0.0, 255.0) as u32
    };
    (mix(a >> 16, b >> 16) << 16) | (mix(a >> 8, b >> 8) << 8) | mix(a, b)
}

fn builtin(name: &str) -> Option<Palette> {
    // The base colours are NIRUKIT's; the surface and selection tints are
    // NIRUFM's own.
    let [background, foreground, muted, border, accent] = nirukit::theme::builtin_colors(name)?;
    Some(Palette {
        background,
        surface: blend(background, foreground, 0.05),
        foreground,
        muted,
        border,
        accent,
        selected: blend(background, accent, 0.28),
        warning: 0xd7b36a,
        error: 0xd77a7a,
    })
}

/// The theme name from the WM (`_NIRUWM_THEME`) or the configuration file.
pub fn configured_theme(base: &Path) -> String {
    read_toml(&base.join("niruwm/config.toml"))
        .and_then(|v| v.get("theme")?.as_str().map(str::to_string))
        .unwrap_or_else(|| "niru-noir".to_string())
}

/// The suite's terminal (`terminal` in the NIRUWM configuration, the one on
/// Super+Enter). Without one: NIRUTERM when installed, else kitty.
pub fn configured_terminal(base: &Path) -> Vec<String> {
    let set: Vec<String> = read_toml(&base.join("niruwm/config.toml"))
        .and_then(|v| {
            v.get("terminal")?.as_array().map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(str::to_string))
                    .collect()
            })
        })
        .unwrap_or_default();
    if let Some(first) = set.first() {
        if crate::archive::have(first) {
            return set;
        }
    }
    let fallback = if crate::archive::have("niruterm") {
        "niruterm"
    } else {
        "kitty"
    };
    vec![fallback.to_string()]
}

/// The font size of the suite (`font_size` in the NIRUWM configuration).
pub fn configured_font_size(base: &Path) -> Option<f32> {
    let v = read_toml(&base.join("niruwm/config.toml"))?;
    let size = v.get("font_size")?;
    size.as_float()
        .or_else(|| size.as_integer().map(|i| i as f32 as f64))
        .map(|f| f as f32)
        .filter(|f| (8.0..=40.0).contains(f))
}

pub fn configured_font_path(base: &Path) -> Option<String> {
    let v = read_toml(&base.join("niruwm/config.toml"))?;
    let p = v.get("font_path")?.as_str()?;
    let p = p
        .strip_prefix("~/")
        .map_or_else(|| PathBuf::from(p), |rest| home().join(rest));
    p.is_file().then(|| p.to_string_lossy().into_owned())
}

pub fn load(base: &Path, name: &str) -> Palette {
    let mut p = builtin(name).unwrap_or_default();
    let mut apply = |table: &toml::Value| {
        let get = |key: &str, old: u32| {
            table
                .get(key)
                .and_then(|v| v.as_str())
                .and_then(parse_hex)
                .unwrap_or(old)
        };
        p.background = get("background", p.background);
        p.surface = get("surface", p.surface);
        p.foreground = get("foreground", p.foreground);
        p.muted = get("muted", p.muted);
        p.border = get("border", p.border);
        p.accent = get("accent", get("focus", p.accent));
        p.selected = get("selected", p.selected);
        p.warning = get("warning", p.warning);
        p.error = get("error", p.error);
    };
    let theme_file = base.join("niruwm/themes").join(format!("{name}.toml"));
    if let Some(theme) = read_toml(&theme_file) {
        apply(theme.get("colors").unwrap_or(&theme));
    } else if let Some(appearance) = read_toml(&base.join("niruwm/appearance.toml")) {
        if appearance.get("schema").and_then(|v| v.as_integer()) == Some(1) {
            if let Some(colors) = appearance.get("colors") {
                apply(colors);
            }
        }
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_builtin_theme_loads_and_carl_larsson_is_light() {
        for name in [
            "niru-noir",
            "niru-nord",
            "niru-forest-vigil",
            "niru-winter-nights",
        ] {
            assert!(builtin(name).is_some(), "{name}");
        }
        assert!(builtin("niru-carl-larsson").unwrap().is_light());
        assert!(!builtin("niru-noir").unwrap().is_light());
    }

    #[test]
    fn a_user_theme_file_wins_over_the_builtin_palette() {
        let dir = std::env::temp_dir().join(format!("nirufm-theme-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("niruwm/themes")).unwrap();
        std::fs::write(
            dir.join("niruwm/themes/mine.toml"),
            "[colors]\nbackground = \"101010\"\naccent = \"#ff8800\"\n",
        )
        .unwrap();
        let p = load(&dir, "mine");
        assert_eq!(p.background, 0x101010);
        assert_eq!(p.accent, 0xff8800);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
