//! What the files of one case of a matrix state, read without compiling: the devices the `.msl` places with the values it
//! gives them (an `alias` read through), and the model types and the temperature of the `.cir`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use piperine_language::msl::ast::{Item, ItemKind, ModuleItem, ModuleItemKind, GenerationElse, GenerationKind, SyntaxExpression, SyntaxExpressionKind, SyntaxFieldInitializer, SyntaxGeneration};
use piperine_language::msl::parser::SourceParser;

use crate::spice::covering::Feature;
use crate::spice::deck::AnalysisCard;
use crate::spice::library_devices::LibraryDevices;

/// The usual value of each `(polarity, param)` of a matrix.
pub type UsualValues = BTreeMap<(String, String), Option<String>>;

/// A placement of a module in a twin.
#[derive(Clone, Debug)]
struct PlacedDevice {
    module: String,
    /// The values given, an alias's bindings first and the placement's over them.
    values: BTreeMap<String, String>,
}

/// An `alias` of a twin: what it names and the values it binds.
#[derive(Clone, Debug)]
struct Alias {
    target: String,
    values: Vec<(String, String)>,
}

/// What one case states.
#[derive(Clone, Debug)]
pub struct TwinFacts {
    case: String,
    uses: Vec<String>,
    placements: Vec<PlacedDevice>,
    polarity: String,
    temperature: String,
    /// The steps the deck's transient asks at least, its stop over its largest step; one for a deck with none.
    steps: f64,
}

impl TwinFacts {
    /// The model types a `.model` line may state.
    const MODEL_TYPES: [&'static str; 8] = ["nmos", "pmos", "npn", "pnp", "njf", "pjf", "nmf", "pmf"];
    /// The transistors from which a circuit is one of several stages.
    const STAGED_FROM: usize = 4;
    /// The params per unit length that a transmission line declares.
    const PER_LENGTH: [&'static str; 4] = ["r", "l", "g", "c"];
    /// The temperature of a deck that states none [C].
    const AMBIENT: &'static str = "27";

    /// The case `case` of the matrix in `directory`.
    pub fn read(directory: &Path, case: &str) -> Result<TwinFacts, String> {
        let read = |extension: &str| {
            let path = directory.join(format!("{case}.{extension}"));
            std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))
        };
        Self::of(case, &read("msl")?, &read("cir")?)
    }

    /// The facts of the texts of a case.
    pub fn of(case: &str, twin: &str, deck: &str) -> Result<TwinFacts, String> {
        let parsed = SourceParser::parse(twin);
        if !parsed.diagnostics.is_empty() {
            return Err(format!("{case}.msl does not parse: {:?}", parsed.diagnostics));
        }
        let mut facts = TwinFacts { case: case.to_string(), uses: Vec::new(), placements: Vec::new(), polarity: String::new(), temperature: Self::AMBIENT.to_string(), steps: 1.0 };
        let mut aliases = BTreeMap::new();
        for Item { kind, span, .. } in &parsed.file.items {
            match kind {
                ItemKind::Use(_) => {
                    let text = &twin[span.0.start..span.0.end];
                    if let Some(at) = text.find("use std::spice::") {
                        facts.uses.push(text[at..].to_string());
                    }
                }
                ItemKind::Alias(alias) => {
                    let target = alias.target.segments.last().map(|segment| segment.identifier.name.clone()).unwrap_or_default();
                    let values = Self::values(twin, alias.bindings.as_deref().unwrap_or_default());
                    aliases.insert(alias.name.name.clone(), Alias { target, values });
                }
                _ => {}
            }
        }
        for item in &parsed.file.items {
            if let ItemKind::Module(module) = &item.kind {
                for inner in &module.body {
                    facts.place(twin, inner, &aliases);
                }
            }
        }
        facts.read_deck(deck)?;
        Ok(facts)
    }

    /// The name and the text of the value of each initializer, `Some(..)` taken off.
    fn values(text: &str, fields: &[SyntaxFieldInitializer]) -> Vec<(String, String)> {
        fields
            .iter()
            .map(|field| {
                let written = text[field.value.span.0.start..field.value.span.0.end].trim();
                let value = written.strip_prefix("Some(").and_then(|rest| rest.strip_suffix(')')).unwrap_or(written);
                (field.name.name.clone(), value.to_string())
            })
            .collect()
    }

    /// Adds the placements of the module item `item`, those of a generation included.
    fn place(&mut self, text: &str, item: &ModuleItem, aliases: &BTreeMap<String, Alias>) {
        match &item.kind {
            ModuleItemKind::Let { value, .. } => self.place_call(text, value, aliases),
            ModuleItemKind::Generation(generation) => self.place_generation(text, generation, aliases),
            _ => {}
        }
    }

    /// Adds the placements of every branch of `generation`.
    fn place_generation(&mut self, text: &str, generation: &SyntaxGeneration<ModuleItem>, aliases: &BTreeMap<String, Alias>) {
        let (items, other) = match &generation.kind {
            GenerationKind::For { body, .. } => (body, None),
            GenerationKind::If { then, else_, .. } => (then, else_.as_deref()),
        };
        for item in items {
            self.place(text, item, aliases);
        }
        match other {
            Some(GenerationElse::Block(items)) => {
                for item in items {
                    self.place(text, item, aliases);
                }
            }
            Some(GenerationElse::If(nested)) => self.place_generation(text, nested, aliases),
            None => {}
        }
    }

    /// Adds the placement `value` is, when it is one: `Name(..)`, `Name(..) { .. }` or `Name { .. }(..)`.
    fn place_call(&mut self, text: &str, value: &SyntaxExpression, aliases: &BTreeMap<String, Alias>) {
        let SyntaxExpressionKind::Call { callee, params, .. } = &value.kind else { return };
        let (path, mut written) = match &callee.kind {
            SyntaxExpressionKind::Path(path) => (path, Vec::new()),
            SyntaxExpressionKind::Struct { path, fields } => (path, Self::values(text, fields)),
            _ => return,
        };
        let Some(mut module) = path.segments.last().map(|segment| segment.identifier.name.clone()) else { return };
        written.extend(Self::values(text, params.as_deref().unwrap_or_default()));
        let mut chain = Vec::new();
        while let Some(alias) = aliases.get(&module) {
            chain.push(alias);
            module = alias.target.clone();
            if chain.len() > aliases.len() {
                break;
            }
        }
        let mut values = BTreeMap::new();
        for alias in chain.into_iter().rev() {
            values.extend(alias.values.iter().cloned());
        }
        values.extend(written);
        self.placements.push(PlacedDevice { module, values });
    }

    /// Reads the model types and the temperature of the deck.
    fn read_deck(&mut self, deck: &str) -> Result<(), String> {
        let mut models = BTreeSet::new();
        for line in deck.lines().skip(1) {
            let lower = line.to_ascii_lowercase().replace(['(', ')', ','], " ");
            let words: Vec<&str> = lower.split_whitespace().collect();
            let Some(first) = words.first() else { continue };
            if *first == ".model" {
                models.extend(words.get(2).filter(|kind| Self::MODEL_TYPES.contains(kind)).map(|kind| kind.to_string()));
            } else if first.starts_with(".temp") {
                self.temperature = words.get(1).map(|word| word.to_string()).unwrap_or_else(|| Self::AMBIENT.to_string());
            } else if *first == ".tran" {
                let numbers: Vec<f64> = words.iter().skip(1).filter_map(|word| AnalysisCard::number(word).ok()).collect();
                if let [step, stop, rest @ ..] = numbers.as_slice() {
                    let largest = rest.get(1).copied().unwrap_or(*step);
                    if largest > 0.0 {
                        self.steps = self.steps.max(stop / largest);
                    }
                }
            } else if *first == ".options" {
                if let Some(value) = words.iter().find_map(|word| word.strip_prefix("temp=")) {
                    self.temperature = AnalysisCard::number(value)?.to_string();
                }
            }
        }
        self.polarity = models.into_iter().collect::<Vec<_>>().join("+");
        Ok(())
    }

    /// The case.
    pub fn case(&self) -> &str {
        &self.case
    }

    /// The `use std::spice::..` lines of the twin.
    pub fn uses(&self) -> &[String] {
        &self.uses
    }

    /// The model types of the deck, joined.
    pub fn polarity(&self) -> &str {
        &self.polarity
    }

    /// The placements of library devices, each with the params the library declares.
    fn devices<'a>(&'a self, library: &'a LibraryDevices) -> impl Iterator<Item = (&'a PlacedDevice, &'a BTreeMap<String, bool>)> {
        // a module of the twins' own file of devices has the name of a library one only when the twin does not import it
        self.placements.iter().filter(|placement| self.uses.iter().any(|line| Self::imports(line, &placement.module))).filter_map(|placement| Some((placement, library.params(&placement.module)?)))
    }

    /// Whether the `use` line `line` imports `name`.
    fn imports(line: &str, name: &str) -> bool {
        line.ends_with("::*;") || line.split(|letter: char| !(letter.is_alphanumeric() || letter == '_')).any(|word| word == name)
    }

    /// The params of library devices the case gives.
    pub fn given(&self, library: &LibraryDevices) -> BTreeSet<String> {
        self.devices(library).flat_map(|(placement, _)| placement.values.keys().cloned()).collect()
    }

    /// A value as compared: a number by its value, another text as written.
    fn canonical(value: &str) -> String {
        value.parse::<f64>().map(|number| format!("{number:?}")).unwrap_or_else(|_| value.to_string())
    }

    /// For each polarity and each param some twin of it gives, the value most of its twins give, `None` for leaving it out.
    /// Of equals, leaving it out, then the first text.
    pub fn usual_values(twins: &[TwinFacts], library: &LibraryDevices) -> UsualValues {
        let mut cases: BTreeMap<&str, usize> = BTreeMap::new();
        let mut counts: BTreeMap<(String, String), BTreeMap<String, usize>> = BTreeMap::new();
        for twin in twins {
            *cases.entry(twin.polarity()).or_default() += 1;
            let mut given: BTreeSet<(String, String)> = BTreeSet::new();
            for (placement, _) in twin.devices(library) {
                given.extend(placement.values.iter().map(|(param, value)| (param.clone(), Self::canonical(value))));
            }
            for (param, value) in given {
                *counts.entry((twin.polarity.clone(), param)).or_default().entry(value).or_default() += 1;
            }
        }
        counts
            .into_iter()
            .map(|((polarity, param), values)| {
                let left_out = cases.get(polarity.as_str()).copied().unwrap_or(0).saturating_sub(values.values().sum());
                let most = values.iter().rev().max_by_key(|(_, count)| **count).filter(|(_, count)| **count > left_out).map(|(value, _)| value.clone());
                ((polarity, param), most)
            })
            .collect()
    }

    /// For a circuit of several stages, what running it costs: its transistors times the steps its deck asks.
    pub fn staged_cost(&self, library: &LibraryDevices) -> Option<f64> {
        let transistors = self.devices(library).filter(|(_, params)| params.contains_key("polarity")).count();
        (transistors >= Self::STAGED_FROM).then_some(transistors as f64 * self.steps)
    }

    /// What each transmission line of the case is made of: the quantities it is given a value other than zero. A device
    /// that declares `r`, `l`, `g` and `c` per unit length takes its equations by which of them are zero (RC, RG, LC,
    /// RLC), and its initial conditions by whether they are given.
    pub fn line_shapes(&self, library: &LibraryDevices) -> BTreeSet<String> {
        let line = |params: &BTreeMap<String, bool>| Self::PER_LENGTH.iter().all(|name| params.contains_key(*name));
        self.devices(library)
            .filter(|(_, params)| line(params))
            .map(|(placement, params)| {
                let given = placement.values.iter().filter(|(param, value)| params.get(*param) == Some(&false) && Self::canonical(value) != "0.0");
                given.map(|(param, _)| param.as_str()).collect::<Vec<_>>().join(" ")
            })
            .collect()
    }

    /// The features the texts of the case give it; the analyses are the matrix's.
    pub fn features(&self, library: &LibraryDevices, usual: &UsualValues) -> BTreeSet<Feature> {
        let mut features = BTreeSet::new();
        features.insert(Feature::Temperature(self.temperature.clone()));
        if self.staged_cost(library).is_some() {
            features.insert(Feature::Stages);
        }
        for (placement, params) in self.devices(library) {
            for (param, value) in &placement.values {
                let value = Self::canonical(value);
                if usual.get(&(self.polarity.clone(), param.clone())) != Some(&Some(value.clone())) {
                    features.insert(Feature::Param(param.clone()));
                }
                if params.get(param) == Some(&true) {
                    features.insert(Feature::Selected { param: param.clone(), value });
                }
            }
        }
        features
    }
}
