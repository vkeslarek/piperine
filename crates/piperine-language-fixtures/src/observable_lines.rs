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

    /// The variables of the five devices of `devices.msl`, body by body in name order: the charge of the capacitor, then the `let`s
    /// of the `analog` block of the diode, listed once each in source order, and its charge. Each reads the local that holds it.
    pub fn devices() -> Vec<String> {
        let mut lines = vec!["  observable \"q\" Signal Charge = q".to_string()];
        lines.extend(["nvt", "vcrit", "vd", "id"].iter().map(|name| format!("  observable \"{name}\" Analog = {name}")));
        lines.push("  observable \"q\" Signal Charge = q".to_string());
        lines
    }
}
