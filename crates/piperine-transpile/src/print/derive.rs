//! `DerivePrinter`: the generated functions that recompute a derived param (features `host-ii`, X9,
//! `params-and-io`, §8.1.19 and §8.1.23, and `live-param-defaults`, §8.1.16: a default reads the params
//! of its own instance, which stand where a placement's parent stands). One `derive_<k>_` per function of the design's
//! `DerivePlan` (which the bindings that compute the same share), over the parent's params as the bytes of their pins, one after another in the
//! parent's declaration order, each as wide as its pin (`PinLayout::size`), and giving the pin
//! bytes of the child's param: every param crosses as the typed value it is (an integer exactly, a
//! `bool`, an `f64`, an enum's tag, an `Option` or a composite), never as an `f64`. The export
//! `piperine_derive_3(k, params, out)` sits next to `piperine_abi_1` and the host reaches it through
//! `Compiled::derive`: the host lends `out`, as wide as the child's pin, the function writes the pin
//! bytes into it and answers how many it wrote, 0 for a `k` this design has no function for, a
//! parent of another width or an expression that panics over these params. Nothing is allocated for the host to keep. The buffers are read and
//! written through the ABI's safe accessors, so the source holds no `unsafe` of its own.
//! A design that derives nothing prints none of it, so its source is the source it always was.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

use piperine_ir::{Body, BodyId, Ir};
use piperine_plan::{DeriveBinding, DerivePlan, PinLayout};

use crate::TranspileError;
use crate::print::body_names::BodyNames;
use crate::print::{Text, ExpressionPrinter, PrintFacts};

/// The symbol the export has: the suffix is the version of this contract, as `piperine_abi_1`'s is
/// the ABI major.
pub const SYMBOL: &str = "piperine_derive_3";

/// What the derive functions of one body share, made once: a function then costs what its expression reads, not what its
/// body declares.
struct DeriveParent {
    /// The names of the body.
    names: Rc<BodyNames>,
    /// The index of each param, by name.
    index: HashMap<String, usize>,
    /// Where each param's bytes are among those of all of them, and how many there are.
    places: Vec<(usize, usize)>,
    /// The bytes of all the params.
    width: usize,
}

impl DeriveParent {
    /// What the functions over the params of `parent` share; `binding`, the first of them, is named when a param has no pin.
    fn of(ir: &Ir, parent: Body<'_>, binding: &DeriveBinding) -> Result<DeriveParent, TranspileError> {
        let mut places = Vec::new();
        let mut width = 0usize;
        for p in parent.params() {
            let size = PinLayout::in_ir(ir, &p.value_type).map(|layout| layout.size() as usize).ok_or_else(|| {
                let form = format!("a derived param that reads the param `{}` of type {}", p.name, ir.written(&p.value_type));
                TranspileError::Unsupported { form, path: format!("{}.{}", binding.child, binding.param), origin: parent.origin().clone() }
            })?;
            places.push((width, size));
            width += size;
        }
        let index = parent.params().iter().enumerate().map(|(at, p)| (p.name.clone(), at)).collect();
        Ok(DeriveParent { names: Rc::new(BodyNames::of(parent)), index, places, width })
    }
}

/// Prints the derive functions of a design.
#[derive(Debug)]
pub struct DerivePrinter;

impl DerivePrinter {
    /// The functions and the export of `plan` as source lines; `None` when the plan is empty.
    pub fn text(facts: &Rc<PrintFacts<'_>>, plan: &DerivePlan) -> Result<Option<String>, TranspileError> {
        if plan.bindings().is_empty() {
            return Ok(None);
        }
        let mut t = Text::new();
        let mut arms = Vec::new();
        let mut parents: BTreeMap<BodyId, DeriveParent> = BTreeMap::new();
        for binding in plan.functions() {
            let parent = match parents.entry(binding.parent_body) {
                std::collections::btree_map::Entry::Occupied(found) => found.into_mut(),
                std::collections::btree_map::Entry::Vacant(free) => {
                    free.insert(DeriveParent::of(facts.ir(), facts.ir().body(binding.parent_body), binding)?)
                }
            };
            let (text, width) = Self::function(facts, binding, parent)?;
            t.line(&text);
            t.line("");
            arms.push((binding.function_index, width));
        }
        t.comment("the derive export: the host recomputes a derived param through it", facts.ir().top().body().origin());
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

    /// `derive_<k>_` of `binding`, and the width in bytes of the parent's params it reads by position.
    fn function(facts: &Rc<PrintFacts<'_>>, binding: &DeriveBinding, shared: &DeriveParent) -> Result<(String, usize), TranspileError> {
        let ir = facts.ir();
        let parent = ir.body(binding.parent_body);
        let printer = ExpressionPrinter::of_placement(facts.clone(), parent, shared.names.clone());
        let value = printer.expression(binding.expression)?;
        let params = Text::generated("params");
        let at = parent.origin();
        let mut lets = Vec::new();
        // the bytes of the sibling params it reads follow those of the parent's, in the order the binding lists them
        let mut width = shared.width;
        let mut sibling_lets = Vec::new();
        for sibling in &binding.sibling_reads {
            DerivePlan::visit_param();
            let ty = &parent.instance_reads()[sibling.place].value_type;
            let size = PinLayout::in_ir(ir, ty).map(|layout| layout.size() as usize).ok_or_else(|| {
                let form = format!("a derived param that reads the param `{}` of type {}", sibling.param, ir.written(ty));
                TranspileError::Unsupported { form, path: format!("{}.{}", binding.child, binding.param), origin: at.clone() }
            })?;
            let name = &shared.names.instance_reads[sibling.place];
            if printer.uses(name) {
                let rust = printer.pin_type(ty)?;
                sibling_lets.push(format!("let {name} = {};", ExpressionPrinter::pin_value(&rust, &format!("&{params}[{width}..{}]", width + size))));
            }
            width += size;
        }
        // in the order the body declares them
        let read: BTreeSet<usize> = binding.reads.iter().filter_map(|read| shared.index.get(read).copied()).collect();
        for at in read {
            DerivePlan::visit_param();
            let (p, (offset, size)) = (&parent.params()[at], shared.places[at]);
            let name = Text::identifier(&p.name);
            if printer.uses(&name) {
                let rust = printer.pin_type(&p.value_type)?;
                lets.push(format!("let {name} = {};", ExpressionPrinter::pin_value(&rust, &format!("&{params}[{offset}..{}]", offset + size))));
            }
        }
        lets.extend(sibling_lets);
        let child = printer.pin_type(&binding.value_type)?;
        let mut t = Text::new();
        t.comment(&format!("derive {}: {}.{} from the params of {}", binding.function_index, binding.child, binding.param, binding.parent), at);
        t.line(&format!("fn {}({params}: &[u8]) -> Vec<u8> {{", Text::generated(&format!("derive_{}", binding.function_index))));
        t.indented(|t| {
            for line in &lets {
                t.line(line);
            }
            t.line(&format!("<{child} as runtime::Carried>::pin({value})"));
        });
        t.line("}");
        Ok((t.finish(), width))
    }
}
