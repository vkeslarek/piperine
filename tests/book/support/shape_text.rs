//! `ShapeText`: the text form in which the chapter "The device ABI" prints a shape, rendered from the tables of a real
//! shape as a list of words. The chapter aligns its columns by hand, so the comparison is between words, not spaces.

use piperine_abi::layout::{BIT, BYTE, F64, NONE};
use piperine_abi::shape::specification::{
    Aspect, DiscretePinSpecification, FunctionSpecification, Linkage, LinkageKind, ReactionSpecification, ShapeTables, TermEnd, TypedRead, TypedWrite,
};

/// The words of a shape in the chapter's form: one group of words per row of each table that has rows.
pub struct ShapeText<'a> {
    /// The tables the words are read from.
    tables: &'a ShapeTables<'a>,
}

impl<'a> ShapeText<'a> {
    /// A renderer over `tables`.
    pub fn of(tables: &'a ShapeTables<'a>) -> ShapeText<'a> {
        ShapeText { tables }
    }

    /// The words of the whole shape: the name of each table that has rows, then the words of its rows.
    pub fn words(&self) -> Vec<String> {
        let tables = self.tables;
        let groups: [(&str, Vec<Vec<String>>); 6] = [
            ("continuous_pins", tables.continuous_pins.iter().map(|pin| self.pin(pin.name, &pin.linkage)).collect()),
            ("discrete_pins", tables.discrete_pins.iter().map(|pin| self.discrete_pin(pin)).collect()),
            ("event_pins", tables.event_pins.iter().map(|pin| self.pin(pin.name, &pin.linkage)).collect()),
            ("terms", tables.terms.iter().map(|term| self.term(term.name, format!("{:?}", term.operator), term.positive, term.negative)).collect()),
            ("functions", tables.functions.iter().map(|function| self.function(function)).collect()),
            ("reactions", tables.reactions.iter().map(|reaction| self.reaction(reaction)).collect()),
        ];
        groups.into_iter().filter(|(_, rows)| !rows.is_empty()).flat_map(|(table, rows)| std::iter::once(table.to_string()).chain(rows.into_iter().flatten())).collect()
    }

    /// `ContinuousPinValue` spelled as the chapter spells a constant: `CONTINUOUS_PIN_VALUE`.
    fn constant(name: &str) -> String {
        let mut spelled = String::new();
        for (at, character) in name.chars().enumerate() {
            if character.is_uppercase() && at > 0 {
                spelled.push('_');
            }
            spelled.push(character.to_ascii_uppercase());
        }
        spelled
    }

    /// The words that name a pin and its linkage: `p linkage PORT, position 0`.
    fn pin(&self, name: &str, linkage: &Linkage) -> Vec<String> {
        let mut words = vec![name.to_string(), "linkage".to_string()];
        match linkage.kind() {
            LinkageKind::Port => {
                words.push(format!("{},", Self::constant(&format!("{:?}", linkage.kind()))));
                words.extend(["position".to_string(), linkage.port_position().to_string()]);
            }
            kind => words.push(Self::constant(&format!("{kind:?}"))),
        }
        if linkage.is_optional() {
            words.push("OPTIONAL".to_string());
        }
        words
    }

    /// A discrete pin: its linkage, then its layout, then its initial value when it has one.
    fn discrete_pin(&self, pin: &DiscretePinSpecification<'_>) -> Vec<String> {
        let mut words = self.pin(pin.name, &pin.linkage);
        let layout = [("BIT", &BIT), ("BYTE", &BYTE), ("F64", &F64), ("NONE", &NONE)].into_iter().find(|(_, known)| known.equals(pin.layout)).map_or("OTHER", |(name, _)| name);
        words.extend(["layout".to_string(), layout.to_string()]);
        if let Some(bytes) = pin.initial_value {
            words.extend(["initial".to_string(), "value".to_string(), Self::value(layout, bytes)]);
        }
        words
    }

    /// The bytes of an initial value as the chapter writes them: a real, a bit, or the bytes.
    fn value(layout: &str, bytes: &[u8]) -> String {
        match (layout, bytes) {
            ("F64", bytes) if bytes.len() == 8 => format!("{:?}", f64::from_le_bytes(bytes.try_into().expect("eight bytes"))),
            ("BIT", [byte]) => (*byte != 0).to_string(),
            (_, bytes) => format!("{bytes:?}"),
        }
    }

    /// A term: its operator and its two ends.
    fn term(&self, name: &str, operator: String, positive: TermEnd, negative: TermEnd) -> Vec<String> {
        let end = |end: TermEnd| match end {
            TermEnd::Pin(pin) => self.tables.continuous_pins[pin.position() as usize].name.to_string(),
            TermEnd::Ground => "GROUND".to_string(),
        };
        vec![name.to_string(), "operator".to_string(), Self::constant(&operator), "positive".to_string(), end(positive), "negative".to_string(), end(negative)]
    }

    /// The name of the entry an aspect and an index point at; `None` for an aspect of the call.
    fn entry(&self, aspect: Aspect, index: u32) -> Option<&'a str> {
        let at = index as usize;
        let tables = self.tables;
        match aspect {
            Aspect::ContinuousPinValue => tables.continuous_pins.get(at).map(|pin| pin.name),
            Aspect::DiscretePinValue | Aspect::DiscretePinPrevious | Aspect::DiscretePinChanged => tables.discrete_pins.get(at).map(|pin| pin.name),
            Aspect::EventPinFired => tables.event_pins.get(at).map(|pin| pin.name),
            Aspect::TermValue | Aspect::TermDelay => tables.terms.get(at).map(|term| term.name),
            Aspect::LimitValue | Aspect::LimitPrevious | Aspect::LimitAge | Aspect::LimitProposed => tables.limits.get(at).map(|limit| limit.name),
            Aspect::SmallSignalSourceValue | Aspect::SmallSignalSourceStrength => tables.small_signal_sources.get(at).map(|source| source.name),
            Aspect::CrossingValue => tables.crossings.get(at).map(|crossing| crossing.name),
            Aspect::OperatingPointVariableValue => tables.operating_point_variables.get(at).map(|variable| variable.name),
            Aspect::TraceRecord => tables.traces.get(at).map(|trace| trace.name),
            _ => None,
        }
    }

    /// `name (ASPECT)` for an aspect of a table, `(ASPECT)` for an aspect of the call.
    fn access(&self, aspect: Aspect, index: u32) -> Vec<String> {
        let spelled = format!("({})", Self::constant(&format!("{aspect:?}")));
        self.entry(aspect, index).map_or_else(|| vec![spelled.clone()], |name| vec![name.to_string(), spelled.clone()])
    }

    /// The words of a list of reads.
    fn reads(&self, reads: &[TypedRead]) -> Vec<String> {
        reads.iter().flat_map(|typed| self.access(typed.read.aspect(), typed.read.index())).collect()
    }

    /// The words of a list of writes.
    fn writes(&self, writes: &[TypedWrite]) -> Vec<String> {
        writes.iter().flat_map(|typed| self.access(typed.write.aspect(), typed.write.index())).collect()
    }

    /// A function: what it reads and writes, then the partials it declares.
    fn function(&self, function: &FunctionSpecification<'_>) -> Vec<String> {
        let mut words = vec![function.name.to_string(), "reads".to_string()];
        words.extend(self.reads(&function.reads));
        words.push("writes".to_string());
        words.extend(self.writes(&function.writes));
        if !function.partials.is_empty() {
            words.push("partials".to_string());
            for partial in &function.partials {
                let write = &function.writes[partial.write.position() as usize].write;
                let read = &function.reads[partial.read.position() as usize].read;
                let name = |entry: Option<&str>| entry.unwrap_or("?").to_string();
                words.push(format!("∂{}/∂{}", name(self.entry(write.aspect(), write.index())), name(self.entry(read.aspect(), read.index()))));
            }
        }
        words
    }

    /// A reaction: the events that trigger it, what it reads and the sites it commits through.
    fn reaction(&self, reaction: &ReactionSpecification<'_>) -> Vec<String> {
        let mut words = vec![reaction.name.to_string(), "triggered".to_string(), "by".to_string()];
        words.extend(reaction.triggering_events.iter().map(|event| self.tables.event_pins[event.position() as usize].name.to_string()));
        words.push("reads".to_string());
        words.extend(self.reads(&reaction.reads));
        words.extend(["commit".to_string(), "sites".to_string()]);
        words.extend(reaction.commit_sites.iter().flat_map(|site| self.access(site.target.aspect(), site.target.index())));
        words
    }
}
