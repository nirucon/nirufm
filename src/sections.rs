//! Year and month headings in the icon and thumbnail views, for photo trees
//! kept as `YEAR/YEAR-MONTH/files` (`2024/2024-03/IMG_0001.jpg`).
//!
//! Each item gets a heading from its folder names only (nothing is read):
//! a `2024-03` folder is under "2024", a photo in `2024-03` is under
//! "March 2024", one in `2024` under "2024". Headings are shown when every
//! item has one, each heading's items are together (a listing by date, or
//! one month), and at least one heading holds more than one item.
use std::path::Path;

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// "2024" for a year folder name.
fn year(s: &str) -> Option<u32> {
    if s.len() != 4 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let y: u32 = s.parse().ok()?;
    (1800..=2200).contains(&y).then_some(y)
}

/// (2024, 3) for "2024-03".
fn year_month(s: &str) -> Option<(u32, usize)> {
    let (y, m) = s.split_once('-')?;
    let y = year(y)?;
    if m.len() != 2 || !m.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let m: usize = m.parse().ok()?;
    (1..=12).contains(&m).then_some((y, m))
}

/// The heading an item is listed under, from its own name (a year-month
/// folder) or its folder's name.
pub fn key_for(is_dir: bool, path: &Path) -> Option<String> {
    let name = |p: &Path| p.file_name().and_then(|n| n.to_str()).map(str::to_string);
    if is_dir {
        if let Some((y, _)) = name(path).as_deref().and_then(year_month) {
            return Some(y.to_string());
        }
    }
    let parent = name(path.parent()?)?;
    if let Some((y, m)) = year_month(&parent) {
        return Some(format!("{} {y}", MONTHS[m - 1]));
    }
    year(&parent).map(|y| y.to_string())
}

/// The runs of headings: (first item, heading), or None when headings
/// would not help (see the module notes).
pub fn group<I: IntoIterator<Item = Option<String>>>(keys: I) -> Option<Vec<(usize, String)>> {
    let mut runs: Vec<(usize, String)> = Vec::new();
    let mut n = 0;
    for (i, k) in keys.into_iter().enumerate() {
        let k = k?;
        n = i + 1;
        if runs.last().is_none_or(|(_, last)| *last != k) {
            if runs.iter().any(|(_, seen)| *seen == k) {
                return None;
            }
            runs.push((i, k));
        }
    }
    if runs.is_empty() || runs.len() == n {
        return None;
    }
    Some(runs)
}

/// Where the headings and items go in a grid of `cols` columns.
#[derive(Debug, Clone, PartialEq)]
pub struct Sections {
    pub starts: Vec<usize>,
    pub labels: Vec<String>,
    /// The top of each heading, from the top of the grid.
    pub tops: Vec<i32>,
    pub total: i32,
    pub count: usize,
    pub cols: usize,
    pub cell_h: i32,
    pub head_h: i32,
}

impl Sections {
    pub fn layout(
        runs: Vec<(usize, String)>,
        count: usize,
        cols: usize,
        cell_h: i32,
        head_h: i32,
    ) -> Self {
        let cols = cols.max(1);
        let (starts, labels): (Vec<usize>, Vec<String>) = runs.into_iter().unzip();
        let mut tops = Vec::with_capacity(starts.len());
        let mut y = 0;
        for (s, first) in starts.iter().enumerate() {
            tops.push(y);
            let end = starts.get(s + 1).copied().unwrap_or(count);
            let rows = (end - first).div_ceil(cols) as i32;
            y += head_h + rows * cell_h;
        }
        Sections {
            starts,
            labels,
            tops,
            total: y,
            count,
            cols,
            cell_h,
            head_h,
        }
    }

    fn section_of(&self, i: usize) -> usize {
        self.starts.partition_point(|s| *s <= i).saturating_sub(1)
    }

    fn len(&self, s: usize) -> usize {
        self.starts.get(s + 1).copied().unwrap_or(self.count) - self.starts[s]
    }

    /// Column and top (from the top of the grid) of item `i`.
    pub fn pos(&self, i: usize) -> (usize, i32) {
        let s = self.section_of(i);
        let k = i - self.starts[s];
        (
            k % self.cols,
            self.tops[s] + self.head_h + (k / self.cols) as i32 * self.cell_h,
        )
    }

    /// The item above or below `i`: the same column in the row before or
    /// after, across headings.
    pub fn vertical(&self, i: usize, up: bool) -> usize {
        if self.count == 0 {
            return 0;
        }
        let s = self.section_of(i);
        let k = i - self.starts[s];
        let (row, col) = (k / self.cols, k % self.cols);
        if up {
            if row > 0 {
                i - self.cols
            } else if s > 0 {
                let len = self.len(s - 1);
                let last = (len - 1) / self.cols;
                self.starts[s - 1] + (last * self.cols + col).min(len - 1)
            } else {
                i
            }
        } else {
            let len = self.len(s);
            if (row + 1) * self.cols < len {
                self.starts[s] + (k + self.cols).min(len - 1)
            } else if s + 1 < self.starts.len() {
                self.starts[s + 1] + col.min(self.len(s + 1) - 1)
            } else {
                i
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headings_come_from_folder_names() {
        let k = |d, p: &str| key_for(d, Path::new(p));
        assert_eq!(k(true, "/m/photos/2024/2024-03").as_deref(), Some("2024"));
        assert_eq!(
            k(false, "/m/photos/2024/2024-03/a.jpg").as_deref(),
            Some("March 2024")
        );
        assert_eq!(k(false, "/m/photos/2024/a.jpg").as_deref(), Some("2024"));
        assert_eq!(k(true, "/m/photos/2024/edits").as_deref(), Some("2024"));
        assert_eq!(k(true, "/m/photos/2024").as_deref(), None);
        assert_eq!(k(false, "/m/photos/2024-13/a.jpg"), None);
        assert_eq!(k(false, "/home/u/Pictures/a.jpg"), None);
        assert_eq!(k(false, "/m/1066/a.jpg"), None);
    }

    #[test]
    fn headings_only_when_they_group() {
        let s = |v: &[&str]| v.iter().map(|k| Some(k.to_string())).collect::<Vec<_>>();
        // A month listed by date: two headings.
        assert_eq!(
            group(s(&["March 2024", "March 2024", "April 2024"])),
            Some(vec![(0, "March 2024".into()), (2, "April 2024".into())])
        );
        // One heading for a whole month folder.
        assert_eq!(group(s(&["2024", "2024"])), Some(vec![(0, "2024".into())]));
        // Year folders each under their own year: no headings.
        assert_eq!(group(s(&["2023", "2024"])), None);
        // Mixed up (by name across months): no headings.
        assert_eq!(group(s(&["March 2024", "April 2024", "March 2024"])), None);
        // An item without one: no headings.
        assert_eq!(
            group(vec![Some("2024".to_string()), None, Some("2024".into())]),
            None
        );
        assert_eq!(group(Vec::<Option<String>>::new()), None);
    }

    #[test]
    fn items_flow_under_their_headings() {
        // 5 in March, 2 in April, 3 columns, rows 100, headings 30.
        let runs = vec![(0, "March 2024".to_string()), (5, "April 2024".to_string())];
        let s = Sections::layout(runs, 7, 3, 100, 30);
        assert_eq!(s.tops, [0, 230]);
        assert_eq!(s.total, 230 + 130);
        assert_eq!(s.pos(0), (0, 30));
        assert_eq!(s.pos(4), (1, 130));
        assert_eq!(s.pos(5), (0, 260));
        assert_eq!(s.pos(6), (1, 260));
        // Down from the first row goes to the second; from the last row of
        // March to April in the same column (or its last item).
        assert_eq!(s.vertical(1, false), 4);
        assert_eq!(s.vertical(2, false), 4);
        assert_eq!(s.vertical(4, false), 6);
        assert_eq!(s.vertical(3, false), 5);
        assert_eq!(s.vertical(6, false), 6);
        // Up from April goes to March's last row.
        assert_eq!(s.vertical(5, true), 3);
        assert_eq!(s.vertical(6, true), 4);
        assert_eq!(s.vertical(4, true), 1);
        assert_eq!(s.vertical(0, true), 0);
    }
}
