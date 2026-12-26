//! The `.cir` of a twin as the walker reads it: a circuit and one analysis card. The card states the run once (the
//! sweep, the grid, the stop time, the temperature of `.options temp=`); the walker runs the ngspice side from it and the
//! MSL twin with the same values. The walker writes the control block itself, so a `.cir` of a matrix holds none.

use std::path::Path;

use piperine_solver::prelude::Tolerances;

/// The analyses a cell may name, as ngspice's dot cards spell them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnalysisKind {
    /// `.op`
    OperatingPoint,
    /// `.dc <source> <start> <stop> <step>`
    DirectCurrentSweep,
    /// `.ac dec|oct|lin <points> <start> <stop>`
    SmallSignal,
    /// `.tran <step> <stop> [<start> [<largest step>]] [uic]`
    Transient,
    /// `.noise v(<out>) <source> dec|oct|lin <points> <start> <stop>`
    Noise,
    /// `.tf v(<out>) <source>`
    TransferFunction,
    /// `.pz <in+> <in-> <out+> <out-> vol|cur pz|pol|zer`
    PoleZero,
    /// `.sens v(<node>)`
    Sensitivity,
    /// `.tran` and `.four <frequency> <vector>`: the harmonics of the transient.
    Distortion,
}

impl AnalysisKind {
    /// Every analysis, with the dot card that states it and the name a matrix gives it.
    const ALL: [(AnalysisKind, &'static str, &'static str); 9] = [
        (AnalysisKind::OperatingPoint, ".op", "op"),
        (AnalysisKind::DirectCurrentSweep, ".dc", "dc"),
        (AnalysisKind::SmallSignal, ".ac", "ac"),
        (AnalysisKind::Transient, ".tran", "tran"),
        (AnalysisKind::Noise, ".noise", "noise"),
        (AnalysisKind::TransferFunction, ".tf", "tf"),
        (AnalysisKind::PoleZero, ".pz", "pz"),
        (AnalysisKind::Sensitivity, ".sens", "sens"),
        (AnalysisKind::Distortion, ".four", "distortion"),
    ];

    /// The analysis a matrix names by `name`.
    pub fn named(name: &str) -> Option<AnalysisKind> {
        AnalysisKind::ALL.iter().find(|(_, _, matrix_name)| *matrix_name == name).map(|(kind, _, _)| *kind)
    }

    /// The command ngspice's control block runs for this analysis.
    pub fn command(self) -> &'static str {
        let (_, dot_card, _) = AnalysisKind::ALL.iter().find(|(kind, _, _)| *kind == self).expect("every analysis is in the table");
        &dot_card[1..]
    }

    /// The analysis whose dot card begins `line`.
    fn of_line(line: &str) -> Option<AnalysisKind> {
        let word = line.split_whitespace().next()?.to_ascii_lowercase();
        AnalysisKind::ALL.iter().find(|(kind, dot_card, _)| *dot_card == word && *kind != AnalysisKind::Distortion).map(|(kind, _, _)| *kind)
    }
}

/// The one analysis card of a deck: its kind and its arguments as written.
#[derive(Clone, Debug, PartialEq)]
pub struct AnalysisCard {
    kind: AnalysisKind,
    arguments: Vec<String>,
}

impl AnalysisCard {
    /// The analysis of the card.
    pub fn kind(&self) -> AnalysisKind {
        self.kind
    }

    /// The arguments after the card's name.
    pub fn arguments(&self) -> &[String] {
        &self.arguments
    }

    /// The argument at `index`, or a refusal naming the card.
    pub fn argument(&self, index: usize) -> Result<&str, String> {
        self.arguments.get(index).map(String::as_str).ok_or_else(|| format!("the analysis card `.{} {}` has no argument {}", self.kind.command(), self.arguments.join(" "), index + 1))
    }

    /// The card as a command of a control block: `tran 0.1u 10u uic`.
    pub fn command_line(&self) -> String {
        std::iter::once(self.kind.command()).chain(self.arguments.iter().map(String::as_str)).collect::<Vec<&str>>().join(" ")
    }

    /// The largest step the card of a transient states, its fourth number, in seconds; `None` when it states none.
    pub fn largest_step(&self) -> Result<Option<f64>, String> {
        self.arguments.iter().filter(|argument| !argument.eq_ignore_ascii_case("uic")).nth(3).map(|step| AnalysisCard::number(step)).transpose()
    }

    /// The number a SPICE value text such as `0.1u`, `1Meg` or `2e-3` writes: the digits and the scale are read as one
    /// decimal number, so `10u` is the double nearest `1e-5`, not ten times the double nearest `1e-6`.
    pub fn number(text: &str) -> Result<f64, String> {
        let lower = text.to_ascii_lowercase();
        let (digits, suffix) = lower.split_at(AnalysisCard::numeric_length(&lower));
        let exponent = AnalysisCard::exponent(suffix).ok_or_else(|| format!("`{text}` is no number: the suffix `{suffix}` is no SPICE scale"))?;
        let shifted = if digits.contains('e') { digits.to_string() } else { format!("{digits}e{exponent}") };
        let value = shifted.parse::<f64>().map_err(|_| format!("`{text}` is no number"))?;
        Ok(if digits.contains('e') { value * 10f64.powi(exponent) } else { value })
    }

    /// The length of the leading part of `text` that is a plain decimal number (an exponent included).
    fn numeric_length(text: &str) -> usize {
        let bytes = text.as_bytes();
        let mut length = 0;
        while length < bytes.len() {
            let letter = bytes[length];
            let sign_allowed = length == 0 || bytes[length - 1] == b'e';
            let exponent = letter == b'e' && length > 0 && bytes.get(length + 1).is_some_and(|next| next.is_ascii_digit() || matches!(next, b'-' | b'+'));
            if letter.is_ascii_digit() || letter == b'.' || exponent || (matches!(letter, b'-' | b'+') && sign_allowed) {
                length += 1;
            } else {
                break;
            }
        }
        length
    }

    /// The power of ten of a SPICE scale suffix (`meg`, `u`, `k`, ...), with any unit letters after it ignored as SPICE does.
    fn exponent(suffix: &str) -> Option<i32> {
        const SCALES: [(&str, i32); 9] = [("meg", 6), ("t", 12), ("g", 9), ("k", 3), ("m", -3), ("u", -6), ("n", -9), ("p", -12), ("f", -15)];
        if suffix.is_empty() {
            return Some(0);
        }
        if suffix.starts_with("mil") {
            return None;
        }
        SCALES.iter().find(|(name, _)| suffix.starts_with(name)).map(|(_, exponent)| *exponent).or_else(|| suffix.chars().all(|letter| letter.is_ascii_alphabetic()).then_some(0))
    }
}

/// The convergence and truncation tolerances and the `gmin` a deck's `.options` states. They are the run's options and belong to both sides:
/// ngspice reads the line itself and the twin's solver is given the same numbers, a tolerance the deck does not state keeping
/// the solver's own default. What the two answers may differ by is the `ToleranceContract`'s alone.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DeckTolerances {
    /// `reltol`: the relative tolerance of an update and of a residual.
    pub relative: Option<f64>,
    /// `abstol`: the absolute tolerance of a flow, in amperes.
    pub flow: Option<f64>,
    /// `vntol`: the absolute tolerance of a potential, in volts.
    pub potential: Option<f64>,
    /// `trtol`: the factor of the truncation error of a transient step.
    pub truncation: Option<f64>,
    /// `gmin`: the conductance the junctions add, in siemens.
    pub gmin: Option<f64>,
}

impl DeckTolerances {
    /// The solver's tolerances with each one the deck states in the place of its default.
    pub fn apply(&self, tolerances: &mut Tolerances) {
        tolerances.reltol = self.relative.unwrap_or(tolerances.reltol);
        tolerances.abstol = self.flow.unwrap_or(tolerances.abstol);
        tolerances.vntol = self.potential.unwrap_or(tolerances.vntol);
        tolerances.trtol = self.truncation.unwrap_or(tolerances.trtol);
        tolerances.gmin = self.gmin.unwrap_or(tolerances.gmin);
    }
}

/// A `.cir` read for the walker.
#[derive(Clone, Debug)]
pub struct Deck {
    body: Vec<String>,
    card: AnalysisCard,
    options: Vec<(String, String)>,
    fourier: Option<(f64, String)>,
}

impl Deck {
    /// The deck at `path`; a refusal names the file and what is wrong.
    pub fn read(path: &Path) -> Result<Deck, String> {
        let text = std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
        Deck::parse(&text).map_err(|refusal| format!("{}: {refusal}", path.display()))
    }

    /// The deck a text writes: one analysis card, no control block, any number of `.options`.
    pub fn parse(text: &str) -> Result<Deck, String> {
        let (mut body, mut cards, mut options, mut fourier) = (Vec::new(), Vec::new(), Vec::new(), None);
        for line in text.lines() {
            let trimmed = line.trim();
            let lower = trimmed.to_ascii_lowercase();
            if lower.starts_with(".control") || lower.starts_with(".endc") {
                return Err("a `.cir` of a matrix holds no `.control` block: the walker writes it from the analysis card".to_string());
            }
            if lower == ".end" {
                continue;
            }
            if lower.starts_with(".four") {
                fourier = Some(Deck::fourier_card(trimmed)?);
            } else if let Some(kind) = AnalysisKind::of_line(trimmed) {
                cards.push(AnalysisCard { kind, arguments: trimmed.split_whitespace().skip(1).map(str::to_string).collect() });
            } else if lower.starts_with(".option") {
                Deck::require_known_options(trimmed)?;
                options.extend(Deck::option_pairs(trimmed));
                body.push(line.to_string());
            } else {
                body.push(line.to_string());
            }
        }
        match cards.len() {
            1 => Ok(Deck { body, card: cards.remove(0), options, fourier }),
            0 => Err("holds no analysis card (`.op`, `.dc`, `.ac`, `.tran`, `.noise`, `.tf`, `.pz`, `.sens`)".to_string()),
            count => Err(format!("holds {count} analysis cards: a cell runs one")),
        }
    }

    /// The fundamental and the vector of a line `.four <frequency> <vector>`.
    fn fourier_card(line: &str) -> Result<(f64, String), String> {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words.as_slice() {
            [_, frequency, vector] => Ok((AnalysisCard::number(frequency)?, vector.to_ascii_lowercase())),
            _ => Err(format!("`{line}` is no `.four <frequency> <vector>`")),
        }
    }

    /// The fundamental frequency and the vector of the deck's `.four` card, when it has one.
    pub fn fourier(&self) -> Option<(f64, &str)> {
        self.fourier.as_ref().map(|(frequency, vector)| (*frequency, vector.as_str()))
    }

    /// The `name=value` pairs of an `.options` line, names in lower case.
    fn option_pairs(line: &str) -> Vec<(String, String)> {
        line.split_whitespace().skip(1).filter_map(|word| word.split_once('=')).map(|(name, value)| (name.to_ascii_lowercase(), value.to_string())).collect()
    }

    /// The analysis card.
    pub fn card(&self) -> &AnalysisCard {
        &self.card
    }

    /// The temperature of `.options temp=`, in degrees Celsius, when the deck sets one.
    pub fn temperature(&self) -> Result<Option<f64>, String> {
        self.option("temp")
    }

    /// The options only ngspice reads: how its Newton and its warnings are limited, the grid of its output, and the
    /// default reference temperature `tnom`, which the twin's model states as its own param.
    const ORACLE_OPTIONS: [&'static str; 6] = ["interp", "itl1", "itl2", "maxwarns", "tnom", "warn"];

    /// The options the twin's run is given too: the temperature and the [`DeckTolerances`].
    const RUN_OPTIONS: [&'static str; 6] = ["temp", "reltol", "abstol", "vntol", "trtol", "gmin"];

    /// Refuses a word of an `.options` line that is no option the walker knows: one it would leave out of the twin's run without
    /// a word.
    fn require_known_options(line: &str) -> Result<(), String> {
        for word in line.split_whitespace().skip(1) {
            let name = word.split_once('=').map_or(word, |(name, _)| name).to_ascii_lowercase();
            if !Deck::ORACLE_OPTIONS.contains(&name.as_str()) && !Deck::RUN_OPTIONS.contains(&name.as_str()) {
                return Err(format!("`{line}` states the option `{name}`, which the walker neither gives the twin nor knows as ngspice's alone"));
            }
        }
        Ok(())
    }

    /// The value of the option `name`, when the deck states it.
    fn option(&self, name: &str) -> Result<Option<f64>, String> {
        self.options.iter().find(|(stated, _)| stated == name).map(|(_, value)| AnalysisCard::number(value)).transpose()
    }

    /// The tolerances the deck states.
    pub fn tolerances(&self) -> Result<DeckTolerances, String> {
        Ok(DeckTolerances { relative: self.option("reltol")?, flow: self.option("abstol")?, potential: self.option("vntol")?, truncation: self.option("trtol")?, gmin: self.option("gmin")? })
    }

    /// The deck as ngspice runs it: the circuit and the options, then the control block `control`.
    pub fn ngspice_text(&self, control: &[String]) -> String {
        let mut text = self.body.join("\n");
        text.push_str("\n.control\n");
        for line in control {
            text.push_str(line);
            text.push('\n');
        }
        text.push_str(".endc\n.end\n");
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spice_number_reads_its_scale() {
        assert_eq!(AnalysisCard::number("1k"), Ok(1e3));
        assert_eq!(AnalysisCard::number("1Meg"), Ok(1e6));
        assert_eq!(AnalysisCard::number("0.1u"), Ok(1e-7));
        assert_eq!(AnalysisCard::number("2e-3"), Ok(2e-3));
        assert_eq!(AnalysisCard::number("75"), Ok(75.0));
        assert!(AnalysisCard::number("abc").is_err());
    }

    #[test]
    fn a_deck_with_one_card_and_a_temperature_is_read() {
        let deck = Deck::parse("* t\nV1 a 0 DC 1\n.options temp=75\n.tran 0.1u 10u uic\n.end\n").expect("a deck");
        assert_eq!(deck.card().kind(), AnalysisKind::Transient);
        assert_eq!(deck.card().arguments(), ["0.1u", "10u", "uic"]);
        assert_eq!(deck.temperature(), Ok(Some(75.0)));
        assert!(deck.ngspice_text(&["tran 0.1u 10u uic".into()]).contains(".control\ntran 0.1u 10u uic\n.endc"));
    }

    #[test]
    fn the_tolerances_of_a_deck_reach_the_solver_and_one_it_does_not_state_keeps_its_default() {
        let deck = Deck::parse("* t\n.options interp\n.options reltol=1e-6 vntol=1e-9 gmin=1e-15 itl1=5000\n.tran 10p 20n 0 1p uic\n").expect("a deck");
        let stated = deck.tolerances().expect("numbers");
        assert_eq!(stated, DeckTolerances { relative: Some(1e-6), flow: None, potential: Some(1e-9), truncation: None, gmin: Some(1e-15) });
        let (mut tolerances, default) = (Tolerances::default(), Tolerances::default());
        stated.apply(&mut tolerances);
        assert_eq!((tolerances.reltol, tolerances.vntol, tolerances.gmin), (1e-6, 1e-9, 1e-15));
        assert_eq!((tolerances.abstol, tolerances.trtol), (default.abstol, default.trtol));
    }

    #[test]
    fn an_option_the_walker_does_not_know_is_refused_by_name() {
        assert!(Deck::parse(".options method=gear\n.op\n").expect_err("an unknown option").contains("`method`"));
        assert!(Deck::parse(".options gshunt=1e-14\n.op\n").expect_err("an unknown option").contains("`gshunt`"));
    }

    #[test]
    fn the_largest_step_of_a_transient_card_is_its_fourth_number() {
        let largest = |card: &str| Deck::parse(card).expect("a deck").card().largest_step();
        assert_eq!(largest(".tran 10p 20n 0 1p uic\n"), Ok(Some(1e-12)));
        assert_eq!(largest(".tran 10p 20n 0 1p\n"), Ok(Some(1e-12)));
        assert_eq!(largest(".tran 10p 20n uic\n"), Ok(None));
        assert_eq!(largest(".tran 10p 20n\n"), Ok(None));
    }

    #[test]
    fn a_deck_with_no_card_two_cards_or_a_control_block_is_refused() {
        assert!(Deck::parse("V1 a 0 1\n").expect_err("no card").contains("no analysis card"));
        assert!(Deck::parse(".op\n.tf v(a) v1\n").expect_err("two cards").contains("2 analysis cards"));
        assert!(Deck::parse(".op\n.control\nop\n.endc\n").expect_err("a control block").contains("no `.control` block"));
    }
}
