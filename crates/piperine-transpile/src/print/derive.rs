//! `DerivePrinter`: the generated functions that recompute a derived param (features `host-ii`, X9,
//! `params-and-io`, §8.1.19 and §8.1.23, and `live-param-defaults`, §8.1.16). One `derive_<k>_` per
//! function of the design's `DerivePlan`, shared by every binding of one expression of one body,
//! over the params of that body (the parent's for a placement, the instance's own for a default) as
//! the bytes of their pins, one after another in declaration order, each as wide as its pin
//! (`PinLayout::size`), and giving the pin bytes of the derived param: every param crosses as the typed value it is (an integer exactly, a
//! `bool`, an `f64`, an enum's tag, an `Option` or a composite), never as an `f64`. The export
//! `piperine_derive_3(k, params, out)` sits next to `piperine_abi_1` and the host reaches it through
//! `Compiled::derive`: the host lends `out`, as wide as the child's pin, the function writes the pin
//! bytes into it and answers how many it wrote, 0 for a `k` this design has no function for, a
//! body of another width or an expression that panics over these params. Nothing is allocated for the host to keep. The buffers are read and
//! written through the ABI's safe accessors, so the source holds no `unsafe` of its own.
//! A design that derives nothing prints none of it, so its source is the source it always was.

use std::collections::hash_map::Entry;
use std::collections::{BTreeSet, HashMap};
use std::ops::Range;

use piperine_ir::{Body, BodyId, Ir};
use piperine_plan::{DeriveBinding, DeriveFunction, DeriveParamReads, DerivePlan, PinLayout};

use crate::TranspileError;
use crate::print::{Text, ExpressionPrinter};

/// The symbol the export has: the suffix is the version of this contract, as `piperine_abi_1`'s is
/// the ABI major.
pub const SYMBOL: &str = "piperine_derive_3";

/// Prints the derive functions of a design.
#[derive(Debug)]
pub struct DerivePrinter;

impl DerivePrinter {
    /// The functions and the export of `plan` as source lines; `None` when the plan is empty.
    pub fn text(ir: &Ir, plan: &DerivePlan) -> Result<Option<String>, TranspileError> {
        if plan.bindings().is_empty() {
            return Ok(None);
        }
        let mut t = Text::new();
        let mut arms = Vec::new();
        let mut readers: HashMap<BodyId, ReaderParams<'_>> = HashMap::new();
        for function in plan.functions() {
            let Some(binding) = plan.bindings().get(function.first) else {
                return Err(TranspileError::Unsupported { form: "a derive function no binding uses".into(), path: ir.top().path().to_string(), origin: ir.top().body().origin().clone() });
            };
            let reader = match readers.entry(function.body) {
                Entry::Occupied(known) => known.into_mut(),
                Entry::Vacant(new) => new.insert(ReaderParams::of(ir, binding)?),
            };
            t.line(&Self::function(ir, binding, function, reader)?);
            t.line("");
            arms.push((function.index, reader.width()));
        }
        t.comment("the derive export: the host recomputes a derived param through it", ir.top().body().origin());
        t.line("#[unsafe(no_mangle)]");
        t.line(&format!("pub extern \"C\" fn {SYMBOL}(k: u32, params: List<'_, u8>, mut out: BytesMut<'_>) -> u32 {{"));
        t.indented(|t| {
            t.line("let params: Vec<u8> = (0..params.len()).filter_map(|i| params.get(i).copied()).collect();");
            t.line("// a `k` this design has no function for, or a parent of another width, answers nothing");
            t.line("// an expression that panics gives no value: it answers nothing, for nothing may unwind out of the export");
            t.line("let answer: Option<Vec<u8>> = std::panic::catch_unwind(|| match k {");
            t.indented(|t| {
                for (k, width) in &arms {
                    t.line(&format!("{k} if params.len() == {width} => Some({}(&params)),", Text::generated(&format!("derive_{k}"))));
                }
                t.line("_ => None,");
            });
            t.line("}).ok().flatten();");
            t.line("match answer {");
            t.indented(|t| {
                t.line("Some(bytes) if bytes.len() <= out.len() => {");
                t.indented(|t| {
                    t.line("out.as_mut_slice()[..bytes.len()].copy_from_slice(&bytes);");
                    t.line("bytes.len() as u32");
                });
                t.line("}");
                t.line("_ => 0,");
            });
            t.line("}");
        });
        t.line("}");
        Ok(Some(t.finish()))
    }

    /// `derive_<k>_` of `function`, over the params `reader` places. The comment and any refusal name the first binding that uses it.
    fn function(ir: &Ir, binding: &DeriveBinding, function: &DeriveFunction, reader: &ReaderParams<'_>) -> Result<String, TranspileError> {
        let printer = &reader.printer;
        printer.forget_reads();
        let value = printer.expression(function.expression)?;
        let params = Text::generated("params");
        let at = reader.body.origin();
        let read: BTreeSet<u32> = DeriveParamReads::of(ir, function.expression).into_iter().collect();
        let mut lets = Vec::new();
        for index in read {
            let (Some(p), Some(place)) = (reader.body.params().get(index as usize), reader.places.get(index as usize)) else { continue };
            let name = Text::identifier(&p.name);
            if printer.uses(&name) {
                let rust = printer.pin_type(&p.value_type)?;
                lets.push(format!("let {name} = {};", ExpressionPrinter::pin_value(&rust, &format!("&{params}[{}..{}]", place.start, place.end))));
            }
        }
        let result = printer.pin_type(&function.value_type)?;
        let mut t = Text::new();
        t.comment(&format!("derive {}: {}.{} from the params of {}", function.index, binding.child, binding.param, binding.parent), at);
        t.line(&format!("fn {}({params}: &[u8]) -> Vec<u8> {{", Text::generated(&format!("derive_{}", function.index))));
        t.indented(|t| {
            for line in &lets {
                t.line(line);
            }
            t.line(&format!("<{result} as runtime::Carried>::pin({value})"));
        });
        t.line("}");
        Ok(t.finish())
    }
}

/// The params of one body as its derive functions read them: worked out once, for a body may have a function for each of its params.
struct ReaderParams<'a> {
    /// The body whose params the functions read.
    body: Body<'a>,
    /// The printer of its expressions.
    printer: ExpressionPrinter<'a>,
    /// The bytes of each param among those the functions are given, by index.
    places: Vec<Range<usize>>,
}

impl<'a> ReaderParams<'a> {
    /// The params of the body `binding` reads; a param whose type has no pin is refused, naming the param `binding` gives.
    fn of(ir: &'a Ir, binding: &DeriveBinding) -> Result<ReaderParams<'a>, TranspileError> {
        let body = ir.body(binding.body);
        let mut places = Vec::with_capacity(body.params().len());
        let mut end = 0usize;
        for p in body.params() {
            let size = PinLayout::in_ir(ir, &p.value_type).map(|layout| layout.size() as usize).ok_or_else(|| TranspileError::Unsupported {
                form: format!("a derived param that reads the param `{}` of type {}", p.name, ir.written(&p.value_type)),
                path: format!("{}.{}", binding.child, binding.param),
                origin: body.origin().clone(),
            })?;
            places.push(end..end + size);
            end += size;
        }
        Ok(ReaderParams { body, printer: ExpressionPrinter::of_placement(ir, body), places })
    }

    /// The width in bytes of all the params.
    fn width(&self) -> usize {
        self.places.last().map_or(0, |place| place.end)
    }
}
