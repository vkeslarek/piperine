//! The `observable` lines of a structural print.

/// The `observable` lines of a structural print, which the hand-built goldens (written before the IR listed named `let`s) do
/// not have: the print without them, and them.
pub struct ObservableLines;

impl ObservableLines {
    /// The print with its `observable` lines taken out, and those lines in order.
    pub fn split(text: &str) -> (String, Vec<String>) {
        let (observables, rest): (Vec<&str>, Vec<&str>) = text.lines().partition(|line| line.trim_start().starts_with("observable "));
        (rest.join("\n") + "\n", observables.into_iter().map(str::to_string).collect())
    }

    /// The `let`s of the `analog` block of the diode of `devices.msl`, listed once each, in source order.
    pub fn diode() -> Vec<String> {
        ["nvt", "vcrit", "vd", "id"].iter().map(|name| format!("  observable \"{name}\" Analog = {name}")).collect()
    }
}
