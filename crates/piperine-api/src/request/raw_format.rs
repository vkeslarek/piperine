//! `RawFormat`: the form a raw file is written in, as the `raw_format` key names it.

/// The form of a raw file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RawFormat {
    /// The values as little-endian doubles.
    #[default]
    Binary,
    /// The values as text.
    Ascii,
}

impl RawFormat {
    /// `binary` or `ascii`; any other text is the message of the `P0010`.
    pub fn read(text: &str) -> Result<RawFormat, String> {
        match text {
            "binary" => Ok(RawFormat::Binary),
            "ascii" => Ok(RawFormat::Ascii),
            other => Err(format!("`raw_format` is `binary` or `ascii`, found `{other}`")),
        }
    }
}
