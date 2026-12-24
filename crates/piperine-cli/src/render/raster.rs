//! `Raster`: a canvas of RGB pixels, what is drawn on it, and the canvas as a PNG.

use std::io::{self, Write};
use std::ops::Range;

use piperine_api::plot::Rectangle;

/// Where a text's anchor is, as the SVG's `text-anchor`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAnchor {
    /// The text starts at the point.
    Start,
    /// The text is centred on the point.
    Middle,
    /// The text ends at the point.
    End,
}

/// A canvas of RGB pixels, white at first.
pub struct Raster {
    /// Pixels in a row.
    width: u32,
    /// Rows.
    height: u32,
    /// Three bytes a pixel, row by row from the top.
    rgb: Vec<u8>,
}

impl Raster {
    /// A white canvas.
    pub fn new(width: u32, height: u32) -> Raster {
        Raster { width, height, rgb: vec![0xff; width as usize * height as usize * 3] }
    }

    /// Pixels in a row.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Rows.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// The colour of the pixel `x`, `y`, both inside the canvas.
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 3] {
        let at = (y as usize * self.width as usize + x as usize) * 3;
        [self.rgb[at], self.rgb[at + 1], self.rgb[at + 2]]
    }

    /// A line between two points in the SVG's coordinates, `stroke` pixels wide: every pixel whose centre is within
    /// half the stroke of the segment takes `color`. A pixel's centre is half a pixel right of and below its corner;
    /// what falls outside the canvas is not drawn.
    pub fn line(&mut self, from: (f64, f64), to: (f64, f64), stroke: f64, color: [u8; 3]) {
        let reach = stroke / 2.0;
        let columns = Raster::centres(from.0.min(to.0) - reach, from.0.max(to.0) + reach, self.width);
        for y in Raster::centres(from.1.min(to.1) - reach, from.1.max(to.1) + reach, self.height) {
            for x in columns.clone() {
                if Raster::distance((f64::from(x) + 0.5, f64::from(y) + 0.5), from, to) <= reach {
                    self.paint(x, y, color);
                }
            }
        }
    }

    /// The four sides of `area`, one pixel wide.
    pub fn rectangle(&mut self, area: Rectangle, color: [u8; 3]) {
        let (left, top, right, bottom) = (area.left, area.top, area.left + area.width, area.top + area.height);
        for (from, to) in [((left, top), (right, top)), ((right, top), (right, bottom)), ((right, bottom), (left, bottom)), ((left, bottom), (left, top))] {
            self.line(from, to, 1.0, color);
        }
    }

    /// The pixels of a row or a column of `length` whose centres lie in `[low, high]`.
    fn centres(low: f64, high: f64, length: u32) -> Range<u32> {
        let inside = |at: f64| at.max(0.0).min(f64::from(length)) as u32;
        inside((low - 0.5).ceil())..inside((high - 0.5).floor() + 1.0)
    }

    /// The distance of `point` from the segment between `from` and `to`.
    fn distance(point: (f64, f64), from: (f64, f64), to: (f64, f64)) -> f64 {
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let squared = dx * dx + dy * dy;
        let along = if squared > 0.0 { (((point.0 - from.0) * dx + (point.1 - from.1) * dy) / squared).clamp(0.0, 1.0) } else { 0.0 };
        (point.0 - from.0 - along * dx).hypot(point.1 - from.1 - along * dy)
    }

    /// Colours the pixel `x`, `y`, both inside the canvas.
    fn paint(&mut self, x: u32, y: u32, color: [u8; 3]) {
        let at = (y as usize * self.width as usize + x as usize) * 3;
        self.rgb[at..at + 3].copy_from_slice(&color);
    }

    /// `text` with its anchor at `at`: the start, the middle or the end; `vertical` turns it a quarter turn, as the y
    /// axis title.
    pub fn text(&mut self, _at: (f64, f64), _anchor: TextAnchor, _vertical: bool, _text: &str, _color: [u8; 3]) {
        // not built yet (cli-packages T28): the image is refused before anything draws
    }

    /// The canvas as a PNG: 8-bit RGB, one zlib stream, filter 0.
    pub fn png(&self, _out: &mut dyn Write) -> io::Result<()> {
        Err(io::Error::new(io::ErrorKind::Unsupported, "writing a canvas as a PNG is not built yet (cli-packages T28)"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A canvas read back as the set of its pixels that are not white.
    struct Drawn;

    impl Drawn {
        const BLACK: [u8; 3] = [0, 0, 0];

        fn pixels(raster: &Raster) -> Vec<(u32, u32)> {
            (0..raster.height()).flat_map(|y| (0..raster.width()).map(move |x| (x, y))).filter(|&(x, y)| raster.pixel(x, y) != [0xff; 3]).collect()
        }
    }

    #[test]
    fn a_new_canvas_is_white() {
        let raster = Raster::new(3, 2);
        assert_eq!((raster.width(), raster.height()), (3, 2));
        assert_eq!(Drawn::pixels(&raster), []);
    }

    #[test]
    fn a_horizontal_line_colours_its_row() {
        // centres 1.5 to 4.5 of row 2 are on the segment; 0.5 and 5.5 are a pixel from its ends, rows 1 and 3 a pixel off
        let mut raster = Raster::new(6, 5);
        raster.line((1.5, 2.5), (4.5, 2.5), 1.0, [10, 20, 30]);
        assert_eq!(Drawn::pixels(&raster), [(1, 2), (2, 2), (3, 2), (4, 2)]);
        assert_eq!(raster.pixel(3, 2), [10, 20, 30]);
        // on the edge between two rows both are half a pixel away, within half of the stroke
        let mut raster = Raster::new(4, 4);
        raster.line((1.5, 2.0), (2.5, 2.0), 1.0, Drawn::BLACK);
        assert_eq!(Drawn::pixels(&raster), [(1, 1), (2, 1), (1, 2), (2, 2)]);
    }

    #[test]
    fn a_diagonal_line_is_connected() {
        // at 45 degrees the pixels beside the diagonal are 0.707 from it, further than half a stroke of 1
        let mut raster = Raster::new(8, 8);
        raster.line((0.5, 0.5), (7.5, 7.5), 1.0, Drawn::BLACK);
        assert_eq!(Drawn::pixels(&raster), (0..8).map(|k| (k, k)).collect::<Vec<_>>());
        // a shallow line has a pixel in every column, never more than a row from the one before it
        let mut raster = Raster::new(10, 4);
        raster.line((0.5, 0.5), (9.5, 3.5), 1.0, Drawn::BLACK);
        let rows: Vec<u32> = (0..10).map(|x| (0..4).find(|&y| raster.pixel(x, y) == Drawn::BLACK).expect("a pixel in every column")).collect();
        assert!(rows.windows(2).all(|pair| pair[1] == pair[0] || pair[1] == pair[0] + 1), "{rows:?}");
        assert_eq!((rows[0], rows[9]), (0, 3));
    }

    #[test]
    fn a_line_outside_the_canvas_draws_only_what_is_inside() {
        let mut raster = Raster::new(4, 4);
        raster.line((10.0, 10.0), (20.0, 20.0), 1.0, Drawn::BLACK);
        raster.line((-20.0, -3.0), (-10.0, -3.0), 1.0, Drawn::BLACK);
        raster.line((f64::NAN, 1.0), (2.0, f64::NAN), 1.0, Drawn::BLACK);
        assert_eq!(Drawn::pixels(&raster), []);
        raster.line((-10.0, 1.5), (20.0, 1.5), 1.0, Drawn::BLACK);
        assert_eq!(Drawn::pixels(&raster), [(0, 1), (1, 1), (2, 1), (3, 1)]);
    }

    #[test]
    fn a_rectangle_is_its_four_sides() {
        // left 1.5 and right 5.5 are columns 1 and 5, top 1.5 and bottom 4.5 rows 1 and 4
        let mut raster = Raster::new(8, 7);
        raster.rectangle(Rectangle { left: 1.5, top: 1.5, width: 4.0, height: 3.0 }, Drawn::BLACK);
        let border: Vec<(u32, u32)> = (1..=4).flat_map(|y| (1..=5).map(move |x| (x, y))).filter(|&(x, y)| x == 1 || x == 5 || y == 1 || y == 4).collect();
        assert_eq!(Drawn::pixels(&raster), border);
    }
}
