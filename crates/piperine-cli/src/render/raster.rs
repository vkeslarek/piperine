//! `Raster`: a canvas of RGB pixels, what is drawn on it, and the canvas as a PNG.

use std::io::{self, Write};
use std::ops::Range;

use flate2::Compression;
use flate2::write::ZlibEncoder;
use piperine_api::plot::Rectangle;

use crate::render::bitmap_font::BitmapFont;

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
    /// Pixels from one character of a text to the next.
    const ADVANCE: i64 = 6;

    /// The first eight bytes of a PNG.
    const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n'];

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
    /// axis title, so that it reads upward. The anchor is on the baseline, as in the SVG; a character takes
    /// [`Raster::ADVANCE`] pixels along the text and stands on the seven above the baseline.
    pub fn text(&mut self, at: (f64, f64), anchor: TextAnchor, vertical: bool, text: &str, color: [u8; 3]) {
        let length = text.chars().count() as i64 * Raster::ADVANCE;
        let start = match anchor {
            TextAnchor::Start => 0,
            TextAnchor::Middle => -length / 2,
            TextAnchor::End => -length,
        };
        let origin = (at.0.round() as i64, at.1.round() as i64);
        for (index, character) in text.chars().enumerate() {
            let left = start + index as i64 * Raster::ADVANCE;
            for (row, dots) in (0..).zip(BitmapFont::glyph(character)) {
                for column in (0..BitmapFont::COLUMNS).filter(|column| dots & (1 << (BitmapFont::COLUMNS - 1 - column)) != 0) {
                    // the dot's pixel along the text and, negative, above the baseline
                    let (along, above) = (left + i64::from(column), row - i64::from(BitmapFont::ROWS));
                    let pixel = if vertical { (origin.0 + above, origin.1 - 1 - along) } else { (origin.0 + along, origin.1 + above) };
                    self.dot(pixel, color);
                }
            }
        }
    }

    /// The canvas as a PNG: 8-bit RGB, one zlib stream, filter 0.
    pub fn png(&self, out: &mut dyn Write) -> io::Result<()> {
        let mut header = Vec::with_capacity(13);
        header.extend_from_slice(&self.width.to_be_bytes());
        header.extend_from_slice(&self.height.to_be_bytes());
        // bit depth, colour type RGB, and the only compression, filter and interlace methods used here
        header.extend_from_slice(&[8, 2, 0, 0, 0]);
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
        for row in self.rgb.chunks((self.width as usize * 3).max(1)) {
            encoder.write_all(&[0])?;
            encoder.write_all(row)?;
        }
        out.write_all(&Raster::SIGNATURE)?;
        Raster::chunk(out, *b"IHDR", &header)?;
        Raster::chunk(out, *b"IDAT", &encoder.finish()?)?;
        Raster::chunk(out, *b"IEND", &[])
    }

    /// Writes one chunk: the length of `data`, the chunk's name, `data`, and the CRC of the name and the data.
    fn chunk(out: &mut dyn Write, name: [u8; 4], data: &[u8]) -> io::Result<()> {
        let length = u32::try_from(data.len()).map_err(io::Error::other)?;
        let mut crc = crc32fast::Hasher::new();
        crc.update(&name);
        crc.update(data);
        out.write_all(&length.to_be_bytes())?;
        out.write_all(&name)?;
        out.write_all(data)?;
        out.write_all(&crc.finalize().to_be_bytes())
    }

    /// Colours the pixel at `at`, when it is inside the canvas.
    fn dot(&mut self, at: (i64, i64), color: [u8; 3]) {
        if let (Ok(x), Ok(y)) = (u32::try_from(at.0), u32::try_from(at.1))
            && x < self.width
            && y < self.height
        {
            self.paint(x, y, color);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use super::*;

    /// A PNG read back: its chunks, and the scanlines of its `IDAT`.
    struct Written;

    impl Written {
        /// The canvas as the bytes of its PNG.
        fn png(raster: &Raster) -> Vec<u8> {
            let mut bytes = Vec::new();
            raster.png(&mut bytes).expect("a vector takes writes");
            bytes
        }

        /// The chunks as (name, data, the CRC written).
        fn chunks(bytes: &[u8]) -> Vec<([u8; 4], Vec<u8>, u32)> {
            let word = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().expect("four bytes"));
            let mut chunks = Vec::new();
            let mut at = 8;
            while at < bytes.len() {
                let length = word(at) as usize;
                chunks.push((bytes[at + 4..at + 8].try_into().expect("a name"), bytes[at + 8..at + 8 + length].to_vec(), word(at + 8 + length)));
                at += 12 + length;
            }
            assert_eq!(at, bytes.len());
            chunks
        }

        /// The `IDAT`, the second chunk, inflated.
        fn scanlines(bytes: &[u8]) -> Vec<u8> {
            let mut lines = Vec::new();
            flate2::read::ZlibDecoder::new(Written::chunks(bytes)[1].1.as_slice()).read_to_end(&mut lines).expect("a zlib stream");
            lines
        }
    }

    /// A canvas read back as the set of its pixels that are not white.
    struct Drawn;

    impl Drawn {
        /// The colour the tests draw in.
        const BLACK: [u8; 3] = [0, 0, 0];

        /// The pixels that are not white, row by row.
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

    #[test]
    fn text_starts_ends_or_centres_on_its_anchor() {
        // `-` is one row of five dots, the fourth of seven: with the baseline at y = 10 the glyph spans rows 3 to 9 and
        // the dots are in row 6. Two characters are 12 pixels, the sixth of each blank
        let drawn = |x: f64, anchor: TextAnchor| {
            let mut raster = Raster::new(40, 12);
            raster.text((x, 10.0), anchor, false, "--", Drawn::BLACK);
            Drawn::pixels(&raster)
        };
        let row = |first: u32| (first..first + 5).chain(first + 6..first + 11).map(|x| (x, 6)).collect::<Vec<_>>();
        assert_eq!(drawn(20.0, TextAnchor::Start), row(20));
        assert_eq!(drawn(20.0, TextAnchor::Middle), row(14));
        assert_eq!(drawn(20.0, TextAnchor::End), row(8));
        // what falls outside is not drawn
        assert_eq!(drawn(38.0, TextAnchor::Start), [(38, 6), (39, 6)]);
        // 12 pixels ending at 3 start at -9: only the last two dots of the second `-`, at -3 to 1, are inside
        assert_eq!(drawn(3.0, TextAnchor::End), [(0, 6), (1, 6)]);
    }

    #[test]
    fn vertical_text_reads_upward() {
        // turned a quarter turn, the fourth of the seven rows is the column 4 left of the anchor, and the text runs up
        // from the anchor: the first `-` is rows 15 to 19, the second rows 9 to 13
        let mut raster = Raster::new(14, 24);
        raster.text((10.0, 20.0), TextAnchor::Start, true, "--", Drawn::BLACK);
        assert_eq!(Drawn::pixels(&raster), (9..=13).chain(15..=19).map(|y| (6, y)).collect::<Vec<_>>());
        // the bottom row of a glyph is on the right: `_` is next to the anchor's column
        let mut raster = Raster::new(14, 24);
        raster.text((10.0, 20.0), TextAnchor::Start, true, "_", Drawn::BLACK);
        assert_eq!(Drawn::pixels(&raster), (15..=19).map(|y| (9, y)).collect::<Vec<_>>());
        // centred on the anchor, six pixels of text are three above and three below it
        let mut raster = Raster::new(14, 24);
        raster.text((10.0, 12.0), TextAnchor::Middle, true, "-", Drawn::BLACK);
        assert_eq!(Drawn::pixels(&raster), (10..=14).map(|y| (6, y)).collect::<Vec<_>>());
    }

    #[test]
    fn the_png_has_its_signature_and_three_chunks_with_right_checksums() {
        let bytes = Written::png(&Raster::new(300, 2));
        assert_eq!(bytes[..8], [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
        let chunks = Written::chunks(&bytes);
        assert_eq!(chunks.iter().map(|chunk| &chunk.0).collect::<Vec<_>>(), [b"IHDR", b"IDAT", b"IEND"]);
        // 300 is 0x012c; depth 8, colour type 2, and three zeros
        assert_eq!(chunks[0].1, [0, 0, 1, 0x2c, 0, 0, 0, 2, 8, 2, 0, 0, 0]);
        for (name, data, written) in &chunks {
            let mut crc = crc32fast::Hasher::new();
            crc.update(name);
            crc.update(data);
            assert_eq!(*written, crc.finalize(), "{name:?}");
        }
        // the CRC of an empty `IEND` is the same in every PNG
        assert_eq!(bytes[bytes.len() - 12..], [0, 0, 0, 0, b'I', b'E', b'N', b'D', 0xae, 0x42, 0x60, 0x82]);
    }

    #[test]
    fn the_png_inflates_to_the_canvas() {
        let mut raster = Raster::new(2, 1);
        raster.line((0.5, 0.5), (0.5, 0.5), 0.5, [0xff, 0, 0]);
        assert_eq!(Written::scanlines(&Written::png(&raster)), [0x00, 0xff, 0x00, 0x00, 0xff, 0xff, 0xff]);
        let mut raster = Raster::new(9, 7);
        raster.line((0.5, 0.5), (8.5, 6.5), 1.5, [1, 2, 3]);
        raster.line((8.5, 0.5), (8.5, 0.5), 0.5, [200, 100, 50]);
        let lines = Written::scanlines(&Written::png(&raster));
        assert_eq!(lines.len(), 7 * (1 + 9 * 3));
        for (y, line) in (0..).zip(lines.chunks(1 + 9 * 3)) {
            assert_eq!(line[0], 0, "filter of row {y}");
            for (x, pixel) in (0..).zip(line[1..].chunks(3)) {
                assert_eq!(pixel, raster.pixel(x, y), "pixel {x}, {y}");
            }
        }
    }
}
