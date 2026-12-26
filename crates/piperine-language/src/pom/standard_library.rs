//! The standard library, embedded in the binary as a source tree: the files the builder lowers
//! after every project file unless `DesignBuilder::std_source` replaces them, each read only when a
//! file already read names its namespace, or, for a namespace marked `#[on_demand]`, one of its items (§3.6.2).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::language_items::LanguageItem;
use super::source::{ModLayout, SourceProvider};
use super::standard_parses::StandardParses;
use crate::msl::ast;
use crate::msl::lexer::Token;
use crate::msl::parser::ParseResult;
use crate::msl::words::AttributeWord;
use crate::msl::{Lexer, Span};

/// The embedded files as `(path, text)`; the first is the root of `std`.
pub(crate) const EMBEDDED: [(&str, &str); 94] = [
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
    ("std/mcu.msl", include_str!("../../std/mcu.msl")),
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
/// is never parsed. The files it reads are parsed here once, before the lowering, which takes each from here when its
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
    /// Whether the root of `std` was read: the files lowered before are the project's.
    opened: bool,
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
}

impl StandardLibraryReach {
    /// The reach before any file is read: the names of the paths of the language items, which the compiler resolves in
    /// every design.
    pub(crate) fn new() -> Self {
        let mut reach = StandardLibraryReach::default();
        reach.names.extend(LanguageItem::PATHS.iter().flat_map(|(_, path, _)| path.split("::")).map(str::to_string));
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
        while let Some(at) = self.waiting.iter().position(|namespace| std::iter::once(&namespace.name).chain(&namespace.items).any(|name| self.names.contains(name))) {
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
        self.declare(&file.items, layout, &mut Vec::new(), &mut declared);
        for (token, span) in Lexer::tokenize(text).0 {
            if let Token::Identifier(name) | Token::RawIdentifier(name) = token {
                if !declared.contains(&span) {
                    self.names.insert(name);
                }
            }
        }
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
                    self.waiting.push(WaitingNamespace { name: namespace.name.name.clone(), candidates, on_demand, items: Vec::new() });
                }
                (None, None) => {}
            }
        }
    }
}
