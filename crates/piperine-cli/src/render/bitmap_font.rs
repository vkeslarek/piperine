//! `BitmapFont`: the glyphs of the printable ASCII characters, as a table of dots.

/// The glyphs of the printable ASCII characters, 5 by 7 dots each.
pub struct BitmapFont;

impl BitmapFont {
    /// The seven rows of `character`, five bits each; a character the table lacks is a hollow box.
    pub fn glyph(_character: char) -> [u8; 7] {
        // not built yet (cli-packages T27): the image is refused before anything draws
        [0; 7]
    }
}
