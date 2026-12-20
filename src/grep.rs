//! Searching the text in files, for the search below a folder (Ctrl+Shift+F
//! or Tab in the search field). Like the name search, case and accents do
//! not matter and every word typed must be on the same line. Binary files,
//! files over 50 MB and the folders of tools (.git, node_modules, target)
//! are left out.
use std::path::Path;

/// The first line that holds every word, and how many lines do.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    /// Counted from 1.
    pub line: usize,
    pub text: String,
    pub count: usize,
}

const MAX_SIZE: u64 = 50 << 20;

/// Folders a text search does not go into.
pub fn skip_dir(name: &str) -> bool {
    matches!(
        name,
        ".git" | ".hg" | ".svn" | "node_modules" | "target" | "__pycache__" | ".venv" | ".cache"
    )
}

pub fn search_file(p: &Path, words: &[String]) -> Option<Hit> {
    if words.is_empty() {
        return None;
    }
    let meta = std::fs::metadata(p).ok()?;
    if !meta.is_file() || meta.len() > MAX_SIZE || meta.len() == 0 {
        return None;
    }
    let data = std::fs::read(p).ok()?;
    search_bytes(&data, words)
}

pub fn search_bytes(data: &[u8], words: &[String]) -> Option<Hit> {
    // A NUL near the start: a binary file.
    if data[..data.len().min(8192)].contains(&0) {
        return None;
    }
    let text = String::from_utf8_lossy(data);
    // Most files hold none of it: one look at the whole text first.
    let all = crate::filter::fold(&text);
    if !words.iter().all(|w| all.contains(w.as_str())) {
        return None;
    }
    let mut first: Option<(usize, &str)> = None;
    let mut count = 0;
    for (n, line) in text.lines().enumerate() {
        if crate::filter::matches(line, words) {
            count += 1;
            first.get_or_insert((n + 1, line));
        }
    }
    let (line, t) = first?;
    Some(Hit {
        line,
        text: t.to_string(),
        count,
    })
}

/// How a hit is listed: "notes/todo.md:12  buy milk" (+ more lines).
pub fn label(rel: &str, hit: &Hit) -> String {
    let snippet: String = hit
        .text
        .trim()
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(90)
        .collect();
    let more = if hit.count > 1 {
        format!("  (+{} lines)", hit.count - 1)
    } else {
        String::new()
    };
    format!("{rel}:{}  {snippet}{more}", hit.line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_words_on_one_line_like_the_name_search() {
        let w = crate::filter::words("Midsommar ÖL");
        let text =
            "first line\nwe drink öl at\tmidsommar\nmidsommar again, no beer\nMIDSOMMAR öl\n";
        let h = search_bytes(text.as_bytes(), &w).unwrap();
        assert_eq!(h.line, 2);
        assert_eq!(h.count, 2);
        assert_eq!(
            label("a/b.txt", &h),
            "a/b.txt:2  we drink öl at midsommar  (+1 lines)"
        );
        assert!(search_bytes(b"midsommar\nol", &w).is_none());
        assert!(search_bytes(b"\0\x01midsommar ol", &w).is_none());
        assert!(skip_dir(".git") && skip_dir("node_modules") && !skip_dir("src"));
    }
}
