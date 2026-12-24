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

use piperine_ir::Ir;
use piperine_plan::{DeriveFunction, DerivePlan, PinLayout};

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
        for function in plan.functions() {
            let (text, width) = Self::function(ir, plan, function)?;
            t.line(&text);
            t.line("");
            arms.push((function.index, width));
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

    /// `derive_<k>_` of `function`, and the width in bytes of the params of its body it reads by position. The comment and
    /// any refusal name the first binding that uses it.
    fn function(ir: &Ir, plan: &DerivePlan, function: &DeriveFunction) -> Result<(String, usize), TranspileError> {
        let Some(binding) = plan.bindings().get(function.first) else {
            return Err(TranspileError::Unsupported { form: "a derive function no binding uses".into(), path: ir.top().path().to_string(), origin: ir.top().body().origin().clone() });
        };
        let body = ir.body(function.body);
        let printer = ExpressionPrinter::of_placement(ir, body);
        let value = printer.expression(function.expression)?;
        let params = Text::generated("params");
        let at = body.origin();
        let unsupported = |form: String| TranspileError::Unsupported { form, path: format!("{}.{}", binding.child, binding.param), origin: at.clone() };
        let mut lets = Vec::new();
        let mut offset = 0usize;
        for p in body.params() {
            let size = PinLayout::in_ir(ir, &p.value_type).map(|layout| layout.size() as usize).ok_or_else(|| unsupported(format!("a derived param that reads the param `{}` of type {}", p.name, ir.written(&p.value_type))))?;
            let name = Text::identifier(&p.name);
            if printer.uses(&name) {
                let rust = printer.pin_type(&p.value_type)?;
                lets.push(format!("let {name} = {};", ExpressionPrinter::pin_value(&rust, &format!("&{params}[{offset}..{}]", offset + size))));
            }
            offset += size;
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
        Ok((t.finish(), offset))
    }
}
