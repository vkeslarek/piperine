//! The standard library, embedded in the binary as a source tree: the files the builder lowers
//! after every project file unless `DesignBuilder::std_source` replaces them.

/// The embedded files as `(path, text)`; the first is the root of `std`.
pub(crate) const EMBEDDED: [(&str, &str); 17] = [
    ("std/lib.msl", include_str!("../../std/lib.msl")),
    ("std/constants.msl", include_str!("../../std/constants.msl")),
    ("std/carriers.msl", include_str!("../../std/carriers.msl")),
    ("std/values.msl", include_str!("../../std/values.msl")),
    ("std/logic.msl", include_str!("../../std/logic.msl")),
    ("std/analog.msl", include_str!("../../std/analog.msl")),
    ("std/nets.msl", include_str!("../../std/nets.msl")),
    ("std/convert.msl", include_str!("../../std/convert.msl")),
    ("std/io.msl", include_str!("../../std/io.msl")),
    ("std/records.msl", include_str!("../../std/records.msl")),
    ("std/monitor.msl", include_str!("../../std/monitor.msl")),
    ("std/traits.msl", include_str!("../../std/traits.msl")),
    ("std/core.msl", include_str!("../../std/core.msl")),
    ("std/sequences.msl", include_str!("../../std/sequences.msl")),
    ("std/option.msl", include_str!("../../std/option.msl")),
    ("std/numbers.msl", include_str!("../../std/numbers.msl")),
    ("std/prelude.msl", include_str!("../../std/prelude.msl")),
];

/// The embedded standard library as a host or a test reads it: a design that builds its own `std` from some of these
/// files (the library traits alone, `std/traits.msl`) takes their text from here.
pub struct StandardLibrary;

impl StandardLibrary {
    /// The text of the embedded file at `path` (`std/traits.msl`), `None` for a path the library does not hold.
    pub fn file(path: &str) -> Option<&'static str> {
        EMBEDDED.iter().find(|(embedded, _)| *embedded == path).map(|(_, text)| *text)
    }
}
