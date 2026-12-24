//! `Raster`: a canvas of RGB pixels, what is drawn on it, and the canvas as a PNG.

use std::io::{self, Write};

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

    /// A line between two points in the SVG's coordinates, `stroke` pixels wide; what falls outside is not drawn.
    pub fn line(&mut self, _from: (f64, f64), _to: (f64, f64), _stroke: f64, _color: [u8; 3]) {
        // not built yet (cli-packages T26): the image is refused before anything draws
    }

    /// The four sides of `area`.
    pub fn rectangle(&mut self, _area: Rectangle, _color: [u8; 3]) {
        // not built yet (cli-packages T26): the image is refused before anything draws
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
