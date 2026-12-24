//! A hand-built golden of a device with its charge named: the golden writes the charge inside the `ddt` addend, and the elaborated
//! body holds it in the local of its signal, bound once ahead of the contribution (T777 of `spec-closure`).

/// The charge of a device body, held by the local `q`.
pub struct ChargeLocals;

impl ChargeLocals {
    /// The text of `golden`, one device body, with the value of its `ddt` addend, the last of its contribution, held by the local `q`;
    /// a golden with no `ddt` is unchanged.
    pub fn named(golden: &str) -> String {
        let Some(contribution) = golden.lines().find(|line| line.contains("ddt (")) else { return golden.to_string() };
        let (before, charge) = contribution.split_once("ddt ").expect("the `ddt` of the line");
        let locals_end = golden.lines().position(|line| line == "  analog").expect("the `analog` block of the body");
        // the locals are printed in the order of their names
        let place = golden.lines().take(locals_end).position(|line| line.starts_with("  local ") && line > "  local q: f64").unwrap_or(locals_end);
        let mut named = String::new();
        for (at, line) in golden.lines().enumerate() {
            if at == place {
                named.push_str("  local q: f64\n");
            }
            if line == contribution {
                named.push_str(&format!("    let q = {charge}\n{before}ddt q\n"));
            } else {
                named.push_str(line);
                named.push('\n');
            }
        }
        named
    }
}
