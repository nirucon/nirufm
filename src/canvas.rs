//! Drawing comes from NIRUKIT: NIRUFM keeps one canvas the size of the
//! window (a single tile at the origin) and sends it in one copy.
pub use nirukit::canvas::{Canvas, Image, Rect};

pub trait Shrink {
    /// `r` with `d` pixels taken off every side, never narrower or lower
    /// than nothing (NIRUKIT's `inset` lets the size go negative).
    fn shrink(&self, d: i32) -> Rect;
}

impl Shrink for Rect {
    fn shrink(&self, d: i32) -> Rect {
        Rect::new(
            self.x + d,
            self.y + d,
            (self.w - 2 * d).max(0),
            (self.h - 2 * d).max(0),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shrink_stops_at_nothing_and_grows_with_a_negative_amount() {
        assert_eq!(Rect::new(0, 0, 10, 4).shrink(1), Rect::new(1, 1, 8, 2));
        assert_eq!(Rect::new(5, 5, 3, 3).shrink(2), Rect::new(7, 7, 0, 0));
        assert_eq!(Rect::new(5, 5, 3, 3).shrink(-1), Rect::new(4, 4, 5, 5));
    }

    #[test]
    fn the_window_canvas_fills_and_clips() {
        let mut c = Canvas::new(10, 10);
        c.fill(Rect::new(-5, -5, 8, 8), 0xffffff);
        assert_eq!(c.get(0, 0), 0xffffff);
        assert_eq!(c.get(3, 0), 0);
        c.set_clip(Rect::new(5, 5, 5, 5));
        c.fill(Rect::new(0, 0, 10, 10), 0x123456);
        assert_eq!(c.get(4, 4), 0);
        assert_eq!(c.get(5, 5), 0x123456);
        c.unclip();
        c.frame(Rect::new(0, 0, 10, 10), 0x00ff00, 1);
        assert_eq!(c.get(9, 9), 0x00ff00);
        assert_eq!(c.get(1, 1), 0xffffff);
    }
}
