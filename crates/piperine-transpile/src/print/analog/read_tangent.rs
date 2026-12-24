//! [`ReadTangent`]: the partials of a function against the params, the real carriers and the time a build with gradients asks
//! (ABI §7.4).
//!
//! Each is the tangent of one more call of the function's own block over `RealDual<1>`, with that read seeded and every other a
//! constant, made only when the caller wants one of its partials. So the block is printed once, and the code that computes the
//! values and the partials against the pins is that of a build without gradients. A composite read is seeded in one real at a
//! time, that at the byte its partial names.

use piperine_ir::{ModelTypeKind, ValueType};
use piperine_plan::{CompositeLayout, FunctionPlan, PlanSource, ReadPartial};

use crate::TranspileError;
use crate::print::frame::FrameAccess;
use crate::print::{AnalogPrinter, RealLift, Text};

/// How a tangent calls the block of its function.
pub(crate) struct TangentCall {
    /// The name of the block.
    pub(crate) block: String,
    /// The arguments after the reads.
    pub(crate) trailing: Vec<String>,
    /// Whether the block returns a `Result`.
    pub(crate) fallible: bool,
    /// The pattern that binds what it returns, in which `tangent_` is the value or the values of the writes.
    pub(crate) binding: String,
    /// Whether `tangent_` holds one value for each write.
    pub(crate) indexed: bool,
}

impl TangentCall {
    /// The call of the block `block`, which takes its reads alone, cannot fail and gives one value for each write.
    pub(crate) fn of_block(block: String) -> TangentCall {
        TangentCall { block, trailing: Vec::new(), fallible: false, binding: "tangent_".to_string(), indexed: true }
    }
}

/// Prints the partials of one function against the reads of a gradient request.
pub(crate) struct ReadTangent<'p, 'a> {
    /// The printer of the function's body.
    printer: &'p AnalogPrinter<'a>,
    /// The function.
    function: &'p FunctionPlan,
    /// The reads its block takes, each with its place in the function's.
    reads: &'p [(usize, PlanSource)],
}

impl<'p, 'a> ReadTangent<'p, 'a> {
    /// The tangents of `function`, whose block takes `reads`.
    pub(crate) fn new(printer: &'p AnalogPrinter<'a>, function: &'p FunctionPlan, reads: &'p [(usize, PlanSource)]) -> ReadTangent<'p, 'a> {
        ReadTangent { printer, function, reads }
    }

    /// The statements that give the partials of the function against the reads of the request; none in a build without one.
    pub(crate) fn lines(&self, call: &TangentCall) -> Result<Vec<String>, TranspileError> {
        let mut lines = Vec::new();
        let mut first = self.function.partials.len();
        for group in self.function.read_partials.chunk_by(|one, other| (one.read, one.byte) == (other.read, other.byte)) {
            lines.extend(self.group(call, first, group)?);
            first += group.len();
        }
        Ok(lines)
    }

    /// The statements of the partials `group`, all against one real of one read, the first of which is partial `first`.
    fn group(&self, call: &TangentCall, first: usize, group: &[ReadPartial]) -> Result<Vec<String>, TranspileError> {
        let (read, byte) = (group[0].read, group[0].byte);
        let name = self.name(read);
        let real = if byte == 0 { name.clone() } else { format!("{name}, the real at byte {byte}") };
        // a read the block does not take changes nothing it computes
        let taken = self.reads.iter().any(|(i, _)| *i == read);
        let wanted: Vec<String> = (first..first + group.len()).map(|p| format!("cx_.wanted({p})")).collect();
        let mut inner = Vec::new();
        if taken {
            inner.extend(self.rebound()?);
            inner.push(format!("let {} = {};", call.binding, self.call(call, read, byte)?));
        }
        for (p, partial) in (first..).zip(group) {
            inner.push(format!("// partial {p}: d {} / d {real}", self.printer.write_name(self.function.writes[partial.write])));
            let value = match (taken, call.indexed) {
                (false, _) => "0.0".to_string(),
                (true, true) => format!("tangent_[{}].derivatives[0]", partial.write),
                (true, false) => "tangent_.derivatives[0]".to_string(),
            };
            inner.push(FrameAccess::partial(p, &value));
        }
        let mut lines = vec![format!("// the tangent of {real}"), format!("if {} {{", wanted.join(" || "))];
        lines.extend(inner.iter().flat_map(|line| line.split('\n')).map(|line| format!("    {line}")));
        lines.push("}".to_string());
        Ok(lines)
    }

    /// The variable of read `i` of the function.
    fn name(&self, i: usize) -> String {
        self.printer.read_name(self.function.reads[i])
    }

    /// The `let`s that bind again the reads a call may take the value of, or that borrow the frame: all but a real and a `bool`.
    fn rebound(&self) -> Result<Vec<String>, TranspileError> {
        let mut again = Vec::new();
        for (i, source) in self.reads {
            if !matches!(self.printer.block_type(*source)?.as_str(), "R" | "bool") {
                again.push((*i, *source));
            }
        }
        if again.is_empty() { Ok(Vec::new()) } else { self.printer.bind_reads(self.function, &again) }
    }

    /// The call of the block with the real at `byte` of read `seeded` as the one variable.
    fn call(&self, call: &TangentCall, seeded: usize, byte: u32) -> Result<String, TranspileError> {
        let mut arguments = Vec::with_capacity(self.reads.len() + call.trailing.len());
        for (i, source) in self.reads {
            arguments.push(if *i == seeded { self.seeded(*source, byte)? } else { self.constant(*source) });
        }
        arguments.extend(call.trailing.iter().cloned());
        let fault = if call.fallible { "?" } else { "" };
        Ok(format!("Self::{}::<RealDual<1>>({}){fault}", call.block, arguments.join(", ")))
    }

    /// The argument of a read that is held still.
    fn constant(&self, source: PlanSource) -> String {
        let name = self.printer.read_name(source);
        if let Some(lifted) = self.printer.lifted(source, &name, 1) {
            lifted
        } else if self.printer.is_plain(source) {
            name
        } else {
            format!("RealDual::<1>::constant({name})")
        }
    }

    /// The argument of the read whose real at `byte` is the variable.
    fn seeded(&self, source: PlanSource, byte: u32) -> Result<String, TranspileError> {
        let name = self.printer.read_name(source);
        let Some(lifted) = self.printer.lifted(source, &name, 1) else {
            return Ok(format!("RealDual::<1>::seeded({name}, 0)"));
        };
        let seeds = self.printer.generic_value(source).map(|ty| LeafSeed::at(self.printer, ty, byte)).unwrap_or_default();
        if seeds.is_empty() {
            return Err(self.printer.unsupported(&format!("a derivative against the byte {byte} of `{name}`, where no real starts")));
        }
        Ok(format!("{{\n    let mut seeded_ = {lifted};\n    {}\n    seeded_\n}}", seeds.join("\n").replace('\n', "\n    ")))
    }
}

/// Prints the seeding of the real at one byte of a composite value: of each variant that has one there, since variants share bytes.
struct LeafSeed<'p, 'a> {
    /// The printer of the body that reads the value.
    printer: &'p AnalogPrinter<'a>,
    /// The names of the reals at the byte, as `CompositeLayout` names a leaf.
    leaves: Vec<String>,
}

impl<'p, 'a> LeafSeed<'p, 'a> {
    /// The statements that seed the real at `byte` of `seeded_`, a value of `ty` at `RealDual<1>`; none when no real starts there.
    fn at(printer: &'p AnalogPrinter<'a>, ty: &ValueType, byte: u32) -> Vec<String> {
        let Some(layout) = CompositeLayout::of(printer.ir, ty) else { return Vec::new() };
        let leaves = layout.leaves().iter().filter(|part| part.leaf == piperine_abi::raw::leaf::F64 && part.offset == byte).map(|part| part.name.clone()).collect();
        LeafSeed { printer, leaves }.within(ty, "seeded_", "", 0)
    }

    /// Whether the part named `name` is one of the reals, or holds one.
    fn holds(&self, name: &str) -> bool {
        self.leaves.iter().any(|leaf| leaf.strip_prefix(name).is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', '['])))
    }

    /// The statements that seed the reals within `place`, a value of `ty` named `name`; `depth` numbers the variables they bind.
    fn within(&self, ty: &ValueType, place: &str, name: &str, depth: usize) -> Vec<String> {
        if !name.is_empty() && !self.holds(name) {
            return Vec::new();
        }
        let part = |part: &str| if name.is_empty() { part.to_string() } else { format!("{name}.{part}") };
        match ty {
            ValueType::F64 => vec![format!("{place} = RealDual::<1>::seeded({place}.value, 0);")],
            ValueType::Tuple(items) => items.iter().enumerate().flat_map(|(k, item)| self.within(item, &format!("{place}.{k}"), &part(&k.to_string()), depth)).collect(),
            ValueType::Array(element, count) => (0..*count).flat_map(|k| self.within(element, &format!("{place}[{k}]"), &format!("{name}[{k}]"), depth)).collect(),
            ValueType::Struct(id) => match &self.printer.ir.type_data(*id).kind {
                ModelTypeKind::Struct { fields, .. } => fields.iter().flat_map(|(field, ty)| self.within(ty, &format!("{place}.{}", RealLift::label(field)), &part(field), depth)).collect(),
                ModelTypeKind::Enum { .. } => Vec::new(),
            },
            ValueType::Enum(id) => match &self.printer.ir.type_data(*id).kind {
                ModelTypeKind::Enum { variants, .. } => {
                    let path = self.printer.type_items().name(*id);
                    let fields = variants.iter().flat_map(|variant| variant.fields.iter().map(move |(field, ty)| (variant, field, ty)));
                    fields
                        .flat_map(|(variant, field, ty)| {
                            let seeds = self.within(ty, &format!("(*part{depth}_)"), &part(&format!("{}.{field}", variant.name)), depth + 1);
                            let pattern = format!("{path}::{} {{ {}: part{depth}_, .. }} = &mut {place}", Text::identifier(&variant.name), RealLift::label(field));
                            Self::matched(&pattern, variants.len() == 1, &seeds)
                        })
                        .collect()
                }
                ModelTypeKind::Struct { .. } => Vec::new(),
            },
            ValueType::Bool | ValueType::Unit | ValueType::Text | ValueType::UnsignedInteger(_) | ValueType::Integer(_) | ValueType::F32 | ValueType::F16 | ValueType::F128 | ValueType::Fn(..) => Vec::new(),
        }
    }

    /// `seeds` where `pattern` holds, which it always does when it is of the `only` variant; nothing when there are none.
    fn matched(pattern: &str, only: bool, seeds: &[String]) -> Option<String> {
        if seeds.is_empty() {
            return None;
        }
        let seeds = seeds.join("\n").replace('\n', "\n    ");
        Some(if only { format!("{{\n    let {pattern};\n    {seeds}\n}}") } else { format!("if let {pattern} {{\n    {seeds}\n}}") })
    }
}
