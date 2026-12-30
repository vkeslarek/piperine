//! The transpiler of a checked `Ir`: each body that runs is planned, and the design is compiled: key, look in the
//! cache, and on a miss derive the partials, print the design as Rust and build it (the ABI `rlib` once, then the
//! design's `cdylib`), load (design "Architecture Overview"). A design the cache holds is neither derived nor printed
//! (`design_digest.rs`). Nothing in `compile` runs during an analysis: a design is compiled once, before the first one.

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use piperine_ir::{Body, BodyId, Broken, CompileStack, Ir};
use piperine_plan::{BodyPlan, DerivePlan, FusionPlan, GradientReads};

use crate::abi_source::AbiSource;
use crate::cache::{Cache, CacheEntry, Key};
use crate::compiled::{Compiled, CompiledReport, Shapes};
use crate::compiled_text::CompiledText;
use crate::design_digest::DesignDigest;
use crate::error::TranspileError;
use crate::load::{ExternalLibraries, Loaded};
use crate::print::{LibraryPrinter, PrintOptions, PrintedDesign};
use crate::runtime::Runtime;
use crate::linker::Linker;
use crate::rustc::Rustc;
use crate::settings::Settings;
use crate::written_design::WrittenDesign;

/// What a compile that runs `rustc` is about to do, told while the caller waits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildStep {
    /// The cache does not hold the design: `rustc` is about to run. Told once, before it does.
    Started,
    /// Building the ABI and runtime libraries, which the cache keeps for every design after.
    Runtime,
    /// Building the design's library.
    Design,
}

/// The compiler of one build and who is told of its steps.
struct Compiler<'a> {
    rustc: &'a Rustc,
    building: &'a mut dyn FnMut(BuildStep),
}

/// A checked `Ir`, each body that runs planned.
#[derive(Debug)]
pub struct Transpiler {
    /// The design as given: what keys the cache and what the built design holds. No partial is written into it.
    given: Arc<Ir>,
    /// One plan per body of `given`, by body index; `None` for a body with nothing to run. Its reads and writes are the
    /// printed ones; its partials are every one the reads allow, which the written ones narrow.
    planned_bodies: Vec<Option<BodyPlan>>,
    /// The design with its partials written, its plans and its units: made when the design is printed, or asked for.
    written: OnceLock<WrittenDesign>,
    /// The params the design derives from others: computed once, read by the print, the load and the bind.
    pub(crate) derived: DerivePlan,
    /// The reads the design is differentiated against; empty for a run with no gradient.
    reads: GradientReads,
    /// How long planning the bodies took, carried into every `CompiledReport` this transpiler makes.
    planned: Duration,
    /// The design as printed by the first print that succeeded: the text `rustc` builds.
    printed: OnceLock<PrintedDesign>,
    /// How many times the design was printed (`Transpiler::prints`).
    prints: AtomicUsize,
    /// How many times the partials of the design were derived (`Transpiler::derivation_count`).
    derived_times: AtomicUsize,
    /// How the design is printed; a test sets another.
    options: PrintOptions,
}

impl Transpiler {
    /// Accepts an `Ir` whose `check()` is empty, by `Ir::check`; otherwise returns
    /// `Error::Rejected` with the entries. A body runs when it has an `analog` block, a node
    /// with an initial potential, a digital form, an operating-point variable (§21 rule 5: a body `let` of a body
    /// with none of the others is written by its own `operating_point` function) or a param with a `where`, which
    /// its device judges at every value the param takes, read by no other function or not (§23.1 rule 6); an external body is
    /// planned as its interface.
    pub fn new(ir: Arc<Ir>) -> Result<Transpiler, TranspileError> {
        Transpiler::differentiated(ir, GradientReads::default())
    }

    /// [`Transpiler::new`] for a run with gradients: the functions declare partials against `reads` too. With no read it is
    /// `new`, to the byte.
    pub fn differentiated(ir: Arc<Ir>, reads: GradientReads) -> Result<Transpiler, TranspileError> {
        CompileStack::run(|| Transpiler::planned(ir, reads))
    }

    /// [`Transpiler::differentiated`], on the stack of a compile.
    fn planned(ir: Arc<Ir>, reads: GradientReads) -> Result<Transpiler, TranspileError> {
        let entries = ir.check();
        if !entries.is_empty() {
            return Err(TranspileError::Rejected(entries));
        }
        let planning = Instant::now();
        let planned_bodies = ir.bodies().map(|body| Transpiler::plan_of(body, &reads)).collect::<Result<Vec<Option<BodyPlan>>, TranspileError>>()?;
        let derived = DerivePlan::of(&ir);
        Ok(Transpiler {
            given: ir,
            planned_bodies,
            written: OnceLock::new(),
            derived,
            reads,
            planned: planning.elapsed(),
            printed: OnceLock::new(),
            prints: AtomicUsize::new(0),
            derived_times: AtomicUsize::new(0),
            options: PrintOptions::default(),
        })
    }

    /// The design with its partials written, its plans and its units, derived at the first call.
    fn written(&self) -> &WrittenDesign {
        self.written.get_or_init(|| {
            self.derived_times.fetch_add(1, Ordering::Relaxed);
            CompileStack::run(|| WrittenDesign::of(&self.given, &self.planned_bodies, &self.reads, self.options))
        })
    }

    /// The plan of `body`: the interface of an external body (its code is the library it links), the full plan of a
    /// body that runs, differentiated against what `reads` has of it, none for any other.
    fn plan_of(body: Body<'_>, reads: &GradientReads) -> Result<Option<BodyPlan>, TranspileError> {
        let observed = !BodyPlan::carried_observables(body).is_empty();
        let checked = body.params().iter().any(|param| param.check.is_some());
        let runs = body.analog().is_some() || body.nodes().iter().any(|n| n.initial_value.is_some()) || Transpiler::has_digital_form(body) || observed || checked;
        let planned = match body.external() {
            Some(_) => BodyPlan::interface(body),
            None if runs => BodyPlan::differentiated(body, &reads.body(body.id())),
            None => return Ok(None),
        };
        planned.map(Some).map_err(|refused| {
            if refused.is_without_gradient() {
                return TranspileError::WithoutGradient { refused, origin: body.origin().clone() };
            }
            TranspileError::Rejected(vec![Broken { item: format!("body {}", body.name()), origin: body.origin().clone(), what: refused.to_string() }])
        })
    }

    /// Whether `body` holds a digital form: a carrier, a drive, an event, a reaction or a record
    /// stream. A body with reactions and no carrier (a monitor that only emits) is one.
    fn has_digital_form(body: Body<'_>) -> bool {
        !(body.carriers().is_empty()
            && body.drives().is_empty()
            && body.events().is_empty()
            && body.reactions().is_empty()
            && body.streams().is_empty())
    }

    /// The design's fusion plan: the domains whose units the library holds, after the bodies' own modules, and where
    /// every other instance stands.
    pub fn fusion(&self) -> &FusionPlan {
        &self.written().units.plan
    }

    /// The design this transpiler prints, its partials written.
    pub fn ir(&self) -> &Ir {
        &self.written().ir
    }

    /// The design as it was given, before any partial is written: what a host that reads the design and not its code
    /// asks for, at no cost.
    pub fn given_ir(&self) -> &Ir {
        &self.given
    }

    /// The plan of `body` before its partials are written: its functions, their reads and writes are the printed
    /// ones. `None` for a body with nothing to run, or an id out of range.
    pub fn given_plan(&self, body: BodyId) -> Option<&BodyPlan> {
        self.planned_bodies.get(body.index()).and_then(Option::as_ref)
    }

    /// The params the design derives from others, computed once when the transpiler was made.
    pub fn derive_plan(&self) -> &DerivePlan {
        &self.derived
    }

    /// The reads the design is differentiated against; empty for a run with no gradient.
    pub fn gradient_reads(&self) -> &GradientReads {
        &self.reads
    }

    /// The plan of every body as printed, by body index; `None` for a body with nothing to run.
    pub fn plans(&self) -> &[Option<BodyPlan>] {
        &self.written().plans
    }

    /// The plan of `body` as printed; `None` for a body with nothing to run, or an id out of range.
    pub fn plan(&self, body: BodyId) -> Option<&BodyPlan> {
        self.plans().get(body.index()).and_then(Option::as_ref)
    }

    /// The design as one Rust source text (`design.rs`); a form with no lowering is
    /// `Error::Unsupported` and gives no text. The same `Ir` always gives the same bytes.
    pub fn source(&self) -> Result<String, TranspileError> {
        self.printed().map(|printed| printed.source)
    }

    /// The design as its Rust source and the table file the source brings in (`tables.bin`); the same `Ir` always
    /// gives the same bytes of both. The design is printed once: a later call, and the compile, take the text the first
    /// one printed.
    pub fn printed(&self) -> Result<PrintedDesign, TranspileError> {
        if let Some(printed) = self.printed.get() {
            return Ok(printed.clone());
        }
        let written = self.written();
        if let Some(refused) = &written.refused {
            return Err(refused.clone());
        }
        self.prints.fetch_add(1, Ordering::Relaxed);
        let printed = CompileStack::run(|| LibraryPrinter::printed_with(&written.ir, &written.plans, Some(&written.units), &self.derived, self.options))?;
        Ok(self.printed.get_or_init(|| printed).clone())
    }

    /// This transpiler with a `terms` block over `bound` statements printed in runs of `bound`: what a test compares a
    /// split body with its unsplit print by. A design is printed at `BlockChunks::BOUND`.
    pub fn with_block_bound(self, bound: usize) -> Transpiler {
        Transpiler { options: PrintOptions { block_bound: bound, ..self.options }, printed: OnceLock::new(), ..self }
    }

    /// This transpiler with the partials of `terms` and `signals` taken from dual numbers: the oracle a test compares
    /// the written partials with.
    pub fn with_dual_partials(self) -> Transpiler {
        Transpiler { options: PrintOptions { dual_partials: true, ..self.options }, written: OnceLock::new(), printed: OnceLock::new(), ..self }
    }

    /// How many times this transpiler has printed the design: one after the first [`Transpiler::source`],
    /// [`Transpiler::printed`] or compile, whatever follows.
    pub fn prints(&self) -> usize {
        self.prints.load(Ordering::Relaxed)
    }

    /// How many times this transpiler has derived the partials of the design: none while every compile finds the design
    /// in the cache.
    pub fn derivation_count(&self) -> usize {
        self.derived_times.load(Ordering::Relaxed)
    }

    /// Compiles the design with the compiler `settings` names, through the cache at
    /// `settings.cache`, and loads it. The library each external module links is opened once per path, through a copy
    /// under the cache, and each external body binds its device type after its descriptor is held to its interface.
    ///
    /// A design the digest's key does not find is printed and looked up again by everything `rustc` would receive
    /// ([`Transpiler::text_key`]): designs that differ only in what the compiler does not make code or tables of, such as
    /// the value of a param, a comment, or the name of the top and of its file when neither declares a body that runs, are
    /// one library, and the digest's key is pointed at it. The library is bound against the design in hand, so no value of
    /// the design it was built from is in it; the generated source kept beside it has the comments of that design.
    ///
    /// The cache key is the SHA-256 of the design's digest (its IR, the reads of a gradient request, how it is printed
    /// and the version of the code that prints it), the runtime source, the embedded ABI sources, the output of
    /// `rustc -vV` and the flags. A hit by this key derives no partial, prints nothing and invokes the compiler zero times. A
    /// cached library whose bytes fail the manifest hash is removed and rebuilt once; a second failure is the load
    /// error. A compiler error is `Error::CompileFailed` with the compiler's standard error, and the generated source
    /// stays on disk where the error names it.
    pub fn compile(&self, settings: &Settings) -> Result<Compiled, TranspileError> {
        self.compile_announced(settings, &mut |_| {})
    }

    /// [`Transpiler::compile`], calling `building` once, before the compiler builds anything,
    /// when the cache does not hold the design: a host announces a compile while it runs.
    pub fn compile_announced(&self, settings: &Settings, building: &mut dyn FnMut(BuildStep)) -> Result<Compiled, TranspileError> {
        let started = Instant::now();
        let mut report = CompiledReport { plan: self.planned, ..CompiledReport::default() };
        // the libraries external modules link are opened first: a missing or unopenable one stops the compile before
        // the compiler runs
        let at = Instant::now();
        let cache = Cache::bounded(&settings.cache, settings.limit)?;
        let external_libraries = ExternalLibraries::open(&self.given, &cache)?;
        report.load += at.elapsed();

        let rustc = Rustc::locate(settings)?;
        let runtime = Runtime::files();
        let digest = CompileStack::run(|| DesignDigest::of(DesignDigest::VERSION, &self.given, &self.reads, self.options))?;
        let (key, abi_key) = Self::cache_keys_linked(&digest, &runtime, rustc.version_text(), rustc.linker(), AbiSource::FILES);

        // RS-04 AC 5: an entry that is incomplete or fails to open is not what it recorded; it
        // is removed and rebuilt. Only what was there at this look is removed: an entry is placed
        // complete in one rename, so a build that found nothing must not delete the entry a
        // concurrent build of the same design has placed since (RS-04 AC 4).
        let present = cache.rust_directory().join(key.as_str()).exists();
        let hit = cache.found(&key).and_then(|entry| Self::opened(entry, &mut report));
        let shapes;
        let (entry, loaded) = match hit {
            Some((entry, loaded, left)) => {
                report.cache_hit = true;
                report.warnings = entry.warnings();
                shapes = Shapes::found(&self.given, &self.planned_bodies, &left)?;
                (entry, loaded)
            }
            None => {
                let printing = Instant::now();
                let printed = self.printed()?;
                report.transpile = printing.elapsed();
                let text_key = self.text_key(&printed, &runtime, &rustc)?;
                let same_text = cache.found(&text_key);
                let stale = same_text.as_ref().map(|entry| entry.directory().to_path_buf());
                match same_text.and_then(|entry| Self::opened(entry, &mut report)) {
                    Some((entry, loaded, _)) => {
                        report.cache_hit = true;
                        report.warnings = entry.warnings();
                        cache.point(&key, &entry)?;
                        shapes = Shapes::built(&self.written().plans, &self.written().units);
                        (entry, loaded)
                    }
                    None => {
                        // an entry that is there and does not open is not what it recorded: it goes before the build
                        if let Some(name) = stale.as_deref().and_then(Path::file_name).and_then(|name| name.to_str()) {
                            cache.remove_named(name)?;
                        }
                        if present {
                            cache.remove(&key)?;
                        }
                        building(BuildStep::Started);
                        let compiler = &mut Compiler { rustc: &rustc, building };
                        let (found, built_shapes) = self.built_anew(&cache, (&key, &abi_key), compiler, &printed, runtime, &mut report)?;
                        cache.point(&text_key, &found.0)?;
                        shapes = built_shapes;
                        found
                    }
                }
            }
        };
        report.rustc_invocations = rustc.invocations();
        report.build = started.elapsed().saturating_sub(report.transpile + report.load);
        let built = !report.cache_hit;
        let own_linker = rustc.linker().own_reason().filter(|_| built);
        let bound = Compiled::bind(self.given.clone(), (&self.planned_bodies, &shapes, &self.derived, external_libraries), entry, loaded, report);
        // a library whose shapes are not its plans' is a transpiler defect, which only a build compares: it must not stay
        // for a later run to take as it is
        if built && bound.is_err() {
            cache.remove(&key)?;
        }
        bound.map(|compiled| compiled.linked_by(own_linker))
    }

    /// [`Transpiler::cache_keys_linked`] for a design the system's linker links.
    pub fn cache_keys(digest: &DesignDigest, runtime: &[(&str, &str)], version_text: &str, abi_files: &[(&str, &str)]) -> (Key, Key) {
        Self::cache_keys_linked(digest, runtime, version_text, &Linker::Cc, abi_files)
    }

    /// The cache keys of a design: its own, then the ABI library's. A design's key is the SHA-256 of
    /// its `digest`, the `runtime` files, the compiler's `version_text`, the flags with the `linker`'s name and
    /// the `abi_files` (the name and text of each file of the ABI crate); the library's own key leaves out the first
    /// two. The ABI
    /// contract is edited in place and stays major 1, so its text is in the key: an entry built against an earlier
    /// contract is never found by the current key.
    pub fn cache_keys_linked(digest: &DesignDigest, runtime: &[(&str, &str)], version_text: &str, linker: &Linker, abi_files: &[(&str, &str)]) -> (Key, Key) {
        let flags = linker.key_flags(Rustc::FLAGS);
        let mut abi_parts: Vec<&[u8]> = vec![version_text.as_bytes(), flags.as_bytes()];
        for (name, text) in abi_files {
            abi_parts.push(name.as_bytes());
            abi_parts.push(text.as_bytes());
        }
        let mut parts: Vec<&[u8]> = vec![digest.bytes()];
        for (name, text) in runtime {
            parts.push(name.as_bytes());
            parts.push(text.as_bytes());
        }
        parts.extend(abi_parts.iter().copied());
        (Key::of(&parts), Key::of(&abi_parts))
    }

    /// The cache key of the runtime's `rlib`: the SHA-256 of the `runtime` files (a design's tuples among them), the
    /// compiler's `version_text`, the flags with the `linker`'s name and the `abi_files` it links.
    fn runtime_key(runtime: &[(&str, &str)], version_text: &str, linker: &Linker, abi_files: &[(&str, &str)]) -> Key {
        let flags = linker.key_flags(Rustc::FLAGS);
        let mut parts: Vec<&[u8]> = vec![version_text.as_bytes(), flags.as_bytes()];
        parts.extend(abi_files.iter().chain(runtime).flat_map(|(name, text)| [name.as_bytes(), text.as_bytes()]));
        Key::of(&parts)
    }

    /// The library of `entry`, opened, and the members its fused units leave out; `None` for an entry that does not open.
    fn opened(entry: CacheEntry, report: &mut CompiledReport) -> Option<(CacheEntry, Loaded, Vec<(u32, String)>)> {
        let at = Instant::now();
        let opened = Loaded::open(&entry);
        report.load += at.elapsed();
        let left = entry.left_members()?;
        opened.ok().map(|loaded| (entry, loaded, left))
    }

    /// The key of everything `rustc` makes a library of for this design: each printed file as the compiler reads it
    /// ([`CompiledText`]) and the table file, the members the fused units leave out (kept beside the library), the
    /// runtime, the ABI, the compiler and its flags.
    fn text_key(&self, printed: &PrintedDesign, runtime: &[(&str, &str)], rustc: &Rustc) -> Result<Key, TranspileError> {
        let left: Vec<(u32, &str)> = self.written().units.left.iter().map(|(member, form)| (member.0, form.as_str())).collect();
        let left = serde_json::to_string(&left).map_err(|error| TranspileError::Digest(error.to_string()))?;
        let (version_text, flags) = (rustc.version_text(), rustc.linker().key_flags(Rustc::FLAGS));
        let (source, tuples) = (CompiledText::of(&printed.source), CompiledText::of(&printed.tuples));
        let mut parts: Vec<&[u8]> = vec![b"code", source.as_bytes(), tuples.as_bytes(), &printed.tables, left.as_bytes(), version_text.as_bytes(), flags.as_bytes()];
        parts.extend(runtime.iter().chain(AbiSource::FILES).flat_map(|(name, text)| [name.as_bytes(), text.as_bytes()]));
        Ok(Key::of(&parts))
    }

    /// Builds the printed design, for a design the cache holds no usable library of; gives the entry, the opened library and
    /// the shapes of what was built.
    fn built_anew(&self, cache: &Cache, keys: (&Key, &Key), compiler: &mut Compiler<'_>, printed: &PrintedDesign, runtime: Vec<(&str, &str)>, report: &mut CompiledReport) -> Result<((CacheEntry, Loaded), Shapes<'_>), TranspileError> {
        // the tuples of one design are part of its runtime (orphan rule); the key holds them through the digest
        let mut runtime: Vec<(&str, &str)> = runtime;
        if !printed.tuples.is_empty() {
            runtime.push((Runtime::TUPLES, printed.tuples.as_str()));
        }
        let found = self.build_and_open(cache, keys, compiler, printed, &runtime, report)?;
        Ok((found, Shapes::built(&self.written().plans, &self.written().units)))
    }

    /// Builds the ABI and design through the cache, opens the library, and records build and load costs.
    fn build_and_open(
        &self,
        cache: &Cache,
        (key, abi_key): (&Key, &Key),
        compiler: &mut Compiler<'_>,
        printed: &PrintedDesign,
        runtime: &[(&str, &str)],
        report: &mut CompiledReport,
    ) -> Result<(CacheEntry, Loaded), TranspileError> {
        let at = Instant::now();
        let Compiler { rustc, building } = compiler;
        let abi = cache.abi(abi_key, |staging| {
            building(BuildStep::Runtime);
            let src = staging.join("src");
            AbiSource::write_to(&src)?;
            rustc.rlib(&src.join("lib.rs"), &staging.join("libpiperine_abi.rlib")).map(|_| ())
        })?;
        let runtime_key = Self::runtime_key(runtime, rustc.version_text(), rustc.linker(), AbiSource::FILES);
        let runtime_library = cache.runtime(&runtime_key, |staging| {
            building(BuildStep::Runtime);
            let src = staging.join("src");
            Runtime::write_crate(&src, &printed.tuples)
                .map_err(|e| TranspileError::Cache { directory: src.clone(), cause: e.to_string() })?;
            rustc.runtime_rlib(&src.join(Runtime::CRATE_ROOT), abi.path(), &staging.join("libpiperine_runtime.rlib")).map(|_| ())
        })?;
        building(BuildStep::Design);
        let mut warnings = String::new();
        let entry = cache.build(key, rustc.version_text(), Rustc::FLAGS, |staging| {
            let entry = CacheEntry::at(staging);
            Self::write(&entry.source(), &printed.source)?;
            std::fs::write(entry.tables(), &printed.tables)
                .map_err(|e| TranspileError::Cache { directory: staging.to_path_buf(), cause: e.to_string() })?;
            entry.write_left_members(&self.written().units.left)?;
            for (path, text) in runtime {
                let file = staging.join(path);
                if let Some(dir) = file.parent() {
                    std::fs::create_dir_all(dir)
                        .map_err(|e| TranspileError::Cache { directory: dir.to_path_buf(), cause: e.to_string() })?;
                }
                Self::write(&file, text)?;
            }
            warnings = rustc.design_cdylib(&entry.source(), abi.path(), runtime_library.path(), &entry.library())?;
            Self::write(&entry.warnings_path(), &warnings)
        })?;
        report.compile += at.elapsed();
        report.warnings = warnings;
        let at = Instant::now();
        let loaded = Loaded::open(&entry)?;
        report.load += at.elapsed();
        Ok((entry, loaded))
    }

    /// Writes generated source to the cache, naming its directory on failure.
    fn write(path: &Path, text: &str) -> Result<(), TranspileError> {
        std::fs::write(path, text)
            .map_err(|e| TranspileError::Cache { directory: path.parent().unwrap_or(path).to_path_buf(), cause: e.to_string() })
    }
}
