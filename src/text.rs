//! Text comes from NIRUKIT (the suite font, mapped, with cached glyph masks
//! and direct tables for ASCII). What is NIRUFM's own: a file name split
//! over the few lines under an icon.
pub use nirukit::text::{Size, Text};

pub trait NameWrap {
    /// Split a name over at most `lines` lines of `max` pixels, breaking
    /// after separators when possible and ending the last line with "…".
    fn wrap_name(&mut self, s: &str, size: Size, max: i32, lines: usize) -> Vec<String>;
}

impl NameWrap for Text {
    fn wrap_name(&mut self, s: &str, size: Size, max: i32, lines: usize) -> Vec<String> {
        let mut out = Vec::new();
        let mut rest: Vec<char> = s.chars().collect();
        while !rest.is_empty() && out.len() < lines {
            let last = out.len() + 1 == lines;
            let line: String = rest.iter().collect();
            if self.width(&line, size) <= max {
                out.push(line);
                break;
            }
            if last {
                out.push(self.ellipsize(&line, size, max));
                break;
            }
            let mut w = 0.0;
            let mut cut = 0;
            let mut soft = None;
            for (i, c) in rest.iter().enumerate() {
                let a = self.advance(*c, size);
                if (w + a).ceil() as i32 > max {
                    break;
                }
                w += a;
                cut = i + 1;
                if matches!(c, ' ' | '-' | '_' | '.') {
                    soft = Some(i + 1);
                }
            }
            let cut = soft.filter(|s| *s * 2 >= cut).unwrap_or(cut.max(1));
            out.push(rest[..cut].iter().collect());
            rest.drain(..cut);
        }
        out
    }
}
