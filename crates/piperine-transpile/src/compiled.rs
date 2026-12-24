//! A design built and loaded (design "Transpiler and Compiled"): the library the solver binds
//! its modules from, the source kept beside it, and what the build cost.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use piperine_abi::raw::RawDeviceType;
use piperine_ir::{Body, BodyId, ExternalAbi, Ir};
use piperine_plan::{BodyPlan, DerivePlan, FusedUnitPlan, FusionMode, FusionPlan, Modules, PlacedModule, PlanNetlist};
use piperine_solver::device_authoring::{AnalogError, SolverDomain};
use piperine_solver::prelude::CircuitInstance;

use crate::cache::CacheEntry;
use crate::error::TranspileError;
use crate::descriptor_check::{DescriptorCheck, ExternalStructure};
use crate::load::{ExternalLibraries, ExternalLibrary, Loaded};
use crate::print::fused::{FusedUnitPrinter, FusedUnits};
use crate::shape_check::ShapeCheck;

/// What one `Transpiler::compile` cost.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CompiledReport {
    /// Planning each body that runs (`Transpiler::new`), before the compile.
    pub plan: Duration,
    /// Printing the IR as Rust.
    pub transpile: Duration,
    /// Everything between the print and the library: locating the compiler, the cache keys, the look in the
    /// cache and the build (running `rustc` is `compile`, within it).
    pub build: Duration,
    /// Binding each running body to its module and checking its shape against the plan (`Compiled::bind`).
    pub shape: Duration,
    /// Running `rustc` (the ABI `rlib` when it was missing, and the design's `cdylib`); zero on
    /// a cache hit.
    pub compile: Duration,
    /// Checking and opening the library.
    pub load: Duration,
    /// Builds `rustc` ran for this compile: 0 on a cache hit.
    pub rustc_invocations: u32,
    /// Whether the entry was already in the cache and loaded as it was.
    pub cache_hit: bool,
    /// The compiler's standard error for the design's build: its warnings. On a cache hit, the
    /// warnings of the build that made the entry, kept beside the library.
    pub warnings: String,
}

/// A design compiled, cached and loaded. It is `Send + Sync`, by its fields alone: it is never written after `bind`, and what
/// it holds of its library is shared references to what any thread may read (ABI §12.4) and the derive function, pure
/// code. So several threads may each build a circuit of one compiled design, on instances of their own (ABI §12.2,
/// §12.6).
#[derive(Debug)]
pub struct Compiled {
    pub(crate) ir: Arc<Ir>,
    pub(crate) entry: CacheEntry,
    pub(crate) loaded: Loaded,
    pub(crate) report: CompiledReport,
    /// One module per body, by body index; `None` for a body with nothing to run.
    modules: Vec<Option<&'static RawDeviceType>>,
    /// The modules of each fused unit, `Full` then `Tracked`, by domain of the design's fusion plan.
    units: Vec<[&'static RawDeviceType; 2]>,
    /// The fusion plan the units were printed from.
    fusion: FusionPlan,
    /// The plan of each fused unit, by domain.
    unit_plans: Vec<FusedUnitPlan>,
    /// The params the design derives from others: the transpiler's plan, which the host's param table reads.
    derived: DerivePlan,
    /// The libraries the external modules link, each opened once.
    external_libraries: ExternalLibraries,
    /// The params of the external bodies their descriptors mark `STRUCTURAL`.
    external_structure: ExternalStructure,
}

impl Compiled {
    /// Binds each running body of `ir` (one with a plan) to the module of the library that
    /// carries its name, and each fused unit to the module named `fused:<domain>`, after checking that module's default
    /// shape against the plan's shape entry by entry: a mismatch is a transpiler defect, named here instead of
    /// simulated wrongly. An external body binds the device type of the library it links, from `external_libraries`, once its
    /// descriptor matches the body's interface (`E0373` otherwise). `derived` is the transpiler's derive plan, kept for
    /// the host.
    pub(crate) fn bind(
        ir: Arc<Ir>,
        (plans, fused, derived, external_libraries): (&[Option<BodyPlan>], &FusedUnits, &DerivePlan, ExternalLibraries),
        entry: CacheEntry,
        loaded: Loaded,
        mut report: CompiledReport,
    ) -> Result<Compiled, TranspileError> {
        let bound = std::time::Instant::now();
        let mut modules = Vec::new();
        let mut external_structure = ExternalStructure::default();
        for body in ir.bodies() {
            let Some(plan) = plans.get(body.id().index()).and_then(Option::as_ref) else {
                modules.push(None);
                continue;
            };
            modules.push(Some(match body.external() {
                Some(_) => {
                    let device_type = Self::external_module(body, plan, &external_libraries)?;
                    external_structure.record(body.id(), DescriptorCheck::structural_params(plan, device_type.default_shape()));
                    device_type
                }
                None => Self::printed_module(body, plan, &loaded)?,
            }));
        }
        let units = Self::units(&loaded, fused)?;
        if !derived.is_empty() && !loaded.derives() {
            return Err(TranspileError::Load {
                file: loaded.file().to_path_buf(),
                cause: format!("has no symbol `{}` and the design derives params from others", crate::print::derive::SYMBOL),
            });
        }
        report.shape = bound.elapsed();
        Ok(Compiled {
            ir,
            entry,
            loaded,
            report,
            modules,
            units,
            fusion: fused.plan.clone(),
            unit_plans: fused.shapes.clone(),
            derived: derived.clone(),
            external_libraries,
            external_structure,
        })
    }

    /// The module of the design's library named for `body`, its default shape checked against `plan` entry by entry.
    fn printed_module(body: Body<'_>, plan: &BodyPlan, loaded: &Loaded) -> Result<&'static RawDeviceType, TranspileError> {
        let mismatch = |entry: String| TranspileError::ShapeMismatch { body: body.name().to_string(), entry };
        let module = loaded.module(body.name()).ok_or_else(|| mismatch(format!("a module named `{}` (the library has {:?})", body.name(), loaded.names())))?;
        match ShapeCheck::first_difference(plan.shape(), module.default_shape()) {
            Some(difference) => Err(mismatch(difference)),
            None => Ok(module),
        }
    }

    /// The device type the external body `body` links, its descriptor held to the interface `plan`.
    fn external_module(body: Body<'_>, plan: &BodyPlan, external_libraries: &ExternalLibraries) -> Result<&'static RawDeviceType, TranspileError> {
        let device_type = external_libraries.device_type(body)?;
        DescriptorCheck::check(body, plan, device_type)?;
        Ok(device_type)
    }

    /// The module of each unit of `fused` in each mode (`FusionMode::Full`, then `FusionMode::Tracked`), each default
    /// shape checked against the unit's plan.
    fn units(loaded: &Loaded, fused: &FusedUnits) -> Result<Vec<[&'static RawDeviceType; 2]>, TranspileError> {
        let mut units = Vec::with_capacity(fused.shapes.len());
        for (index, plan) in fused.shapes.iter().enumerate() {
            let mut modes = Vec::with_capacity(2);
            for mode in [FusionMode::Full, FusionMode::Tracked] {
                let name = FusedUnitPrinter::device_name(index, mode);
                let mismatch = |entry: String| TranspileError::ShapeMismatch { body: name.clone(), entry };
                let module = loaded.module(&name).ok_or_else(|| mismatch(format!("a module named `{name}` (the library has {:?})", loaded.names())))?;
                if let Some(difference) = ShapeCheck::first_difference(plan.shape.raw(), module.default_shape()) {
                    return Err(mismatch(difference));
                }
                modes.push(module);
            }
            units.push([modes[0], modes[1]]);
        }
        Ok(units)
    }

    /// The design as a solver circuit, each instance bound to its body's compiled module
    /// (`PlanNetlist::circuit`, the loop that binds each instance).
    pub fn circuit(&self) -> piperine_solver::prelude::Result<CircuitInstance> {
        PlanNetlist::new(&self.ir).circuit(self)
    }

    /// Derived param `k` of the design's `DerivePlan` (a parent before its children) over the pin
    /// bytes of the params of its parent, one after another in declaration order, each as wide as its
    /// pin: the pin bytes of the value the placement's expression gives, `width` of them (the child's pin). `None` for a `k` the design
    /// has no binding for, a parent of another width, and a design that derives nothing.
    pub fn derive(&self, k: u32, params: &[u8], width: usize) -> Option<Vec<u8>> {
        self.loaded.derive(k, params, width)
    }

    /// What this build cost.
    pub fn report(&self) -> &CompiledReport {
        &self.report
    }

    /// The generated Rust (`design.rs`), kept on disk beside the library (R3): read it
    /// to see what runs.
    pub fn source_path(&self) -> PathBuf {
        self.entry.source()
    }

    /// The cache entry: its source, runtime source, library and manifest.
    pub fn entry(&self) -> &CacheEntry {
        &self.entry
    }

    /// The loaded library.
    pub fn loaded(&self) -> &Loaded {
        &self.loaded
    }

    /// The fusion plan the library's units were printed from.
    pub fn fusion(&self) -> &FusionPlan {
        &self.fusion
    }

    /// The params the design derives from others: the plan the transpiler computed and printed the derive functions
    /// from.
    pub fn derive_plan(&self) -> &DerivePlan {
        &self.derived
    }

    /// The params of the design's external bodies their descriptors mark `STRUCTURAL`, recorded when each descriptor was
    /// held to its module.
    pub fn external_structure(&self) -> &ExternalStructure {
        &self.external_structure
    }

    /// The libraries the design's external modules link, each opened once, in the order their first module is met.
    pub fn external_libraries(&self) -> &[ExternalLibrary] {
        self.external_libraries.libraries()
    }

    /// The design this was built from.
    pub fn ir(&self) -> &Ir {
        &self.ir
    }
}

impl Modules for Compiled {
    fn module(&self, body: BodyId) -> Option<&'static RawDeviceType> {
        self.modules.get(body.index()).copied().flatten()
    }

    /// An instance of a `"cosim"` module runs on a copy of its library that no other instance has (Part III §8.5.18).
    fn placed(&self, body: BodyId) -> piperine_solver::prelude::Result<Option<PlacedModule>> {
        let Some(module) = self.module(body) else { return Ok(None) };
        let body = self.ir.body(body);
        if !body.external().is_some_and(|external| matches!(external.abi, ExternalAbi::Cosim)) {
            return Ok(Some(PlacedModule { module, own: None }));
        }
        let (copy, module) = self.external_libraries.private_device_type(body).map_err(|error| AnalogError::simple(SolverDomain::Device, error.to_string()))?;
        Ok(Some(PlacedModule { module, own: Some(Arc::new(copy)) }))
    }

    fn fused(&self, domain: usize, mode: FusionMode) -> Option<&'static RawDeviceType> {
        self.units.get(domain).map(|modes| modes[usize::from(mode == FusionMode::Tracked)])
    }

    fn fusion_plan(&self) -> Option<&FusionPlan> {
        Some(&self.fusion)
    }

    fn fused_unit(&self, domain: usize) -> Option<&FusedUnitPlan> {
        self.unit_plans.get(domain)
    }
}
