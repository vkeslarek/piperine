//! The transpiler of a checked `Ir`: each body that runs is planned, and the design is printed as Rust and
//! compiled: print, key, look in the cache, build on a miss (the ABI `rlib` once, then the design's `cdylib`),
//! load (design "Architecture Overview"). Nothing in `compile` runs during an analysis: a
//! design is compiled once, before the first one.

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use piperine_ir::{Body, BodyId, Broken, Expression, Ir, ValueType};
use piperine_plan::{BodyPlan, FusionPlan};

use crate::abi_source::AbiSource;
use crate::cache::{Cache, CacheEntry, Key};
use crate::compiled::{Compiled, CompiledReport};
use crate::error::TranspileError;
use crate::load::Loaded;
use crate::print::fused::FusedUnits;
use crate::print::{self, LibraryPrinter};
use crate::runtime::{Runtime, RuntimeForms};
use crate::rustc::Rustc;
use crate::settings::Settings;

/// A checked `Ir`, each body that runs planned.
#[derive(Debug)]
pub struct Transpiler {
    pub(crate) ir: Arc<Ir>,
    /// One plan per body, by body index; `None` for a body with nothing to run.
    pub(crate) plans: Vec<Option<BodyPlan>>,
    /// The design's fused units and the fusion plan they were printed from.
    pub(crate) units: FusedUnits,
}

impl Transpiler {
    /// Accepts an `Ir` whose `check()` is empty, by `Ir::check`; otherwise returns
    /// `Error::Rejected` with the entries. A body runs when it has an `analog` block, a node
    /// with an initial potential, a digital form or an operating-point variable (§21 rule 5: a body `let` of a body
    /// with none of the others is written by its own `operating_point` function).
    pub fn new(ir: Arc<Ir>) -> Result<Transpiler, TranspileError> {
        let entries = ir.check();
        if !entries.is_empty() {
            return Err(TranspileError::Rejected(entries));
        }
        let mut plans = Vec::new();
        for body in ir.bodies() {
            let observed = !BodyPlan::carried_observables(body).is_empty();
            let runs = body.analog().is_some() || body.nodes().iter().any(|n| n.initial_value.is_some()) || Transpiler::has_digital_form(body) || observed;
            if !runs {
                plans.push(None);
                continue;
            }
            let plan = BodyPlan::build(body).map_err(|refused| {
                TranspileError::Rejected(vec![Broken { item: format!("body {}", body.name()), origin: body.origin().clone(), what: refused.to_string() }])
            })?;
            plans.push(Some(plan));
        }
        let units = FusedUnits::of(&ir, &plans);
        Ok(Transpiler { ir, plans, units })
    }

    /// The design's fusion plan: the domains whose units the library holds, after the bodies' own modules, and where
    /// every other instance stands.
    pub fn fusion(&self) -> &FusionPlan {
        &self.units.plan
    }

    /// The design this transpiler prints.
    pub fn ir(&self) -> &Ir {
        &self.ir
    }

    /// The plan of every body, by body index; `None` for a body with nothing to run.
    pub fn plans(&self) -> &[Option<BodyPlan>] {
        &self.plans
    }

    /// The plan of `body`; `None` for a body with nothing to run, or an id out of range.
    pub fn plan(&self, body: BodyId) -> Option<&BodyPlan> {
        self.plans.get(body.index()).and_then(Option::as_ref)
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

    /// Whether the design holds a digital form in any body, so its runtime is the three files
    /// of `runtime` and not `real.rs` alone.
    pub fn digital(&self) -> bool {
        self.ir.bodies().any(Transpiler::has_digital_form)
    }

    /// Whether the design holds a loop or a recursive function, whose printed forms count with
    /// `runtime::Trips` and `runtime::ControlDepth` (`runtime/control.rs`): its runtime is the files of `runtime` and not
    /// `real.rs` alone.
    pub fn loops(&self) -> bool {
        self.ir.expressions().any(|e| matches!(e, Expression::Loop { .. } | Expression::While { .. } | Expression::ForRange { .. }))
            || self.ir.functions().any(|f| print::ExpressionPrinter::is_recursive(&self.ir, f.id()))
    }

    /// Whether a param of the design holds a type the pin carries beyond `f64` and `bool`: an
    /// integer, an enum or an `Option`. Its generated reads spell `runtime::UnsignedInteger` and
    /// `runtime::Carried`, so its runtime is the files of `runtime` and not `real.rs` alone.
    pub fn carried_params(&self) -> bool {
        self.ir.bodies().any(|body| body.params().iter().any(|param| !matches!(param.value_type, ValueType::F64 | ValueType::Bool)))
    }

    /// Whether the design holds an integer value: a constant, a cast or an operation of `runtime::UnsignedInteger` or `runtime::Integer`, which
    /// an analog term spells too (`k as f64` of a loop variable), so its runtime is the files of `runtime` and not
    /// `real.rs` alone.
    pub fn integers(&self) -> bool {
        self.ir.expression_types().any(|ty| matches!(ty, ValueType::Integer(_) | ValueType::UnsignedInteger(_)))
    }

    /// Whether the design reads a session parameter, writes a trace or writes an operating-point variable that is no
    /// `f64`: a trace's record and such a variable are written by `runtime::Carried`, and a session parameter's pin holds
    /// an `Option<f64>` the design reads as one, so its runtime is the files of `runtime` and not `real.rs` alone.
    pub fn carried_sites(&self) -> bool {
        let carried_variable = |body: Body<'_>| {
            BodyPlan::carried_observables(body).into_iter().any(|k| *self.ir.expression_type(body.observables()[k as usize].expression) != ValueType::F64)
        };
        self.ir.bodies().any(|body| !body.session_parameters().is_empty() || !body.traces().is_empty() || carried_variable(body))
    }

    /// Whether the design unwraps an `Option` (`unwrap`, `expect`): the printed `runtime::Unwrap` and the panic it raises live
    /// in the files of `runtime`, whatever else the design holds, so a design with no digital form still gets them.
    pub fn has_unwrap(&self) -> bool {
        self.ir.expressions().any(|e| matches!(e, Expression::Unwrap { .. }))
    }

    /// Whether the design derives a param from another: its derive functions read pins through `runtime::Carried`.
    pub fn derives(&self) -> bool {
        !piperine_plan::DerivePlan::of(&self.ir).bindings().is_empty()
    }

    /// Whether the design uses a number width (`f32`, `f16`, `f128`, an integer wider than 64 bits), whose
    /// generated code compiles the embedded numeric library (`runtime/numbers/*.rs`) and `runtime/widths.rs`: `f32` computes
    /// as Rust's own `f32`, but its pin bytes (`Carried`) and its `as` (`Convert`) live in that runtime.
    pub fn number_widths(&self) -> bool {
        crate::print::expression::widths::NumberTypes::used_by(&self.ir)
    }

    /// Whether the design holds a `table_model`, whose generated code builds an `runtime::TableModel`.
    pub fn tables(&self) -> bool {
        self.ir.expressions().any(|e| matches!(e, Expression::Table { .. } | Expression::TableSlope { .. } | Expression::TableDerivative { .. }))
    }

    /// The design as one Rust source text (`design.rs`); a form with no lowering is
    /// `Error::Unsupported` and gives no text. The same `Ir` always gives the same bytes.
    pub fn source(&self) -> Result<String, TranspileError> {
        LibraryPrinter::design(&self.ir, &self.plans, Some(&self.units))
    }

    /// Compiles the design with the compiler `settings` names, through the cache at
    /// `settings.cache`, and loads it.
    ///
    /// The cache key is the SHA-256 of the generated source, the runtime source, the embedded
    /// ABI sources, the output of `rustc -vV` and the flags. A hit invokes the compiler
    /// zero times. A cached library whose bytes fail the manifest hash is removed and rebuilt
    /// once; a second failure is the load error. A compiler error is `Error::CompileFailed`
    /// with the compiler's standard error, and the generated source stays on disk where the
    /// error names it.
    pub fn compile(&self, settings: &Settings) -> Result<Compiled, TranspileError> {
        self.compile_announced(settings, &mut || {})
    }

    /// [`Transpiler::compile`], calling `building` once, before the compiler builds anything,
    /// when the cache does not hold the design: a host announces a compile while it runs.
    pub fn compile_announced(&self, settings: &Settings, building: &mut dyn FnMut()) -> Result<Compiled, TranspileError> {
        let started = Instant::now();
        let source = self.source()?;
        let mut report = CompiledReport { transpile: started.elapsed(), ..CompiledReport::default() };

        let rustc = Rustc::locate(settings)?;
        let cache = Cache::at(&settings.cache)?;
        let numbers = self.number_widths();
        let runtime = Runtime::files_for(RuntimeForms { digital: numbers || self.digital() || self.loops() || self.integers() || self.carried_params() || self.carried_sites() || self.tables() || self.derives() || self.has_unwrap(), numbers, fused: self.units.any() });
        let (key, abi_key) = Self::cache_keys(&source, &runtime, rustc.version_text(), AbiSource::FILES);

        // RS-04 AC 5: an entry that is incomplete or fails to open is not what it recorded; it
        // is removed and rebuilt. Only what was there at this look is removed: an entry is placed
        // complete in one rename, so a build that found nothing must not delete the entry a
        // concurrent build of the same design has placed since (RS-04 AC 4).
        let present = cache.rust_directory().join(key.as_str()).exists();
        let hit = cache.entry(&key).and_then(|entry| {
            let at = Instant::now();
            let opened = Loaded::open(&entry);
            report.load += at.elapsed();
            opened.ok().map(|loaded| (entry, loaded))
        });
        let (entry, loaded) = match hit {
            Some(found) => {
                report.cache_hit = true;
                report.warnings = found.0.warnings();
                found
            }
            None => {
                if present {
                    cache.remove(&key)?;
                }
                building();
                self.build_and_open(&cache, &key, &abi_key, &rustc, &source, &runtime, &mut report)?
            }
        };
        report.rustc_invocations = rustc.invocations();
        Compiled::bind(self.ir.clone(), (&self.plans, &self.units), entry, loaded, report)
    }

    /// The cache keys of a design: its own, then the ABI library's. A design's key is the SHA-256 of
    /// the generated `source`, the `runtime` files, the compiler's `version_text`, the flags and the `abi_files`
    /// (the name and text of each file of the ABI crate); the library's own key leaves out the first two. The ABI
    /// contract is edited in place and stays major 1, so its text is in the key: an entry built against an earlier
    /// contract is never found by the current key.
    pub fn cache_keys(source: &str, runtime: &[(&str, &str)], version_text: &str, abi_files: &[(&str, &str)]) -> (Key, Key) {
        let flags = Rustc::FLAGS.join(" ");
        let mut abi_parts: Vec<&[u8]> = vec![version_text.as_bytes(), flags.as_bytes()];
        for (name, text) in abi_files {
            abi_parts.push(name.as_bytes());
            abi_parts.push(text.as_bytes());
        }
        let mut parts: Vec<&[u8]> = vec![source.as_bytes()];
        parts.extend(runtime.iter().map(|(_, text)| text.as_bytes()));
        parts.extend(abi_parts.iter().copied());
        (Key::of(&parts), Key::of(&abi_parts))
    }

    /// Builds the ABI and design through the cache, opens the library, and records build and load costs.
    fn build_and_open(
        &self,
        cache: &Cache,
        key: &Key,
        abi_key: &Key,
        rustc: &Rustc,
        source: &str,
        runtime: &[(&str, &str)],
        report: &mut CompiledReport,
    ) -> Result<(CacheEntry, Loaded), TranspileError> {
        let at = Instant::now();
        let abi = cache.abi(abi_key, |staging| {
            let src = staging.join("src");
            AbiSource::write_to(&src)?;
            rustc.rlib(&src.join("lib.rs"), &staging.join("libpiperine_abi.rlib")).map(|_| ())
        })?;
        let mut warnings = String::new();
        let entry = cache.build(key, rustc.version_text(), Rustc::FLAGS, |staging| {
            let entry = CacheEntry::at(staging);
            Self::write(&entry.source(), source)?;
            for (path, text) in runtime {
                let file = staging.join(path);
                if let Some(dir) = file.parent() {
                    std::fs::create_dir_all(dir)
                        .map_err(|e| TranspileError::Cache { directory: dir.to_path_buf(), cause: e.to_string() })?;
                }
                Self::write(&file, text)?;
            }
            warnings = rustc.cdylib(&entry.source(), &abi, &entry.library())?;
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
