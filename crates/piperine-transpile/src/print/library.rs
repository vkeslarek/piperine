//! `LibraryPrinter`: a design as one Rust source text, `design.rs` (design "What the generated
//! source looks like").
//!
//! The file holds a header, `extern crate piperine_runtime as runtime;` (the runtime, built once), the imports the text names and
//! nothing more, every IR function a running body reaches (`ExpressionPrinter::function`), one `pub
//! mod` per body that runs, and `piperine_abi_1`. A body's module holds one unit struct; its
//! `impl` holds the shape (the plan's, printed by `ShapePrinter`, built once) and one Rust
//! function per function of the shape (`AnalogPrinter`); its `DeviceImplementation` impl gives every instance
//! that shape (no M1 param is structural), runs function `k` through a `match` with one commented
//! arm per function and reaction `k` through another per reaction of the shape (a body with none
//! answers every `k` with a `Fault`). `piperine_abi_1` returns the library of the modules,
//! built once, in body order; each module keeps its body's MSL name as its ABI name.
//!
//! Exporting the symbol takes `#[unsafe(no_mangle)]` in edition 2024: an attribute, no `unsafe`
//! block; every unsafe operation stays in the ABI crate's thunks.

use std::rc::Rc;
use std::collections::BTreeSet;

use piperine_ir::{EventSource, Expression, ExpressionId, FunctionId, Ir, StatementId};
use piperine_plan::{BodyPlan, DerivePlan, FusionMode, PlanMode};

use crate::TranspileError;
use crate::print::analog::chunks::BlockChunks;
use crate::runtime::tables::TableSection;
use crate::print::called_functions::CalledFunctions;
use crate::print::fused::{FusedUnitPrinter, FusedUnits};
use crate::print::{AnalogPrinter, HistoryPrinter, NoisePrinter, OperatingPointPrinter, PreparedPrinter, DerivePrinter, DigitalPrinter, ShapePrinter, TableWriter, Text, ExpressionPrinter, PrintFacts};

/// Prints a design.
#[derive(Debug)]
pub struct LibraryPrinter;

/// How a design is printed: what a test changes to compare two prints of one design.
#[derive(Debug, Clone, Copy)]
pub struct PrintOptions {
    /// The most statements one function of a block holds before it is printed in runs (`BlockChunks`).
    pub block_bound: usize,
    /// Whether `terms` and `signals` take their partials from dual numbers, the oracle the written partials are compared
    /// with, whatever the table of a body holds.
    pub dual_partials: bool,
}

impl Default for PrintOptions {
    fn default() -> PrintOptions {
        PrintOptions { block_bound: BlockChunks::BOUND, dual_partials: false }
    }
}

/// A printed design: its Rust source (`design.rs`) and its table file (`tables.bin`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrintedDesign {
    /// The Rust source.
    pub source: String,
    /// The text of the runtime's module `tuples` for this design: the implementations for the tuples it holds, which
    /// only the runtime's crate may write (`TypeItems::tuple_implementations`).
    pub tuples: String,
    /// The bytes of the table file the source brings in by `include_bytes!`.
    pub tables: Vec<u8>,
}

impl LibraryPrinter {
    /// The word of the function the library opens its table file with (`library_tables_`).
    pub const TABLES: &'static str = "library_tables";

    /// The name every design's library gives itself (`Library.name`): the same for all, since a library is shared by
    /// designs whose tops have other names, and no host reads it.
    const LIBRARY_NAME: &'static str = "design";

    /// `ir` as one Rust source text; `plans` holds one entry per body, `None` for a body with
    /// nothing to run; `units`, when given, adds the module of each domain's unit after the bodies' own. The design's
    /// derive plan is computed here: a caller that holds one prints with `design_with_derive_plan`.
    pub fn design(ir: &Ir, plans: &[Option<BodyPlan>], units: Option<&FusedUnits>) -> Result<String, TranspileError> {
        LibraryPrinter::design_with_derive_plan(ir, plans, units, &DerivePlan::of(ir))
    }

    /// `LibraryPrinter::design`, the derive functions printed from `derived`, the design's derive plan.
    pub fn design_with_derive_plan(ir: &Ir, plans: &[Option<BodyPlan>], units: Option<&FusedUnits>, derived: &DerivePlan) -> Result<String, TranspileError> {
        LibraryPrinter::printed(ir, plans, units, derived).map(|printed| printed.source)
    }

    /// The design as its Rust source and the table file the source brings in (`tables.bin`): what a cache entry
    /// holds beside the library.
    pub fn printed(ir: &Ir, plans: &[Option<BodyPlan>], units: Option<&FusedUnits>, derived: &DerivePlan) -> Result<PrintedDesign, TranspileError> {
        LibraryPrinter::printed_with(ir, plans, units, derived, PrintOptions::default())
    }

    /// `LibraryPrinter::printed` as `options` asks.
    pub fn printed_with(ir: &Ir, plans: &[Option<BodyPlan>], units: Option<&FusedUnits>, derived: &DerivePlan, options: PrintOptions) -> Result<PrintedDesign, TranspileError> {
        let source = LibraryPrinter::source(ir, plans, units, derived, options)?;
        let tuples = LibraryPrinter::tuples(ir);
        Ok(PrintedDesign { source, tuples, tables: LibraryPrinter::tables(ir, plans, units).finish() })
    }

    /// The module `tuples` of the design's runtime, empty for a design with no tuple: `crate` is the runtime there, which the printed items spell `runtime`.
    fn tuples(ir: &Ir) -> String {
        let implementations = PrintFacts::of(ir).types().tuple_implementations();
        if implementations.is_empty() {
            return String::new();
        }
        let mut t = Text::new();
        t.line("//! The implementations of the runtime's traits for the tuples of one design.");
        t.line("");
        t.line("use crate as runtime;");
        for item in implementations {
            t.line("");
            t.line(item.trim_end());
        }
        t.finish()
    }

    /// The table file of the design: the shape of each body that runs (owned by its body index) and of each fused
    /// unit (owned by `TableSection::unit_owner`), and the run tables of each fused unit.
    fn tables(ir: &Ir, plans: &[Option<BodyPlan>], units: Option<&FusedUnits>) -> TableWriter {
        let mut tables = TableWriter::new();
        for body in ir.bodies() {
            if let Some(plan) = LibraryPrinter::printed_plan(body, plans) {
                tables.shape(body.id().index() as u32, plan.builder());
            }
        }
        for (k, unit) in units.map_or(&[][..], |units| &units.shapes).iter().enumerate() {
            tables.shape(TableSection::unit_owner(k as u32), &unit.builder);
        }
        for module in units.map_or(&[][..], |units| &units.modules) {
            tables.sections(&module.rows);
        }
        tables
    }

    /// The plan of `body` the library prints: none for a body with nothing to run, and none for an external body,
    /// whose code is the library it links.
    fn printed_plan<'p>(body: piperine_ir::Body<'_>, plans: &'p [Option<BodyPlan>]) -> Option<&'p BodyPlan> {
        plans.get(body.id().index()).and_then(Option::as_ref).filter(|_| body.external().is_none())
    }

    /// The Rust source of the design.
    fn source(ir: &Ir, plans: &[Option<BodyPlan>], units: Option<&FusedUnits>, derived: &DerivePlan, options: PrintOptions) -> Result<String, TranspileError> {
        let top = ir.top();
        let design = top.body().name();
        let at = top.body().origin().clone();
        let running: Vec<(piperine_ir::Body<'_>, &BodyPlan)> =
            ir.bodies().filter_map(|b| LibraryPrinter::printed_plan(b, plans).map(|p| (b, p))).collect();

        let mut uses: BTreeSet<&'static str> = BTreeSet::new();
        let mut shapes = ShapePrinter::new();

        // The IR functions the running bodies reach, in arena order.
        let functions = Self::reached(ir, &running, derived);
        let facts = PrintFacts::of(ir);
        let printed_names: BTreeSet<String> = functions.iter().map(|f| facts.function_name(*f).to_string()).collect();
        let mut function_texts = Vec::new();
        for f in &functions {
            function_texts.push((facts.function_name(*f).to_string(), ExpressionPrinter::function_in(&facts, *f)?));
        }

        // One module per running body. A module and its device type are items of the printer beside the author's types and
        // functions: where one of those prints alike, the printer's item takes a generated name.
        let types = facts.types();
        let mut modules = Vec::new();
        let mut taken = BTreeSet::new();
        for (body, plan) in &running {
            let snake = Self::snake(body.name());
            let mut module = Text::identifier(&snake);
            if types.takes(&module) || !taken.insert(module.clone()) {
                module = Text::generated(&format!("{snake}_{}", body.id().index()));
                taken.insert(module.clone());
            }
            let camel = Self::camel(&Text::spelled_cased(body.name()));
            let mut strukt = Text::identifier(&camel);
            if types.takes(&strukt) || printed_names.contains(&strukt) {
                strukt = Text::generated(&format!("{camel}Device"));
            }
            let text = Self::body(&facts, body, plan, &module, &strukt, &mut shapes, &mut uses, options)?;
            modules.push((body.name().to_string(), module, strukt, text));
        }
        for (index, unit) in units.map_or(&[][..], |units| &units.modules).iter().enumerate() {
            modules.push((unit.name.clone(), unit.module.clone(), FusedUnitPrinter::struct_type(FusionMode::Full), unit.text.clone()));
            // the tracked form is a second device type of the same module: its text is printed once, above
            modules.push((FusedUnitPrinter::device_name(index, FusionMode::Tracked), unit.module.clone(), FusedUnitPrinter::struct_type(FusionMode::Tracked), String::new()));
        }
        uses.extend(units.iter().flat_map(|units| units.uses.iter().copied()));
        uses.extend(shapes.uses().iter().copied());
        for path in ["piperine_abi::raw::RawLibrary", "piperine_abi::raw::RawDeviceType", "std::sync::OnceLock"] {
            uses.insert(path);
        }
        if !modules.is_empty() {
            uses.insert("piperine_abi::thunk::Thunk");
        }
        if !derived.is_empty() {
            uses.insert("piperine_abi::raw::List");
            uses.insert("piperine_abi::raw::BytesMut");
        }
        // a function is printed only where the code names it: the IR reaches more than the printed code calls
        let items = types.arena_items(&facts)?;
        let derive = DerivePrinter::text(&facts, derived)?;
        let code = items.iter().map(String::as_str).chain(modules.iter().map(|(_, _, _, text)| text.as_str())).chain(derive.as_deref());
        let called = CalledFunctions::of(&function_texts, code);
        if called.iter().any(|place| functions.iter().nth(*place).is_some_and(|f| facts.is_generic(*f))) {
            uses.insert("runtime::RuntimeReal");
        }

        let mut t = Text::new();
        t.line(&format!("// design {design}, generated by piperine-transpile. Do not edit: edit the model."));
        t.comment(&format!("design {design}: the runtime types `RuntimeReal` and `RealDual` (runtime.rs)"), &at);
        t.line("extern crate piperine_runtime as runtime;");
        t.line("");
        for line in Self::imports(&uses) {
            t.line(&line);
        }
        for item in &items {
            t.line("");
            t.line(item.trim_end());
        }
        for (_, (_, text)) in function_texts.iter().enumerate().filter(|(place, _)| called.contains(place)) {
            t.line("");
            t.line(text.trim_end());
        }
        for (_, _, _, text) in modules.iter().filter(|(_, _, _, text)| !text.is_empty()) {
            t.line("");
            t.line(text);
        }
        t.line("");
        Self::tables_item(&mut t, design, &at);
        t.line("");
        t.comment(&format!("design {design}: the library, one module per body that runs, in body order"), &at);
        t.line("#[unsafe(no_mangle)]");
        t.line("pub extern \"C\" fn piperine_abi_1() -> *const RawLibrary {");
        t.indented(|t| {
            t.line(&format!("static MODULES: OnceLock<[RawDeviceType; {}]> = OnceLock::new();", modules.len()));
            t.line("static LIBRARY: OnceLock<RawLibrary> = OnceLock::new();");
            if modules.is_empty() {
                t.line("let modules = MODULES.get_or_init(|| []);");
            } else {
                t.line("let modules = MODULES.get_or_init(|| {");
                t.indented(|t| {
                    t.line("[");
                    t.indented(|t| {
                        for (name, module, strukt, _) in &modules {
                            t.line(&format!("Thunk::<{module}::{strukt}>::implemented({name:?}),"));
                        }
                    });
                    t.line("]");
                });
                t.line("});");
            }
            t.line(&format!("LIBRARY.get_or_init(|| RawLibrary::revised({:?}, modules))", Self::LIBRARY_NAME));
        });
        t.line("}");
        if let Some(derive) = derive {
            t.line("");
            t.line(&derive);
        }
        Ok(t.finish())
    }

    /// The table file of the library: `tables.bin`, brought in by `include_bytes!` and opened once, its header checked
    /// (design.md §6.3). A table the runtime refuses is a panic naming its fault, as a shape the plan froze is.
    fn tables_item(t: &mut Text, design: &str, at: &piperine_ir::IrOrigin) {
        let name = Text::generated(LibraryPrinter::TABLES);
        t.comment(&format!("design {design}: the table file of the library (tables.bin), opened once"), at);
        t.line(&format!("pub fn {name}() -> &'static runtime::LibraryTables<'static> {{"));
        t.indented(|t| {
            t.line("static TABLES: OnceLock<runtime::LibraryTables<'static>> = OnceLock::new();");
            t.line("TABLES.get_or_init(|| runtime::LibraryTables::open(include_bytes!(\"tables.bin\")).unwrap_or_else(|fault| panic!(\"the table file of the library is refused: {}\", fault.message)))");
        });
        t.line("}");
    }

    /// The `pub mod` of one body.
    fn body<'a>(
        facts: &Rc<PrintFacts<'a>>,
        body: &piperine_ir::Body<'a>,
        plan: &'a BodyPlan,
        module: &str,
        strukt: &str,
        shapes: &mut ShapePrinter,
        uses: &mut BTreeSet<&'static str>,
        options: PrintOptions,
    ) -> Result<String, TranspileError> {
        let name = body.name();
        let label = Text::body_label(name);
        let at = body.origin();
        Self::distinct_names(body)?;
        let analog = AnalogPrinter::sharing(facts.clone(), *body, plan).with_options(options);
        let digital = DigitalPrinter::sharing(facts.clone(), *body, plan);
        let mut functions = Vec::new();
        let mut arms = Vec::new();
        let mut reaction_arms = Vec::new();
        let mut fn_names: Vec<String> = Vec::new();
        for (k, f) in plan.functions().iter().enumerate() {
            let (text, call) = match f.mode {
                PlanMode::Terms => (analog.terms(k)?, "terms".to_string()),
                PlanMode::Prepared => (PreparedPrinter::new(&analog).values_functions(k)?, digital.function_name(f)),
                PlanMode::OperatingPoint => (OperatingPointPrinter::new(&analog).function(k)?, OperatingPointPrinter::new(&analog).name(k)),
                PlanMode::Signals => (analog.signals(k)?, digital.function_name(f)),
                PlanMode::Output(_) => (analog.output(k, &digital.function_name(f))?, digital.function_name(f)),
                PlanMode::Limit(s) => (analog.limit(k)?, format!("{}_limit", Self::site(body.limits(), s))),
                PlanMode::Stimulus(s) => (analog.stimulus(k)?, format!("{}_stim", Self::site(body.stimuli(), s))),
                PlanMode::Check(p) => {
                    uses.insert("piperine_abi::layout::HIGH");
                    uses.insert("piperine_abi::layout::LOW");
                    let param = body.params().get(p as usize).map_or_else(|| p.to_string(), |x| x.name.clone());
                    (analog.check(k)?, format!("{param}_check"))
                }
                PlanMode::Drive(_) => (digital.drive(k)?, digital.function_name(f)),
                PlanMode::Event(_) | PlanMode::DelayedEvent(_) | PlanMode::Rearm { .. } => (digital.event(k)?, digital.function_name(f)),
                PlanMode::Cross { .. } => (digital.cross(k)?, digital.function_name(f)),
                PlanMode::LeastDelay(_) => (digital.least_delay(k)?, digital.function_name(f)),
                PlanMode::Ttol(_) | PlanMode::Etol(_) => (analog.tolerance(k)?, digital.function_name(f)),
                PlanMode::Cap(_) => (analog.cap(k)?, digital.function_name(f)),
                PlanMode::History(..) => (HistoryPrinter::new(&analog).function(k)?, digital.function_name(f)),
                PlanMode::Noise => (NoisePrinter::new(&analog).densities(k)?, digital.function_name(f)),
            };
            if matches!(f.mode, PlanMode::Terms | PlanMode::Signals | PlanMode::Output(_) | PlanMode::Limit(_) | PlanMode::Cross { .. }) && text.contains("RealDual") {
                uses.insert("runtime::RealDual");
            }
            if matches!(f.mode, PlanMode::Terms | PlanMode::OperatingPoint | PlanMode::Signals | PlanMode::Output(_) | PlanMode::Prepared | PlanMode::Limit(_) | PlanMode::Stimulus(_) | PlanMode::Check(_) | PlanMode::Ttol(_) | PlanMode::Etol(_) | PlanMode::Cap(_) | PlanMode::History(..) | PlanMode::Noise | PlanMode::Cross { .. }) {
                uses.insert("runtime::RuntimeReal");
            }
            functions.push(text);
            fn_names.push(call.clone());
            let shape = plan.shape();
            let entry = shape.functions.get(k);
            let (fname, origin) = entry.map_or(("", ""), |e| (e.name.as_str(), e.origin.as_str()));
            arms.push(format!("// function {k} `{fname}` @ {origin}\n{k} => Self::{call}(cx),"));
        }
        for (k, r) in plan.reactions().iter().enumerate() {
            let call = digital.reaction_name(r);
            functions.push(digital.reaction(k)?);
            fn_names.push(call.clone());
            let shape = plan.shape();
            let (rname, origin) = shape.reactions.get(k).map_or(("", ""), |x| (x.name.as_str(), x.origin.as_str()));
            reaction_arms.push(format!("// reaction {k} `{rname}` @ {origin}\n{k} => Self::{call}(cx),"));
        }
        if functions.iter().any(|text| text.contains("Self::prepared_faults"))
            && let Some(k) = plan.functions().iter().position(|f| f.mode == PlanMode::Prepared)
        {
            functions.push(PreparedPrinter::new(&analog).faults_function(k)?);
        }
        Self::distinct(body, &fn_names)?;
        for path in [
            "piperine_abi::device::DeviceImplementation",
            "piperine_abi::device::Fault",
            "piperine_abi::device::ParameterValues",
            "piperine_abi::device::ReactionOutcome",
            "piperine_abi::lens::FunctionFrameLens",
            "piperine_abi::lens::ReactionFrameLens",
            "piperine_abi::shape::builder::SharedShape",
            "piperine_abi::shape::index::FunctionIndex",
            "piperine_abi::shape::index::ReactionIndex",
            "std::sync::OnceLock",
        ] {
            uses.insert(path);
        }
        // a function reads and writes its frame by position (`print/frame.rs`)
        if plan.functions().iter().map(|f| &f.reads).chain(plan.reactions().iter().map(|r| &r.reads)).any(|reads| !reads.is_empty()) {
            uses.insert("piperine_abi::shape::index::ReadPosition");
        }
        if plan.functions().iter().any(|f| !f.writes.is_empty()) {
            uses.insert("piperine_abi::shape::index::WritePosition");
        }
        // a trace's record is written through `Carried`; a session parameter's pin is decoded in place
        if !body.traces().is_empty() {
            uses.insert("runtime::Carried");
        }
        let shape = shapes.prototype(body.id().index() as u32);

        let mut t = Text::new();
        t.comment(&format!("body {name}"), at);
        t.line(&format!("pub mod {module} {{"));
        t.indented(|t| {
            t.line("use super::*;");
            t.line("");
            t.line(&format!("pub struct {strukt};"));
            t.line("");
            Self::inherent_impl(t, (strukt, &label, at), &shape, &functions);
            t.line("");
            Self::device_impl(t, (strukt, &label, at), name, (&arms, &reaction_arms));
        });
        t.line("}");
        let mut text = t.finish();
        text.pop();
        Ok(text)
    }

    /// The inherent `impl` of a body's type: its shape, built once, and its functions.
    fn inherent_impl(t: &mut Text, (strukt, label, at): (&str, &str, &piperine_ir::IrOrigin), shape: &str, functions: &[String]) {
        t.line(&format!("impl {strukt} {{"));
        t.indented(|t| {
            t.comment(&format!("body {label}: the shape every instance gets, built once"), at);
            t.line("fn shape() -> &'static SharedShape {");
            t.indented(|t| {
                t.line("static SHAPE: OnceLock<SharedShape> = OnceLock::new();");
                t.line("SHAPE.get_or_init(|| {");
                t.indented(|t| t.line(&shape));
                t.line("})");
            });
            t.line("}");
            for f in functions {
                t.line("");
                t.line(f);
            }
        });
        t.line("}");
    }

    /// The `DeviceImplementation` of a body's type: its shape and the dispatch of its functions and reactions.
    fn device_impl(t: &mut Text, (strukt, label, at): (&str, &str, &piperine_ir::IrOrigin), name: &str, (arms, reaction_arms): (&[String], &[String])) {
        t.line(&format!("impl DeviceImplementation for {strukt} {{"));
        t.indented(|t| {
            t.comment(&format!("body {label}: the shape at default values"), at);
            t.line("fn default_shape() -> &'static SharedShape {");
            t.indented(|t| t.line("Self::shape()"));
            t.line("}");
            t.line("");
            t.comment(&format!("body {label}: every instance gets the one shape; no param is structural"), at);
            t.line("fn create(_values: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {");
            t.indented(|t| t.line(&format!("Ok(({strukt}, Self::shape().clone()))")));
            t.line("}");
            t.line("");
            t.comment(&format!("body {label}: function `k` of the shape"), at);
            let cx = if arms.is_empty() { "_cx" } else { "cx" };
            t.line(&format!("fn evaluate(&self, function: FunctionIndex, {cx}: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {{"));
            t.indented(|t| {
                t.line("match function.position() {");
                t.indented(|t| {
                    for arm in arms {
                        t.line(arm);
                    }
                    t.line(&format!("k => Err(Fault::new(2, format!(\"{}: function {{k}} does not exist\"))),", Text::in_format(name)));
                });
                t.line("}");
            });
            t.line("}");
            t.line("");
            if reaction_arms.is_empty() {
                t.comment(&format!("body {label}: it has no reaction"), at);
                t.line("fn react(&self, reaction: ReactionIndex, _cx: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {");
                t.indented(|t| t.line(&format!("Err(Fault::new(2, format!(\"{}: reaction {{}} does not exist\", reaction.position())))", Text::in_format(name))));
                t.line("}");
            } else {
                t.comment(&format!("body {label}: reaction `k` of the shape"), at);
                t.line("fn react(&self, reaction: ReactionIndex, cx: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {");
                t.indented(|t| {
                    t.line("match reaction.position() {");
                    t.indented(|t| {
                        for arm in reaction_arms {
                            t.line(arm);
                        }
                        t.line(&format!("k => Err(Fault::new(2, format!(\"{}: reaction {{k}} does not exist\"))),", Text::in_format(name)));
                    });
                    t.line("}");
                });
                t.line("}");
            }
        });
        t.line("}");
    }

    /// No two Rust functions of a body print as one name: an MSL name and a variant name
    /// (`rev3~1` prints as `rev3_v1`) may spell alike, and that is refused, not shadowed. Two names that differ
    /// only in letter case never do ([`Text::identifier`]).
    fn distinct(body: &piperine_ir::Body<'_>, names: &[String]) -> Result<(), TranspileError> {
        let mut seen = BTreeSet::new();
        for (k, name) in names.iter().enumerate() {
            if !seen.insert(name) {
                return Err(TranspileError::Unsupported {
                    form: format!("two functions that print as `{name}`"),
                    path: format!("body {} function {k}", body.name()),
                    origin: body.origin().clone(),
                });
            }
        }
        Ok(())
    }

    /// No two params, nodes or carriers of a body print as one Rust name: a hoisted name
    /// (`gate.x` prints as `gate_dx`) and an MSL name may spell alike, and that is refused as two
    /// function names that print alike are, not shadowed.
    fn distinct_names(body: &piperine_ir::Body<'_>) -> Result<(), TranspileError> {
        let names = body
            .params()
            .iter()
            .map(|p| (&p.name, &p.origin))
            .chain(body.nodes().iter().map(|n| (&n.name, &n.origin)))
            .chain(body.carriers().iter().map(|c| (&c.name, &c.origin)));
        let mut seen = BTreeSet::new();
        for (name, origin) in names {
            let printed = Text::identifier(name);
            if !seen.insert(printed.clone()) {
                return Err(TranspileError::Unsupported {
                    form: format!("two names that print as `{printed}`"),
                    path: format!("body {} {name}", body.name()),
                    origin: origin.clone(),
                });
            }
        }
        Ok(())
    }

    /// The site's name for a generated function, or an indexed name if it is absent.
    fn site(sites: &[piperine_ir::AnalogSite], k: u32) -> String {
        sites.get(k as usize).map_or_else(|| format!("site{k}"), |s| s.name.clone())
    }

    /// The expressions the running bodies evaluate themselves: their `analog` block, `where`
    /// checks, drives, event guards, crossings and the tolerances of a `cross`, reactions, the densities of their `noise`
    /// sources, and what each site of the `analog` block evaluates on its own (a derivative's state and `abstol`, a delay's
    /// input, time and maximum, a convolution's input, kernel and tolerances, a last-accepted input, the condition of a
    /// `limit`); the functions they call are reached from these.
    pub(crate) fn roots<'a>(ir: &Ir, bodies: impl IntoIterator<Item = piperine_ir::Body<'a>>) -> Vec<ExpressionId> {
        let mut exprs: Vec<ExpressionId> = Vec::new();
        for body in bodies {
            exprs.extend(Self::statement_expressions(ir, body.analog().unwrap_or(&[])));
            exprs.extend(body.params().iter().filter_map(|p| p.check));
            for d in body.drives() {
                exprs.extend([d.value].into_iter().chain(d.after));
            }
            for e in body.events() {
                exprs.extend(e.guard);
                match e.source {
                    EventSource::Cross { expression: x, ttol, etol } => exprs.extend([Some(x), ttol, etol].into_iter().flatten()),
                    EventSource::At(x) => exprs.push(x),
                    EventSource::Changed(_) | EventSource::ParamChanged(_) | EventSource::Settle | EventSource::ElementChanged { .. } => {}
                }
            }
            for r in body.reactions() {
                exprs.extend(Self::statement_expressions(ir, &r.statements));
            }
            exprs.extend(body.noise_sources().iter().map(|source| source.density));
            exprs.extend(body.history_sites().expressions());
            exprs.extend(body.limits().iter().chain(body.stimuli()).filter_map(|site| site.enabled));
            // the value of an operating-point variable the plan carries may call a function nothing else of the body calls
            let carried = piperine_plan::BodyPlan::carried_observables(body);
            if !carried.is_empty() {
                exprs.extend(Self::statement_expressions(ir, body.observation()));
            }
            exprs.extend(carried.into_iter().map(|k| body.observables()[k as usize].expression));
        }
        exprs
    }

    /// The IR functions the running bodies call, directly or through other functions, in arena
    /// order.
    fn reached(ir: &Ir, running: &[(piperine_ir::Body<'_>, &BodyPlan)], derived: &DerivePlan) -> Vec<FunctionId> {
        let mut exprs = Self::roots(ir, running.iter().map(|(b, _)| *b));
        exprs.extend(derived.functions().map(|b| b.expression));
        // the written blocks call the functions written for their partials
        for (body, _) in running {
            if let Some(piperine_ir::BodyPartials::Written { terms, explicit_node_values }) = body.partials() {
                for code in std::iter::once(terms).chain(explicit_node_values) {
                    exprs.extend(Self::statement_expressions(ir, &code.statements));
                    exprs.extend(code.partials.values().flatten().map(|(_, tangent)| *tangent));
                }
            }
        }
        let mut found = BTreeSet::new();
        // the `encode` and `decode` of a hand-written `Repr` are called by the type's own `Carried` impl (GN-05)
        for data in ir.types() {
            if let piperine_ir::ReprForm::HandWritten { encode, decode, .. } = data.repr {
                for function in [encode, decode] {
                    if found.insert(function.index()) {
                        exprs.push(ir.function(function).body());
                    }
                }
            }
        }
        while let Some(e) = exprs.pop() {
            match ir.expression(e) {
                Expression::Call { function, arguments: args } => {
                    if found.insert(function.index()) {
                        exprs.push(ir.function(*function).body());
                        // a function of the block that does not read the tangent calls the function itself (`analog/unread_parts.rs`)
                        if let Some(original) = ir.function(*function).tangent_of()
                            && found.insert(original.index())
                        {
                            exprs.push(ir.function(original).body());
                        }
                    }
                    exprs.extend(args);
                }
                Expression::FunctionRef(function) => {
                    if found.insert(function.index()) {
                        exprs.push(ir.function(*function).body());
                    }
                }
                // the instances of a nature's `resolve` a resolver calls, one per count of present drives
                Expression::Resolve { by_count, .. } => {
                    for function in by_count {
                        if found.insert(function.index()) {
                            exprs.push(ir.function(*function).body());
                        }
                    }
                }
                other => ExpressionPrinter::children(ir, other, &mut exprs),
            }
        }
        ir.functions().filter(|f| found.contains(&f.id().index())).map(|f| f.id()).collect()
    }

    /// The expressions the statements `stmts` hold directly.
    fn statement_expressions(ir: &Ir, stmts: &[StatementId]) -> Vec<ExpressionId> {
        stmts.iter().flat_map(|s| ir.statement(*s).operands()).collect()
    }

    /// The `use` lines of `uses`, one per module path, names sorted.
    fn imports(uses: &BTreeSet<&'static str>) -> Vec<String> {
        let mut by_module: Vec<(String, Vec<String>)> = Vec::new();
        for path in uses {
            let (module, name) = path.rsplit_once("::").unwrap_or(("", path));
            match by_module.iter_mut().find(|(m, _)| m == module) {
                Some((_, names)) => names.push(name.to_string()),
                None => by_module.push((module.to_string(), vec![name.to_string()])),
            }
        }
        by_module
            .into_iter()
            .map(|(module, names)| {
                if names.len() == 1 { format!("use {module}::{};", names[0]) } else { format!("use {module}::{{{}}};", names.join(", ")) }
            })
            .collect()
    }

    /// `DiodeIv` as `diode_iv`: a module name.
    pub(crate) fn snake(name: &str) -> String {
        let mut out = String::new();
        let mut previous_lower = false;
        for c in name.chars() {
            if c.is_ascii_uppercase() {
                if previous_lower {
                    out.push('_');
                }
                out.push(c.to_ascii_lowercase());
                previous_lower = false;
            } else {
                out.push(c);
                previous_lower = c.is_ascii_lowercase() || c.is_ascii_digit();
            }
        }
        out
    }

    /// `white_noise` as `WhiteNoise`: a type name; a name already in camel case is unchanged.
    pub(crate) fn camel(name: &str) -> String {
        let mut out = String::new();
        let mut upper = true;
        for c in name.chars() {
            if c == '_' {
                upper = true;
            } else if upper {
                out.push(c.to_ascii_uppercase());
                upper = false;
            } else {
                out.push(c);
            }
        }
        out
    }
}
