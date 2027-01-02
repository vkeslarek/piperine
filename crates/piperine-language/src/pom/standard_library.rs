//! The standard library, embedded in the binary as a source tree: the files the builder lowers
//! after every project file unless `DesignBuilder::std_source` replaces them, each read only when a
//! file already read names its namespace, or one of its items where the item is reached without the namespace's name:
//! re-exported by the prelude (`#[on_demand]`) or by the `mod.msl` that declares the namespace (§3.6.2).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::language_items::LanguageItem;
use super::source::{ModLayout, SourceProvider};
use super::standard_parses::StandardParses;
use crate::msl::ast;
use crate::msl::lexer::{Keyword, Punctuation, Token};
use crate::msl::parser::ParseResult;
use crate::msl::words::{AttributeWord, PathWord, SourceWord};
use crate::msl::{Lexer, Span};

/// The embedded files as `(path, text)`; the first is the root of `std`.
pub(crate) const EMBEDDED: [(&str, &str); 109] = [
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
    ("std/complex.msl", include_str!("../../std/complex.msl")),
    ("std/prelude.msl", include_str!("../../std/prelude.msl")),
    ("std/spice/mod.msl", include_str!("../../std/spice/mod.msl")),
    ("std/spice/constants.msl", include_str!("../../std/spice/constants.msl")),
    ("std/spice/temperature.msl", include_str!("../../std/spice/temperature.msl")),
    ("std/spice/multiplicity.msl", include_str!("../../std/spice/multiplicity.msl")),
    ("std/spice/junction.msl", include_str!("../../std/spice/junction.msl")),
    ("std/spice/passive/mod.msl", include_str!("../../std/spice/passive/mod.msl")),
    ("std/spice/passive/resistor.msl", include_str!("../../std/spice/passive/resistor.msl")),
    ("std/spice/passive/capacitor.msl", include_str!("../../std/spice/passive/capacitor.msl")),
    ("std/spice/passive/inductor.msl", include_str!("../../std/spice/passive/inductor.msl")),
    ("std/spice/source/mod.msl", include_str!("../../std/spice/source/mod.msl")),
    ("std/spice/source/voltage_source.msl", include_str!("../../std/spice/source/voltage_source.msl")),
    ("std/spice/source/current_source.msl", include_str!("../../std/spice/source/current_source.msl")),
    ("std/spice/source/waveform.msl", include_str!("../../std/spice/source/waveform.msl")),
    ("std/spice/source/behavioral.msl", include_str!("../../std/spice/source/behavioral.msl")),
    ("std/spice/controlled/mod.msl", include_str!("../../std/spice/controlled/mod.msl")),
    ("std/spice/controlled/voltage_controlled_voltage_source.msl", include_str!("../../std/spice/controlled/voltage_controlled_voltage_source.msl")),
    ("std/spice/controlled/voltage_controlled_current_source.msl", include_str!("../../std/spice/controlled/voltage_controlled_current_source.msl")),
    ("std/spice/controlled/current_controlled_current_source.msl", include_str!("../../std/spice/controlled/current_controlled_current_source.msl")),
    ("std/spice/controlled/current_controlled_voltage_source.msl", include_str!("../../std/spice/controlled/current_controlled_voltage_source.msl")),
    ("std/spice/switch/mod.msl", include_str!("../../std/spice/switch/mod.msl")),
    ("std/spice/switch/voltage_controlled_switch.msl", include_str!("../../std/spice/switch/voltage_controlled_switch.msl")),
    ("std/spice/switch/current_controlled_switch.msl", include_str!("../../std/spice/switch/current_controlled_switch.msl")),
    ("std/spice/line/mod.msl", include_str!("../../std/spice/line/mod.msl")),
    ("std/spice/line/lossless.msl", include_str!("../../std/spice/line/lossless.msl")),
    ("std/spice/line/uniform_rc.msl", include_str!("../../std/spice/line/uniform_rc.msl")),
    ("std/spice/line/lossy.msl", include_str!("../../std/spice/line/lossy.msl")),
    ("std/spice/line/pade.msl", include_str!("../../std/spice/line/pade.msl")),
    ("std/spice/line/single_lossy.msl", include_str!("../../std/spice/line/single_lossy.msl")),
    ("std/spice/line/coupled.msl", include_str!("../../std/spice/line/coupled.msl")),
    ("std/spice/diode/mod.msl", include_str!("../../std/spice/diode/mod.msl")),
    ("std/spice/diode/diode.msl", include_str!("../../std/spice/diode/diode.msl")),
    ("std/spice/bipolar/mod.msl", include_str!("../../std/spice/bipolar/mod.msl")),
    ("std/spice/bipolar/bjt.msl", include_str!("../../std/spice/bipolar/bjt.msl")),
    ("std/spice/bipolar/hicum2.msl", include_str!("../../std/spice/bipolar/hicum2.msl")),
    ("std/spice/bipolar/vbic.msl", include_str!("../../std/spice/bipolar/vbic.msl")),
    ("std/spice/jfet/mod.msl", include_str!("../../std/spice/jfet/mod.msl")),
    ("std/spice/jfet/jfet.msl", include_str!("../../std/spice/jfet/jfet.msl")),
    ("std/spice/jfet/jfet2.msl", include_str!("../../std/spice/jfet/jfet2.msl")),
    ("std/spice/mesfet/mod.msl", include_str!("../../std/spice/mesfet/mod.msl")),
    ("std/spice/mesfet/mesfet.msl", include_str!("../../std/spice/mesfet/mesfet.msl")),
    ("std/spice/mesfet/mesa.msl", include_str!("../../std/spice/mesfet/mesa.msl")),
    ("std/spice/mesfet/hfet1.msl", include_str!("../../std/spice/mesfet/hfet1.msl")),
    ("std/spice/mesfet/hfet2.msl", include_str!("../../std/spice/mesfet/hfet2.msl")),
    ("std/spice/mosfet/mod.msl", include_str!("../../std/spice/mosfet/mod.msl")),
    ("std/spice/mosfet/meyer.msl", include_str!("../../std/spice/mosfet/meyer.msl")),
    ("std/spice/mosfet/operating_area.msl", include_str!("../../std/spice/mosfet/operating_area.msl")),
    ("std/spice/mosfet/mos1.msl", include_str!("../../std/spice/mosfet/mos1.msl")),
    ("std/spice/mosfet/mos2.msl", include_str!("../../std/spice/mosfet/mos2.msl")),
    ("std/spice/mosfet/mos3.msl", include_str!("../../std/spice/mosfet/mos3.msl")),
    ("std/spice/mosfet/mos6.msl", include_str!("../../std/spice/mosfet/mos6.msl")),
    ("std/spice/mosfet/mos9.msl", include_str!("../../std/spice/mosfet/mos9.msl")),
    ("std/spice/mosfet/vdmos.msl", include_str!("../../std/spice/mosfet/vdmos.msl")),
    ("std/spice/bsim/mod.msl", include_str!("../../std/spice/bsim/mod.msl")),
    ("std/spice/bsim/bulk.msl", include_str!("../../std/spice/bsim/bulk.msl")),
    ("std/spice/bsim/bsim1.msl", include_str!("../../std/spice/bsim/bsim1.msl")),
    ("std/spice/bsim/bsim2.msl", include_str!("../../std/spice/bsim/bsim2.msl")),
    ("std/spice/bsim/bsim3.msl", include_str!("../../std/spice/bsim/bsim3.msl")),
    ("std/spice/bsim/bsim3_v32.msl", include_str!("../../std/spice/bsim/bsim3_v32.msl")),
    ("std/spice/bsim/bsim3_v1.msl", include_str!("../../std/spice/bsim/bsim3_v1.msl")),
    ("std/spice/bsim/bsim3_v0.msl", include_str!("../../std/spice/bsim/bsim3_v0.msl")),
    ("std/spice/bsim/bsim4.msl", include_str!("../../std/spice/bsim/bsim4.msl")),
    ("std/spice/bsim/bsim4_v7.msl", include_str!("../../std/spice/bsim/bsim4_v7.msl")),
    ("std/spice/bsim/bsim4_v6.msl", include_str!("../../std/spice/bsim/bsim4_v6.msl")),
    ("std/spice/bsim/bsim4_v5.msl", include_str!("../../std/spice/bsim/bsim4_v5.msl")),
    ("std/spice/soi/mod.msl", include_str!("../../std/spice/soi/mod.msl")),
    ("std/spice/soi/terminals.msl", include_str!("../../std/spice/soi/terminals.msl")),
    ("std/spice/soi/soi3.msl", include_str!("../../std/spice/soi/soi3.msl")),
    ("std/spice/soi/bsim3_soi_pd.msl", include_str!("../../std/spice/soi/bsim3_soi_pd.msl")),
    ("std/spice/soi/bsim3_soi_fd.msl", include_str!("../../std/spice/soi/bsim3_soi_fd.msl")),
    ("std/spice/soi/bsim3_soi_dd.msl", include_str!("../../std/spice/soi/bsim3_soi_dd.msl")),
    ("std/spice/soi/bsim4_soi.msl", include_str!("../../std/spice/soi/bsim4_soi.msl")),
    ("std/spice/hisim/mod.msl", include_str!("../../std/spice/hisim/mod.msl")),
    ("std/spice/hisim/hisim2.msl", include_str!("../../std/spice/hisim/hisim2.msl")),
    ("std/spice/hisim/hisim_hv1.msl", include_str!("../../std/spice/hisim/hisim_hv1.msl")),
    ("std/spice/hisim/hisim_hv2.msl", include_str!("../../std/spice/hisim/hisim_hv2.msl")),
    ("std/mcu/mod.msl", include_str!("../../std/mcu/mod.msl")),
    ("std/mcu/io.msl", include_str!("../../std/mcu/io.msl")),
    ("std/mcu/pad.msl", include_str!("../../std/mcu/pad.msl")),
    ("std/mcu/adc.msl", include_str!("../../std/mcu/adc.msl")),
    ("std/mcu/dac.msl", include_str!("../../std/mcu/dac.msl")),
    ("std/mcu/supervisor.msl", include_str!("../../std/mcu/supervisor.msl")),
    ("std/mcu/chip.msl", include_str!("../../std/mcu/chip.msl")),
    ("std/mcu/logic.msl", include_str!("../../std/mcu/logic.msl")),
    ("std/mcu/esp32.msl", include_str!("../../std/mcu/esp32.msl")),
    ("std/bus/mod.msl", include_str!("../../std/bus/mod.msl")),
    ("std/bus/line.msl", include_str!("../../std/bus/line.msl")),
    ("std/bus/i2c.msl", include_str!("../../std/bus/i2c.msl")),
    ("std/bus/spi.msl", include_str!("../../std/bus/spi.msl")),
    ("std/bus/uart.msl", include_str!("../../std/bus/uart.msl")),
    ("std/bus/can.msl", include_str!("../../std/bus/can.msl")),
    ("std/bus/monitor.msl", include_str!("../../std/bus/monitor.msl")),
];

/// The embedded standard library as a host or a test reads it: a design that builds its own `std` from some of these
/// files (the library traits alone, `std/traits.msl`) takes their text from here.
pub struct StandardLibrary;

impl StandardLibrary {
    /// The text of the embedded file at `path` (`std/traits.msl`), `None` for a path the library does not hold.
    pub fn file(path: &str) -> Option<&'static str> {
        EMBEDDED.iter().find(|(embedded, _)| *embedded == path).map(|(_, text)| *text)
    }

    /// The path of every embedded file, the root first (`std/lib.msl`).
    pub fn paths() -> impl Iterator<Item = &'static str> {
        EMBEDDED.iter().map(|(path, _)| *path)
    }
}

/// The files of `std` a design reads (§3.6.2): the file of a `mod` item of `std` is read once a file already read
/// writes the name it declares, or the name is a segment of the path of a language item; a namespace no path can reach
/// is never parsed. A `pub use` of a `mod.msl` that re-exports items of its own namespaces is no such use: the file is
/// read when a file writes one of the re-exported names, or imports the re-exporting namespace whole (a glob, an alias). The files it reads are parsed here once, before the lowering, which takes each from here when its
/// `mod` item is lowered, so the files are lowered in the order their `mod` items name them, as they always were.
#[derive(Default)]
pub(crate) struct StandardLibraryReach {
    /// Every identifier a file read writes, but the names its `mod` items declare, and every segment of the path of a
    /// language item.
    names: BTreeSet<String>,
    /// The external `mod` items of the files of `std` read, whose names no file read has written yet.
    waiting: Vec<WaitingNamespace>,
    /// The canonical candidate files of every `mod` item reached: the lowering reads (or refuses, `E0161`) only these.
    reached: BTreeSet<PathBuf>,
    /// The files of `std` reached and read, parsed, by canonical path, until the lowering takes them.
    parsed: BTreeMap<PathBuf, Arc<ParseResult>>,
    /// The namespaces of `std` marked `#[on_demand]`: the re-export of the prelude is no use of their name.
    on_demand: BTreeSet<String>,
    /// Every name a `use` writes other than as the prefix of the items it names (`use a::b::*;`, `use a::b as c;`,
    /// `use a::{b};`): the namespace of that name may be reached whole, so every namespace it re-exports from is read.
    whole: BTreeSet<String>,
    /// Whether the root of `std` was read: the files lowered before are the project's.
    opened: bool,
    /// Whether every namespace is read, whatever the files write.
    everything: bool,
}

/// An external `mod` item of a file of `std`: the name it declares and the two files it may load.
struct WaitingNamespace {
    /// The namespace's name.
    name: String,
    /// The files `mod name;` may load (§3.6.2).
    candidates: [PathBuf; 2],
    /// Whether the namespace is marked `#[on_demand]`.
    on_demand: bool,
    /// The names of the public items of an `#[on_demand]` namespace, each of which demands it as its own name does.
    items: Vec<String>,
    /// The re-export of the namespace by the `mod.msl` that declares it, if it has one.
    reexport: Option<Reexport>,
}

impl WaitingNamespace {
    /// Whether what the files read write (`names`, and `whole` of [`StandardLibraryReach`]) demands the namespace.
    fn is_demanded(&self, names: &BTreeSet<String>, whole: &BTreeSet<String>) -> bool {
        names.contains(&self.name)
            || self.items.iter().any(|item| names.contains(item))
            || self.reexport.as_ref().is_some_and(|reexport| {
                whole.contains(&reexport.by) || reexport.names.iter().any(|name| names.contains(name))
            })
    }
}

/// What a `mod.msl` of `std` re-exports of one of its namespaces.
#[derive(Clone)]
struct Reexport {
    /// The name of the re-exporting namespace.
    by: String,
    /// The names the re-exported items take in it.
    names: Vec<String>,
}

/// The `pub use` items of one file of `std` that only re-export items of the namespaces the file itself declares.
#[derive(Default)]
struct SiblingReexports {
    /// The names re-exported from each namespace.
    names: BTreeMap<String, Vec<String>>,
    /// The spans of those `use` items: what they write reads no file.
    spans: Vec<Span>,
}

impl SiblingReexports {
    /// The re-exports of `items`, the items of a file that is not the root.
    fn of(items: &[ast::Item]) -> Self {
        let declared: BTreeSet<&str> = items
            .iter()
            .filter_map(|item| match &item.kind {
                ast::ItemKind::Mod(namespace) if namespace.items.is_none() => Some(namespace.name.name.as_str()),
                _ => None,
            })
            .collect();
        let mut found = SiblingReexports::default();
        for item in items.iter().filter(|item| item.public) {
            let ast::ItemKind::Use(tree) = &item.kind else { continue };
            let Some(head) = tree.path.first().filter(|head| declared.contains(head.name.as_str())) else { continue };
            let mut names = Vec::new();
            if Self::leaves(tree, &mut names) {
                found.names.entry(head.name.clone()).or_default().extend(names);
                found.spans.push(item.span.0);
            }
        }
        found
    }

    /// Append the name each leaf of `tree` takes; false for a tree with a leaf that names no single item (`*`, `self`).
    fn leaves(tree: &ast::UseTree, names: &mut Vec<String>) -> bool {
        match &tree.kind {
            ast::UseKind::Glob => false,
            ast::UseKind::Group(children) => children.iter().all(|child| Self::leaves(child, names)),
            ast::UseKind::Simple { alias } => match alias.as_ref().or_else(|| tree.path.last()) {
                Some(name) if name.name != PathWord::SELF_VALUE => {
                    names.push(name.name.clone());
                    true
                }
                _ => false,
            },
        }
    }

    /// Whether `span` lies in one of the re-exporting items.
    fn covers(&self, span: &Span) -> bool {
        self.spans.iter().any(|item| item.start <= span.start && span.end <= item.end)
    }
}

/// The tokens of one file of `std` or of the project, read for the names its `use` items write.
struct WrittenTokens(Vec<(Token, Span)>);

impl WrittenTokens {
    /// Whether the identifier at `at`, in a `use`, is only the prefix of the items the `use` names: `a::b`, or
    /// `a::{b, c}` with no `*` and no `self` among them.
    fn is_prefix(&self, at: usize) -> bool {
        let token = |index: usize| self.0.get(index).map(|(token, _)| token);
        if token(at + 1) != Some(&Token::Punctuation(Punctuation::ColonColon)) {
            return false;
        }
        match token(at + 2) {
            Some(Token::Identifier(_) | Token::RawIdentifier(_)) => true,
            Some(Token::Punctuation(Punctuation::LeftBrace)) => {
                let mut depth = 0_usize;
                for (token, _) in &self.0[at + 2..] {
                    match token {
                        Token::Punctuation(Punctuation::LeftBrace) => depth += 1,
                        Token::Punctuation(Punctuation::RightBrace) => depth -= 1,
                        Token::Punctuation(Punctuation::Star) | Token::Keyword(Keyword::SelfLower) => return false,
                        _ => {}
                    }
                    if depth == 0 {
                        return true;
                    }
                }
                false
            }
            _ => false,
        }
    }
}

impl StandardLibraryReach {
    /// The reach before any file is read: the names of the paths of the language items, which the compiler resolves in
    /// every design.
    pub(crate) fn new() -> Self {
        let mut reach = StandardLibraryReach::default();
        reach.names.extend(LanguageItem::PATHS.iter().flat_map(|(_, path, _)| path.split("::")).map(str::to_string));
        reach
    }

    /// The reach of a design that reads the whole library.
    pub(crate) fn whole() -> Self {
        let mut reach = StandardLibraryReach::new();
        reach.everything = true;
        reach
    }

    /// Take the names a file of the project writes, as it is parsed. A file of `std` has its own taken when it is read.
    pub(crate) fn note_project_file(&mut self, file: &ast::File, text: &str) {
        if !self.opened {
            self.visit(file, text, None);
        }
    }

    /// Read the root of `std` at `path` and, after it, every file a file read names.
    pub(crate) fn open(&mut self, path: &Path, bytes: &[u8], provider: &dyn SourceProvider) {
        self.opened = true;
        self.read(path, bytes, true, provider);
        self.advance(provider);
    }

    /// Whether the `mod` item whose candidate files are `candidates` is one of `std` that no file read names: the
    /// lowering leaves it empty.
    pub(crate) fn holds_back(&self, candidates: &[PathBuf; 2], provider: &dyn SourceProvider) -> bool {
        self.opened && !candidates.iter().any(|candidate| self.reached.contains(&provider.canonical(candidate)))
    }

    /// The file at `path` as parsed when it was read, once.
    pub(crate) fn take_parsed(&mut self, path: &Path, provider: &dyn SourceProvider) -> Option<Arc<ParseResult>> {
        self.parsed.remove(&provider.canonical(path))
    }

    /// Read every waiting `mod` item whose name a file read writes, until none is left whose name is written.
    fn advance(&mut self, provider: &dyn SourceProvider) {
        while let Some(at) = self.waiting.iter().position(|namespace| self.everything || namespace.is_demanded(&self.names, &self.whole)) {
            let namespace = self.waiting.swap_remove(at);
            self.reached.extend(namespace.candidates.iter().map(|candidate| provider.canonical(candidate)));
            let found: Vec<(&PathBuf, Vec<u8>)> =
                namespace.candidates.iter().filter_map(|candidate| provider.read(candidate).map(|bytes| (candidate, bytes))).collect();
            // none or both is `E0161`, which the lowering reports
            if let [(path, bytes)] = found.as_slice() {
                if !self.parsed.contains_key(&provider.canonical(path)) {
                    self.read(path, bytes, false, provider);
                }
            }
        }
    }

    /// Parse the file of `std` at `path`, keep it for the lowering and take its names and its `mod` items.
    fn read(&mut self, path: &Path, bytes: &[u8], is_root: bool, provider: &dyn SourceProvider) {
        let parsed = StandardParses::of(bytes);
        self.visit(&parsed.file, &String::from_utf8_lossy(bytes), Some((path, is_root)));
        self.parsed.insert(provider.canonical(path), parsed);
        for waiting in self.waiting.iter_mut().filter(|waiting| waiting.on_demand && waiting.items.is_empty()) {
            let sources = waiting.candidates.iter().filter_map(|candidate| provider.read(candidate));
            waiting.items = sources.flat_map(|bytes| Self::public_names(&StandardParses::of(&bytes).file)).collect();
        }
    }

    /// The names of the public items `file` declares at its top level.
    fn public_names(file: &ast::File) -> Vec<String> {
        let named = file.items.iter().filter(|item| item.public).filter_map(|item| match &item.kind {
            ast::ItemKind::Fn(declared) => Some(&declared.name),
            ast::ItemKind::Struct(declared) => Some(&declared.name),
            ast::ItemKind::Enum(declared) => Some(&declared.name),
            ast::ItemKind::Trait(declared) => Some(&declared.name),
            ast::ItemKind::Const(declared) => Some(&declared.name),
            _ => None,
        });
        named.map(|name| name.name.clone()).collect()
    }

    /// Take the names `file` writes; with `layout` (its path and whether it is a root), it is a file of `std` and its
    /// external `mod` items wait for their names.
    fn visit(&mut self, file: &ast::File, text: &str, layout: Option<(&Path, bool)>) {
        let mut declared = Vec::new();
        let reexports = match layout {
            Some((_, false)) => SiblingReexports::of(&file.items),
            _ => SiblingReexports::default(),
        };
        let waiting_before = self.waiting.len();
        self.declare(&file.items, layout, &mut Vec::new(), &mut declared);
        if let Some((path, _)) = layout {
            let by = Self::namespace_name(path);
            for namespace in &mut self.waiting[waiting_before..] {
                namespace.reexport = reexports.names.get(&namespace.name).map(|names| Reexport { by: by.clone(), names: names.clone() });
            }
        }
        let written = WrittenTokens(Lexer::tokenize(text).0);
        let mut in_use = false;
        for (at, (token, span)) in written.0.iter().enumerate() {
            match token {
                Token::Keyword(Keyword::Use) => in_use = true,
                Token::Punctuation(Punctuation::Semi) => in_use = false,
                Token::Identifier(name) | Token::RawIdentifier(name) if !declared.contains(span) && !reexports.covers(span) => {
                    if in_use && !written.is_prefix(at) {
                        self.whole.insert(name.clone());
                    }
                    self.names.insert(name.clone());
                }
                _ => {}
            }
        }
    }

    /// The name of the namespace whose file is at `path`: `a` for `a.msl` and for `a/mod.msl`.
    fn namespace_name(path: &Path) -> String {
        let owns_its_directory = path.file_name().is_some_and(|file| file == SourceWord::MODULE_FILE);
        let named = if owns_its_directory { path.parent().and_then(Path::file_name) } else { path.file_stem() };
        named.map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
    }

    /// Record the span of the name of every `mod` item of `items`, the inline ones' items included; with `layout`, each
    /// external one waits for its name.
    fn declare(&mut self, items: &[ast::Item], layout: Option<(&Path, bool)>, inline: &mut Vec<String>, declared: &mut Vec<Span>) {
        for item in items {
            if let (ast::ItemKind::Use(used), Some(_)) = (&item.kind, layout)
                && item.public
                && matches!(used.kind, ast::UseKind::Glob)
                && used.path.last().is_some_and(|last| self.on_demand.contains(&last.name))
            {
                declared.extend(used.path.iter().map(|segment| segment.span.0));
            }
            let ast::ItemKind::Mod(namespace) = &item.kind else { continue };
            declared.push(namespace.name.span.0);
            match (&namespace.items, layout) {
                (Some(inner), _) => {
                    inline.push(namespace.name.name.clone());
                    self.declare(inner, layout, inline, declared);
                    inline.pop();
                }
                (None, Some((path, is_root))) => {
                    let candidates = ModLayout::new(path, is_root, inline).candidates(&namespace.name.name);
                    let on_demand = item.meta.attributes.iter().any(|attribute| matches!(attribute.path.segments.as_slice(), [only] if only.identifier.name == AttributeWord::ON_DEMAND));
                    if on_demand {
                        self.on_demand.insert(namespace.name.name.clone());
                    }
                    self.waiting.push(WaitingNamespace { name: namespace.name.name.clone(), candidates, on_demand, items: Vec::new(), reexport: None });
                }
                (None, None) => {}
            }
        }
    }
}
