//! `Probe`: a thing a table column shows. A node's potential, a discrete
//! net's value, or `i(<instance>)`, the current of an instance (Part III §8.3): for one of two terminals what enters the first,
//! else the flow of its one branch. An entry is written in full or relative to the top; one that names nothing is `E0801`,
//! before any analysis runs.

use piperine_digital_solver::net::DigitalNetId;
use piperine_digital_solver::plan::DigitalPlan;
use piperine_ir::{BranchKind, BranchShare, InstancePathComponent, Ir, TerminalCurrent, ValueType};
use piperine_plan::BodyPlan;
use piperine_solver::prelude::{AnalogVariable, BranchIdentifier, CircuitInstance, FlowPart, FlowOrigin, FlowTerm, GroundName, HostReads, NodeIdentifier};

use crate::composite::{ArrayPart, CellShape};
use crate::failure::Failure;
use crate::port_path::{PortPath, PortTarget};
use crate::request::RequestAnalysis;
use crate::table::TableCell;
use crate::held::Held;
use crate::session::paths::PrunedPlacement;

/// A column's signal, with its full path and what the solver knows it by.
#[derive(Debug, Clone, PartialEq)]
pub enum Probe {
    /// The potential of a node against another: `v(a,b)`, and `v(a)`, the potential against ground. A node the design merges
    /// with ground is probed as any other (§21): its potential is 0, and no solution holds it (`Probe::is_ground`).
    Node {
        /// Full node path; `v(<a>,<b>)` with the full paths for a difference.
        path: String,
        /// Node identifier used by the solver, ground for a node that is ground.
        id: NodeIdentifier,
        /// The node a difference reads the potential against; `None` for `v(a)`, the potential against ground.
        minus: Option<NodeIdentifier>,
    },
    /// The value of the discrete net at `path`, of type `ty`.
    Net {
        /// Full net path.
        path: String,
        /// Type used to decode the net's value.
        value_type: ValueType,
        /// The path of the port the entry named, when it is a port of a placed instance and not the net's own path.
        written: Option<String>,
    },
    /// The value of the discrete net at `path` when it holds an enum, a tuple, an array, a struct or an
    /// `Option`, read by `shape`; with `leaf`, the one leaf of it the entry named (`Top.st.n`,
    /// `Top.v[2]`), which a column shows alone; with `written`, the name the entry wrote for that leaf when it is not the
    /// net's path and leaf (`Top.lanes[1].a`, a field of an element of an array of bundles, is the leaf `[1]` of the net
    /// `Top.lanes.a`), which the column is named by.
    Shaped {
        /// Full path of the net holding the value.
        path: String,
        /// Shape used to decode the value.
        shape: CellShape,
        /// Selected leaf, or none for the whole value.
        leaf: Option<String>,
        /// Original leaf name when it differs from the net path and leaf.
        written: Option<String>,
    },
    /// The flow of the instance at `instance`: its first potential branch's.
    Flow {
        /// Full path of the instance, an operator's own path when it is one (§8.3); the branch names the instance that holds its code.
        instance: String,
        /// Its first potential branch, as identified by the solver.
        branch: BranchIdentifier,
    },
    /// The value of the param `path` (`<instance>.<param>`), of type `ty`, as the run uses it:
    /// the elaborated value, or the one a `set` gave. Every row shows the same value.
    Param {
        /// Full parameter path.
        path: String,
        /// Type used to decode the parameter.
        value_type: ValueType,
    },
    /// A value of the design that no run changes: a `str` param, fixed at elaboration. Every row shows `cell`.
    Constant {
        /// Full parameter path.
        path: String,
        /// The value.
        cell: TableCell,
    },
    /// A current that is no single branch unknown of the solution: the signed sum of the currents of branches (Part III §8.3).
    Current {
        /// Full path of what the current is read of, as the column names it: an instance, an operator, or `x.p,x.n`.
        path: String,
        /// The parts that add up to it, a term named whether or not its device has it (`Probe::current_parts`).
        parts: Vec<FlowPart>,
    },
    /// The operating-point variable `name` of the instance `instance` (§21 rule 6): the value of its observable `let`
    /// at each accepted solution.
    OperatingPointVariable {
        /// Full path: the instance's and the `let`'s name.
        path: String,
        /// Full path of the instance.
        instance: String,
        /// The name of the `let` below its instance, its operating-point variable's: `analog.<name>` for an `analog` `let` that
        /// shadows an item of its module (§21 rule 5).
        name: String,
        /// The type of the `let`'s value, which decodes its bytes.
        value_type: ValueType,
        /// The shape of a composite value (a tuple, an array, a struct, an enum, an `Option`); `None` for a scalar.
        shape: Option<CellShape>,
        /// Whether it is the potential of an explicit node (Part II §6 rule 19) and no `let`: the solver holds no unknown for it, and
        /// a small-signal analysis gives of it what it gives of a node, from its value at the solution.
        is_signal: bool,
    },
    /// An array declared with no element (`signal none: [Bit<u8>; 0]`): no net holds it, and it reads `[]` at every
    /// row.
    Empty {
        /// Full path of the empty array.
        path: String,
    },
}

/// Where a probe's value sits in a run, found before the run starts.
#[derive(Debug, Clone, PartialEq)]
pub enum Column {
    /// The index of a node or a flow in the analog solution, less the index it is read against.
    Unknown {
        /// Index into the solution, `None` for ground.
        index: Option<usize>,
        /// Index of the node the potential is read against, `None` for ground and for a flow.
        minus: Option<usize>,
    },
    /// A discrete net, by its id in the digital plan and its path, with its type.
    Net {
        /// Net identifier in the digital plan.
        id: u32,
        /// Full path of the net, which its changes are named by: the column of a port of a child is labelled by the port.
        path: String,
        /// Type used to decode the value.
        value_type: ValueType,
    },
    /// A discrete net holding a composite or an enum, by its id in the digital plan and its path (the
    /// net's own, whatever leaf the column shows), and how to read it.
    Shaped {
        /// Net identifier in the digital plan.
        id: u32,
        /// Full path of the net holding the value.
        path: String,
        /// Shape used to decode the value.
        shape: CellShape,
        /// Selected leaf, or none for the whole value.
        leaf: Option<String>,
    },
    /// A net of an array of carriers, by its id in the digital plan and its path: a step reads it as the bytes of its elements
    /// one after another, and a change of it is a change of one element, named `path[element]`.
    Array {
        /// Net identifier in the digital plan.
        id: u32,
        /// Full path of the net of the array.
        path: String,
        /// Shape used to decode the array.
        shape: CellShape,
        /// Selected leaf, or none for the whole array.
        leaf: Option<String>,
    },
    /// A param, by the id of its net in the digital plan, with its type: the value only.
    Param {
        /// Parameter net identifier in the digital plan.
        id: u32,
        /// The path of the param.
        path: String,
        /// Type used to decode the value.
        value_type: ValueType,
    },
    /// A param no net holds, read from the host's table over the run.
    Held {
        /// Value held in the host's table over the run.
        held: Held,
    },
    /// The array of no element: the same empty array at every step.
    Empty,
    /// A value no run changes: the same cell at every step.
    Constant {
        /// The value.
        cell: TableCell,
    },
    /// A current that is a sum (`Probe::Current`): the branch unknowns and the flows of the terms at each accepted step,
    /// added up, each taken off when its flag says so.
    Current {
        /// The places in the solution of its branch unknowns.
        unknowns: Vec<(bool, usize)>,
        /// The terms its devices have.
        terms: Vec<(bool, FlowTerm)>,
    },
    /// An operating-point variable, read from the analog side at each accepted step.
    Variable {
        /// Full path of the instance.
        instance: String,
        /// Name of the variable.
        name: String,
        /// The type of its value.
        value_type: ValueType,
        /// The shape of a composite value; `None` for a scalar.
        shape: Option<CellShape>,
    },
}

/// A potential as a probe writes it: `v(<node>)`, against ground, or `v(<node>, <node>)`.
pub(crate) struct Potential<'a> {
    /// The node whose potential is read.
    pub(crate) plus: &'a str,
    /// The node it is read against, when the entry writes one.
    pub(crate) minus: Option<&'a str>,
}

impl<'a> Potential<'a> {
    /// The nodes of `entry` when it is written `v(...)`; `None` for any other entry.
    pub(crate) fn read(entry: &'a str) -> Option<Potential<'a>> {
        let inner = entry.trim().strip_prefix("v(").and_then(|rest| rest.strip_suffix(')'))?;
        Some(match inner.split_once(',') {
            Some((plus, minus)) => Potential { plus: plus.trim(), minus: Some(minus.trim()) },
            None => Potential { plus: inner.trim(), minus: None },
        })
    }
}

/// The branch an instance's source current is read from (`Probe::source_flow`).
pub(crate) struct SourceFlow {
    /// The index of the branch among the body's.
    pub(crate) branch: usize,
    /// Whether the branch has a private flow unknown (a potential or switch branch), not a plain flow contribution.
    pub(crate) private: bool,
}

/// The current of an instance a host names (Part III §8.3): the branch it is read from, in the body that holds the instance's code.
pub(crate) struct NamedFlow<'a> {
    /// Full path of the instance.
    pub(crate) path: String,
    /// The instance whose body holds the branch: the one named, or the placer of an operator.
    pub(crate) holder: piperine_ir::InstanceHandle<'a>,
    /// The branch.
    pub(crate) source: SourceFlow,
}

impl<'a> NamedFlow<'a> {
    /// The current `name` names, which `entry` asks for: that of an instance, or of one branch of it written by its two ends
    /// (`x.p, x.n`), each in full or relative to `top`. `None` when no instance has that path; `E0801` for an instance with no
    /// current of its own or with more than one branch (`Probe::source_flow`), and for two ends that bound no branch.
    pub(crate) fn of(ir: &'a Ir, top: &str, entry: &str, name: &str) -> Option<Result<NamedFlow<'a>, Failure>> {
        let name = name.strip_prefix("i(").and_then(|rest| rest.strip_suffix(')')).unwrap_or(name);
        if let Some((plus, minus)) = name.split_once(',') {
            return BranchEnds::read(ir, top, plus.trim(), minus.trim()).map(|ends| ends.flow(entry));
        }
        [name.to_string(), format!("{top}.{name}")].into_iter().find_map(|path| {
            let holder = SourceHolder::at(ir, &path)?;
            Some(Probe::source_flow(entry, name, &holder).map(|source| NamedFlow { path, holder: holder.instance, source }))
        })
    }
}

/// An instance whose current a host may read: one of the tree, or an operator with its placer, whose body holds its code.
struct SourceHolder<'a> {
    /// Full path of the instance.
    path: String,
    /// The instance whose body holds the branches: itself, or the placer of the operator.
    instance: piperine_ir::InstanceHandle<'a>,
    /// The operator; `None` for an instance of the tree.
    operator: Option<piperine_ir::OperatorHandle<'a>>,
}

impl<'a> SourceHolder<'a> {
    /// The instance at the full path `path`.
    fn at(ir: &'a Ir, path: &str) -> Option<SourceHolder<'a>> {
        match ir.instance_at(path) {
            Some(instance) => Some(SourceHolder { path: path.to_string(), instance, operator: None }),
            None => ir.operator_at(path).map(|operator| SourceHolder { path: path.to_string(), instance: operator.placer(), operator: Some(operator) }),
        }
    }

    /// What enters the first terminal, for an instance of two terminals.
    fn terminal_current(&self) -> Option<TerminalCurrent<'a>> {
        match &self.operator {
            Some(operator) => operator.first_terminal_current(),
            None => self.instance.first_terminal_current(),
        }
    }

    /// `E0801` for the current of the instance, which `entry` names `name` and no branches say, for `why`: with the branches it
    /// writes, each read alone.
    fn no_current(&self, entry: &str, name: &str, why: &str) -> Failure {
        let forms: Vec<String> = self.written().iter().filter_map(|(_, branch)| self.written_form(name, branch)).collect();
        let read = if forms.is_empty() { String::new() } else { format!("; a branch it writes is read by its two ends, {}", forms.join(" or ")) };
        Probe::nothing(entry, &format!("the current of `{}` is what enters its first terminal, and {why}{read}", self.path))
    }

    /// The branches the current of the instance is sought among (Part III 8.3).
    fn branches_to_read(&self) -> Vec<(usize, &'a piperine_ir::Branch)> {
        match &self.operator {
            Some(operator) => operator.source_branches(),
            None => self.instance.body().source_branches(),
        }
    }

    /// Every branch the module of the instance writes.
    fn written(&self) -> Vec<(usize, &'a piperine_ir::Branch)> {
        let body = self.instance.body();
        match &self.operator {
            Some(operator) => operator.written_branches(),
            None => body.own_branches(),
        }
    }

    /// The name the end `terminal` of a branch is written with after the instance's path, and `gnd` alone; `None` for an end on a
    /// terminal of a child, which no host names.
    fn end_name(&self, terminal: piperine_ir::Terminal) -> Option<String> {
        match terminal {
            piperine_ir::Terminal::Ground => Some("gnd".to_string()),
            piperine_ir::Terminal::Node(index) => {
                let name = self.instance.body().nodes().get(index as usize)?.name.as_str();
                // a node of the operator's own is named below the operator's path
                let own = self.operator.as_ref().and_then(|operator| format!("{}.{name}", self.instance.path()).strip_prefix(&format!("{}.", operator.path())).map(str::to_string));
                Some(own.unwrap_or_else(|| name.to_string()))
            }
            piperine_ir::Terminal::Own(_) => None,
        }
    }

    /// How a host writes the branch: `i(x.p, x.n)`, `x` as `name` writes the instance.
    fn written_form(&self, name: &str, branch: &piperine_ir::Branch) -> Option<String> {
        let end = |terminal| self.end_name(terminal).map(|end| if end == "gnd" { end } else { format!("{name}.{end}") });
        Some(format!("`i({}, {})`", end(branch.plus)?, end(branch.minus)?))
    }
}

/// A branch written by its two ends, `x.p, x.n`, one of which may be `gnd`.
struct BranchEnds<'a> {
    /// The instance both ends are of.
    holder: SourceHolder<'a>,
    /// The name of the end the current leaves, after the instance's path.
    plus: String,
    /// The name of the end it enters.
    minus: String,
}

impl<'a> BranchEnds<'a> {
    /// The ends `plus` and `minus`, each in full or relative to `top`: the instance is the longest path before a `.` of an end
    /// that is not `gnd`. `None` when neither end has one, or the two are of different instances.
    fn read(ir: &'a Ir, top: &str, plus: &str, minus: &str) -> Option<BranchEnds<'a>> {
        let split = |written: &str| {
            [written.to_string(), format!("{top}.{written}")].into_iter().find_map(|path| {
                path.rmatch_indices('.').find_map(|(dot, _)| {
                    let holder = SourceHolder::at(ir, &path[..dot])?;
                    let end = &path[dot + 1..];
                    let named = holder.written().iter().any(|(_, branch)| [branch.plus, branch.minus].into_iter().any(|terminal| holder.end_name(terminal).as_deref() == Some(end)));
                    named.then(|| (holder, end.to_string()))
                })
            })
        };
        let ground = |written: &str| written == "gnd";
        match (ground(plus), ground(minus)) {
            (false, false) => {
                let (holder, plus) = split(plus)?;
                let (other, minus) = split(minus)?;
                (holder.path == other.path).then_some(BranchEnds { holder, plus, minus })
            }
            (false, true) => split(plus).map(|(holder, plus)| BranchEnds { holder, plus, minus: "gnd".to_string() }),
            (true, false) => split(minus).map(|(holder, minus)| BranchEnds { holder, plus: "gnd".to_string(), minus }),
            (true, true) => None,
        }
    }

    /// The current of the branch between the two ends, from the first to the second.
    fn flow(self, entry: &str) -> Result<NamedFlow<'a>, Failure> {
        let ends = |branch: &piperine_ir::Branch| (self.holder.end_name(branch.plus), self.holder.end_name(branch.minus));
        let written = self.holder.written();
        let wanted = (Some(self.plus.clone()), Some(self.minus.clone()));
        if let Some((index, branch)) = written.iter().find(|(_, branch)| ends(branch) == wanted) {
            let source = SourceFlow { branch: *index, private: branch.kind != BranchKind::Flow };
            let full = |end: &str| if end == "gnd" { end.to_string() } else { format!("{}.{end}", self.holder.path) };
            return Ok(NamedFlow { path: format!("{},{}", full(&self.plus), full(&self.minus)), holder: self.holder.instance, source });
        }
        let forms: Vec<String> = written.iter().filter_map(|(_, branch)| self.holder.written_form(&self.holder.path, branch)).collect();
        Err(Probe::nothing(entry, &format!("`{}` writes no branch from `{}` to `{}`; its branches, each in the direction it is written, are {}", self.holder.path, self.plus, self.minus, forms.join(", "))))
    }
}

impl Probe {
    /// The probe `entry` names: `i(<instance>)`, `v(<node>)` or a node or net path, each in full or relative
    /// to `top`; `E0801` when it names nothing of `ir`.
    pub fn resolve(ir: &Ir, top: &str, entry: &str) -> Result<Probe, Failure> {
        let full = |path: &str| [path.to_string(), format!("{top}.{path}")];
        if let Some(Potential { plus, minus }) = Potential::read(entry) {
            if let Some(minus) = minus {
                let (path, id) = Probe::side(ir, top, entry, plus)?;
                let (against, minus) = Probe::side(ir, top, entry, minus)?;
                return Ok(Probe::Node { path: format!("v({path},{against})"), id, minus: Some(minus) });
            }
            let found = Probe::resolve(ir, top, plus)?;
            return if matches!(found, Probe::Node { .. }) || found.is_explicit_node() { Ok(found) } else { Err(Probe::nothing(entry, &format!("`{plus}` is not a node"))) };
        }
        if let Some(inner) = entry.strip_prefix("i(").and_then(|rest| rest.strip_suffix(')')) {
            return Probe::current(ir, top, entry, inner.trim());
        }
        for path in full(entry) {
            if let Some(node) = ir.node_at(&path) {
                return Ok(Probe::Node { id: NodeIdentifier::Anonymous(node.id().index()), minus: None, path });
            }
            // the net of a carrier the elaborator made for its own use is no name of the source (`CarrierRole::Internal`)
            if let Some(net) = ir.net_at(&path).filter(|net| !Probe::is_internal(net)) {
                if let Some(names) = Probe::gapped(&net) {
                    return Err(Probe::nothing(entry, &format!("a generated array with a gap is read by its elements, and it has {}", Probe::elements_text(names))));
                }
                return Ok(Probe::of_net(ir, &Probe::net_type(&net), path, None));
            }
            if let Some((net, leaf)) = Probe::leaf_of(ir, &path).filter(|(net, _)| !Probe::is_internal(net)) {
                if let Some(names) = Probe::gapped(&net) {
                    return Probe::gapped_element(ir, entry, &net, names, &leaf);
                }
                let ty = Probe::net_type(&net);
                // an element past the end of the array, a field the value has not: no net, node or param has that path
                if CellShape::of(ir, &ty).is_some_and(|shape| !shape.can_hold_leaf(&leaf)) {
                    return Err(Probe::nothing(entry, &format!("the value of `{}` has no leaf `{leaf}`", net.path())));
                }
                return Ok(Probe::of_net(ir, &ty, net.path().to_string(), Some(leaf)));
            }
            // the ground itself, and a node a merge joined to it: the one place a host asks which a name is
            if GroundName::names(&path) || ir.is_ground_alias(&path) {
                return Ok(Probe::Node { id: NodeIdentifier::Gnd, minus: None, path });
            }
        }
        // a field of an element of an array of bundles is the element of the field's array (struct of arrays): `Top.lanes[1].a`
        // reads `Top.lanes.a[1]` and keeps the name it is written with
        if let Some(field_first) = Probe::field_first(ir, top, entry)
            && let Ok(found) = Probe::resolve(ir, top, &field_first)
        {
            let label = found.label();
            let written = match label.strip_suffix(&field_first) {
                Some(prefix) => format!("{prefix}{entry}"),
                None => entry.to_string(),
            };
            return Ok(found.written_as(written));
        }
        if let Some(found) = crate::session::observables::ObservablePath::resolve(ir, top, entry) {
            return found;
        }
        if let Some(found) = full(entry).into_iter().find_map(|path| Probe::composite_param(ir, &path)) {
            return found.map_err(|why| Probe::nothing(entry, &why));
        }
        if let Some((instance, param)) = entry.rsplit_once('.') {
            for path in full(instance) {
                let Some(found) = ir.instance_at(&path) else { continue };
                if let Some(declared) = found.body().params().iter().find(|p| p.name == param && p.is_declared()) {
                    let path = format!("{}.{param}", found.path());
                    if declared.value_type == ValueType::Text {
                        return Probe::text_param(ir, &found, param, path);
                    }
                    return Ok(Probe::Param { path, value_type: declared.value_type.clone() });
                }
            }
            // a `str` param of an operator is fixed at elaboration; one of another type is an operating-point variable of the body
            for operator in full(instance).into_iter().filter_map(|path| ir.operator_at(&path)) {
                if let Some(declared) = operator.params().iter().find(|declared| declared.name == param && declared.value_type == ValueType::Text) {
                    return Probe::text_constant(ir, declared.value.as_ref(), format!("{}.{param}", operator.path()));
                }
            }
        }
        for path in full(entry) {
            if let Some(target) = PortPath::target(ir, &path) {
                return Probe::of_port(ir, top, (entry, path.clone()), target);
            }
        }
        if let Some(why) = Probe::absent_node(ir, top, entry) {
            return Err(Probe::nothing(entry, &why));
        }
        Err(Probe::missing(ir, top, entry, "no node, net, param, operating-point variable or `i(<instance>)` of that path"))
    }

    /// The current `i(<name>)` of `entry` (Part III §8.3): of an instance of two terminals what enters the first, else of the
    /// one branch `NamedFlow` finds.
    fn current(ir: &Ir, top: &str, entry: &str, name: &str) -> Result<Probe, Failure> {
        let of_instance = [name.to_string(), format!("{top}.{name}")].into_iter().find_map(|path| SourceHolder::at(ir, &path));
        if let Some(holder) = of_instance
            && let Some(current) = holder.terminal_current()
        {
            return match current {
                TerminalCurrent::Sum(shares) => Ok(Probe::of_branches(holder.path.clone(), &shares)),
                TerminalCurrent::Unknown(why) => Err(holder.no_current(entry, name, why)),
            };
        }
        let Some(named) = NamedFlow::of(ir, top, entry, name) else { return Err(Probe::missing(ir, top, entry, "no instance of that path")) };
        let NamedFlow { path, holder, source } = named?;
        Ok(Probe::of_branches(path, &[BranchShare { holder, branch: source.branch, negated: false }]))
    }

    /// The probe `i(<path>)` that is the sum of the currents of `shares`: the unknown itself for one branch that has one and is
    /// taken as it is written.
    fn of_branches(path: String, shares: &[BranchShare<'_>]) -> Probe {
        let private = |share: &BranchShare<'_>| share.holder.body().branches()[share.branch].kind != BranchKind::Flow;
        let unknown = |share: &BranchShare<'_>| BranchIdentifier::new(share.holder.path().to_string(), format!("b{}.flow", share.branch));
        if let [only] = shares
            && !only.negated
            && private(only)
        {
            return Probe::Flow { branch: unknown(only), instance: path };
        }
        let part = |share: &BranchShare<'_>| {
            let source = if private(share) {
                FlowOrigin::Unknown(unknown(share))
            } else {
                FlowOrigin::Terms { instance: share.holder.path().to_string(), terms: Probe::flow_term_names(share.branch) }
            };
            FlowPart { negated: share.negated, source }
        };
        Probe::Current { path, parts: shares.iter().map(part).collect() }
    }

    /// The path and the node of the side `written` of the difference `entry`: a node, `gnd` among them, that the solver
    /// holds an unknown for or that is ground, `E0801` else.
    fn side(ir: &Ir, top: &str, entry: &str, written: &str) -> Result<(String, NodeIdentifier), Failure> {
        match Probe::resolve(ir, top, written)? {
            Probe::Node { path, id, .. } => Ok((path, id)),
            found if found.is_explicit_node() => Err(Probe::nothing(entry, &format!("the solver holds no unknown for `{written}`, whose value follows from others: it is read against `gnd` alone"))),
            _ => Err(Probe::nothing(entry, &format!("`{written}` is not a node"))),
        }
    }

    /// Whether this is a potential between nodes that are ground, by a merge or by the connection of a port: it is 0 at every
    /// solution, and it is no unknown of one.
    pub(crate) fn is_ground(&self) -> bool {
        matches!(self, Probe::Node { id, minus, .. } if id.is_ground() && minus.as_ref().is_none_or(NodeIdentifier::is_ground))
    }

    /// The potential of the node `id` against `minus`, each as `held` reads it: the one difference every analysis forms.
    pub(crate) fn potential<T: Default + std::ops::Sub<Output = T>>(id: &NodeIdentifier, minus: Option<&NodeIdentifier>, held: impl Fn(&NodeIdentifier) -> Option<T>) -> Option<T> {
        let against = match minus {
            Some(minus) => Probe::potential_at(minus, held(minus))?,
            None => T::default(),
        };
        Some(Probe::potential_at(id, held(id))? - against)
    }

    /// What a solution holds for the node `id`: the zero of `T` for ground, which no solution holds, else `held`.
    pub(crate) fn potential_at<T: Default>(id: &NodeIdentifier, held: Option<T>) -> Option<T> {
        if id.is_ground() { Some(T::default()) } else { held }
    }

    /// The probe of the port at `path` that `entry` names, which stands for `target`: its column is named by the port.
    fn of_port(ir: &Ir, top: &str, (entry, path): (&str, String), target: PortTarget) -> Result<Probe, Failure> {
        match target {
            PortTarget::Node(id) => Ok(Probe::Node { id: NodeIdentifier::Anonymous(id), minus: None, path }),
            PortTarget::Ground => Ok(Probe::Node { id: NodeIdentifier::Gnd, minus: None, path }),
            PortTarget::Net(net) => match Probe::resolve(ir, top, &net) {
                Ok(Probe::Net { path: net, value_type, .. }) => Ok(Probe::Net { path: net, value_type, written: Some(path) }),
                Ok(found) => Ok(found.written_as(path)),
                Err(_) => Err(Probe::nothing(entry, &format!("it is the port that `{net}` is connected to, and nothing has that path"))),
            },
            PortTarget::Elements(subscripts) => Err(Probe::nothing(entry, &format!("the port is a part of an array, read by its elements {}", subscripts.join(", ")))),
            PortTarget::Absent(why) => Err(Probe::nothing(entry, &why)),
        }
    }

    /// The probe of the composite param, or of a leaf of it, that `path` names (`Top.p`, `Top.p.x`, `Top.num[2]`): a
    /// shaped probe, printed leaf by leaf. `None` when no instance of the path has such a param; the reason when the
    /// param's value has no such leaf. The longest instance path wins.
    fn composite_param(ir: &Ir, path: &str) -> Option<Result<Probe, String>> {
        let (base, tail) = match path.find('[') {
            Some(at) => path.split_at(at),
            None => (path, ""),
        };
        let segments: Vec<&str> = base.split('.').collect();
        for split in (1..segments.len()).rev() {
            let Some(instance) = ir.instance_at(&segments[..split].join(".")) else { continue };
            let Some(declared) = instance.body().params().iter().find(|p| p.name == segments[split]) else { continue };
            if !ir.is_composite_value(&declared.value_type) {
                continue;
            }
            let dotted = segments[split + 1..].join(".");
            let leaf = match (dotted.is_empty(), tail.is_empty()) {
                (true, true) => None,
                (true, false) => Some(tail.to_string()),
                (false, _) => Some(format!("{dotted}{tail}")),
            };
            let held = format!("{}.{}", instance.path(), declared.name);
            if let Some(leaf) = &leaf
                && CellShape::of(ir, &declared.value_type).is_some_and(|shape| !shape.can_hold_leaf(leaf))
            {
                return Some(Err(format!("the value of `{held}` has no leaf `{leaf}`")));
            }
            return Some(Ok(Probe::of_net(ir, &declared.value_type, held, leaf)));
        }
        None
    }

    /// The struct-of-arrays name of `entry` when it names a field of an element of an array of bundles: the subscripts of the
    /// element move after the field's path (`Top.lanes[1].a` is `Top.lanes.a[1]`, `Top.tx[1].bits[0]` is `Top.tx.bits[1][0]`).
    /// The subscripts of the instances the path goes through (`Top.cells[0]`, `Top.Cell#[0]`) stay where they are. `None` when no
    /// subscript of `entry` is followed by a field.
    pub(crate) fn field_first(ir: &Ir, top: &str, entry: &str) -> Option<String> {
        let instance = |path: &str| [path.to_string(), format!("{top}.{path}")].iter().any(|path| ir.instance_at(path).is_some() || ir.operator_at(path).is_some());
        let below = entry.rmatch_indices('.').map(|(dot, _)| dot).find(|dot| instance(&entry[..*dot])).unwrap_or(0);
        let (base, rest) = entry.split_at(below + entry[below..].find('[')?);
        let mut end = 0;
        while rest[end..].starts_with('[') {
            end += rest[end..].find(']')? + 1;
        }
        let (subscripts, after) = rest.split_at(end);
        let after = after.strip_prefix('.')?;
        let (field, tail) = after.split_at(after.find('[').unwrap_or(after.len()));
        Some(format!("{base}.{field}{subscripts}{tail}"))
    }

    /// Why `entry` names no node when it is an array of nodes with subscripts none of its nodes has: the elements there are.
    fn absent_node(ir: &Ir, top: &str, entry: &str) -> Option<String> {
        const LISTED: usize = 8;
        for path in [entry.to_string(), format!("{top}.{entry}")] {
            let Some(base) = path.ends_with(']').then(|| path.rsplit_once('.')).flatten().and_then(|(instance, name)| Some((instance, name.split_once('[')?.0))) else { continue };
            let Some(found) = ir.instance_at(base.0) else { continue };
            let Some(array) = found.body().node_arrays().iter().find(|array| array.name == base.1) else { continue };
            let nodes = found.body().nodes().iter().skip(array.first as usize).take(array.count as usize);
            let held: Vec<&str> = nodes.filter_map(|node| node.name.strip_prefix(base.1)).collect();
            let more = if held.len() > LISTED { format!(" and {} more", held.len() - LISTED) } else { String::new() };
            return Some(format!("the array of nodes `{}.{}` has the elements {}{more}", base.0, base.1, held[..held.len().min(LISTED)].join(", ")));
        }
        None
    }

    /// The names of the elements of the net `net` when it is an array of carriers a generation made with a gap (Part III §8.2.7).
    pub(crate) fn gapped<'ir>(net: &piperine_ir::NetHandle<'ir>) -> Option<&'ir piperine_ir::ElementNames> {
        let (declared, carrier) = Probe::declaration(net)?;
        declared.body().element_names(&carrier.name).filter(|names| names.held.is_some())
    }

    /// The probe of the leaf `leaf` of the net `net`, a generated array whose elements are named by `names`: the iteration's
    /// indexes, then what follows inside the element. `E0801` naming the elements there are for one there is not.
    fn gapped_element(ir: &Ir, entry: &str, net: &piperine_ir::NetHandle<'_>, names: &piperine_ir::ElementNames, leaf: &str) -> Result<Probe, Failure> {
        let mut rest = leaf;
        let mut indexes = Vec::with_capacity(names.lengths.len());
        while indexes.len() < names.lengths.len()
            && let Some((index, after)) = rest.strip_prefix('[').and_then(|open| open.split_once(']'))
        {
            let Ok(index) = index.parse::<u64>() else { break };
            indexes.push(index);
            rest = after;
        }
        let Some(stored) = names.stored(&indexes) else {
            return Err(Probe::nothing(entry, &format!("the generated array `{}` has {}", net.path(), Probe::elements_text(names))));
        };
        let ty = Probe::net_type(net);
        let held = format!("[{stored}]{rest}");
        if CellShape::of(ir, &ty).is_some_and(|shape| !shape.can_hold_leaf(&held)) {
            return Err(Probe::nothing(entry, &format!("the value of `{}` has no leaf `{leaf}`", net.path())));
        }
        let written = if leaf.starts_with('[') { format!("{}{leaf}", net.path()) } else { format!("{}.{leaf}", net.path()) };
        Ok(Probe::of_net(ir, &ty, net.path().to_string(), Some(held)).written_as(written))
    }

    /// The elements `names` names, as a refusal lists them: `the elements [0], [2]`, the first eight of a longer list.
    fn elements_text(names: &piperine_ir::ElementNames) -> String {
        const LISTED: usize = 8;
        let count = names.held.as_ref().map_or(0, Vec::len);
        let listed: Vec<String> = Probe::subscripts(names).take(LISTED).collect();
        let more = if count > LISTED { format!(" and {} more", count - LISTED) } else { String::new() };
        format!("the elements {}{more}", listed.join(", "))
    }

    /// The subscripts of every element `names` names, in order: `[0]`, `[2]`, or `[1][0]` for a nested array.
    fn subscripts(names: &piperine_ir::ElementNames) -> impl Iterator<Item = String> + '_ {
        (0..names.held.as_ref().map_or(0, |held| held.len() as u64)).filter_map(|stored| names.indexes(stored)).map(|indexes| indexes.iter().map(|index| format!("[{index}]")).collect())
    }

    /// The instance that declares the net `net` and the carrier it is there.
    pub(crate) fn declaration<'ir>(net: &piperine_ir::NetHandle<'ir>) -> Option<(piperine_ir::InstanceHandle<'ir>, &'ir piperine_ir::Carrier)> {
        let declared = net.declared_by();
        let carrier = declared.body().carriers().get(net.carrier_position()?)?;
        Some((declared, carrier))
    }

    /// This probe with its column named `written`: a node's path, a net leaf's written name; any other probe as it is.
    fn written_as(self, written: String) -> Probe {
        match self {
            Probe::Node { id, minus, .. } => Probe::Node { path: written, id, minus },
            Probe::Shaped { path, shape, leaf, .. } => Probe::Shaped { path, shape, leaf, written: Some(written) },
            other => other,
        }
    }

    /// The probes `entry` names: one, or for the name of an array of nodes (`Top.bl`) one per node, `Top.bl[0]` to
    /// `Top.bl[K-1]`, each its own column; a generated array of carriers with a gap one per element it has. The name of an array of
    /// resolved carriers, or of a row of one, is one per element too: each is a net of its own (§5.1.8, §5.2.1).
    pub fn resolve_all(ir: &Ir, top: &str, entry: &str) -> Result<Vec<Probe>, Failure> {
        for path in [entry.to_string(), format!("{top}.{entry}")] {
            // the name may hold dots of its own (a hoisted placement's array is `p.none` in the body of `Top`), so every
            // split of the path into an instance and a name is tried, the longest instance first
            for (dot, _) in path.rmatch_indices('.') {
                let (instance, name) = (&path[..dot], &path[dot + 1..]);
                let Some(found) = ir.instance_at(instance) else { continue };
                if found.body().empty_arrays().iter().any(|a| a.name == name) {
                    return Ok(vec![Probe::Empty { path }]);
                }
                if let Some(array) = found.body().node_arrays().iter().find(|a| a.name == name) {
                    // `path[k]`, or `path[r][c]` for a nested array: the subscripts the element's own name ends with
                    let elements = found.body().nodes().iter().skip(array.first as usize).take(array.count as usize);
                    return elements.filter_map(|node| node.name.strip_prefix(name)).map(|subscripts| Probe::resolve(ir, top, &format!("{path}{subscripts}"))).collect();
                }
                // a generated array with a gap has no value as a whole: one column for each element there is
                if let Some(names) = found.body().element_names(name).filter(|names| names.held.is_some()) {
                    return Probe::subscripts(names).map(|subscripts| Probe::resolve(ir, top, &format!("{path}{subscripts}"))).collect();
                }
                let elements = Probe::separate_elements(found.body().carriers(), name);
                if !elements.is_empty() {
                    return elements.iter().map(|subscripts| Probe::resolve(ir, top, &format!("{path}{subscripts}"))).collect();
                }
                let elements = Probe::signal_elements(found.body(), name);
                if !elements.is_empty() {
                    return elements.into_iter().map(|element| Probe::resolve(ir, top, &format!("{instance}.{element}"))).collect();
                }
            }
        }
        Probe::resolve(ir, top, entry).map(|probe| vec![probe]).or_else(|refused| {
            // a row of an array has no value as a whole either
            let row = Probe::row(ir, top, entry);
            if row.is_empty() {
                return Err(refused);
            }
            row.iter().map(|subscripts| Probe::resolve(ir, top, &format!("{entry}{subscripts}"))).collect()
        })
    }

    /// The subscripts that name each element of the row of an array `entry` names, after what `entry` writes: `[0]`, `[1]` for
    /// `x[1]` of a nested array, for the same row of one field of an array of bundles (`lanes[1].bits`), and for a port that is
    /// given a row. None when `entry` names no row.
    fn row(ir: &Ir, top: &str, entry: &str) -> Vec<String> {
        for path in [entry.to_string(), format!("{top}.{entry}")] {
            let below = Probe::elements_below(ir, &path);
            if !below.is_empty() {
                return below;
            }
            match PortPath::target(ir, &path) {
                Some(PortTarget::Elements(subscripts)) => return subscripts,
                // the row of an array handed down whole is the row of the net
                Some(PortTarget::Net(net)) if net != path => return Probe::row(ir, top, &net),
                _ => {}
            }
        }
        Probe::field_first(ir, top, entry).map(|field_first| Probe::row(ir, top, &field_first)).unwrap_or_default()
    }

    /// The subscripts that name each element below `path`, a full path that ends with a subscript: of the net of an array of
    /// carriers, or of the elements that are each a node, a resolved carrier or a signal of their own.
    fn elements_below(ir: &Ir, path: &str) -> Vec<String> {
        if !path.ends_with(']') {
            return Vec::new();
        }
        if let Some((net, leaf)) = Probe::leaf_of(ir, path).filter(|(net, _)| !Probe::is_internal(net)) {
            let held: Vec<String> = match Probe::gapped(&net) {
                Some(names) => Probe::subscripts(names).filter_map(|subscripts| subscripts.strip_prefix(leaf.as_str()).map(str::to_string)).filter(|rest| !rest.is_empty()).collect(),
                None => CellShape::of(ir, &Probe::net_type(&net)).map(|shape| shape.elements_below(&leaf)).unwrap_or_default(),
            };
            if !held.is_empty() {
                return held;
            }
        }
        let mut separate = path.rmatch_indices('.').filter_map(|(dot, _)| Some(Probe::separate_below(ir.instance_at(&path[..dot])?.body(), &path[dot + 1..])));
        separate.find(|below| !below.is_empty()).unwrap_or_default()
    }

    /// The subscripts that follow `row` in the names of the nodes, the resolved carriers and the signals of `body`, in order.
    fn separate_below(body: piperine_ir::Body<'_>, row: &str) -> Vec<String> {
        let below = |name: &str| name.strip_prefix(row).filter(|rest| rest.starts_with('[') && !rest.contains('.')).map(str::to_string);
        let mut found: Vec<String> = body.nodes().iter().filter_map(|node| below(&node.name)).collect();
        found.extend(body.observables().iter().filter(|value| value.signal_nature().is_some()).filter_map(|value| below(&value.name)));
        found.extend(Probe::separate_elements(body.carriers(), row).into_iter().map(str::to_string));
        found.sort_by_key(|subscripts| Probe::element_indexes(subscripts));
        found
    }

    /// The names of the elements of the array of signals `name` of `body`, in order, when one of them is an explicit node (Part II §6
    /// rule 19): the body holds no run of nodes for such an array, but a node or an expression for each element. Empty otherwise.
    fn signal_elements<'ir>(body: piperine_ir::Body<'ir>, name: &str) -> Vec<&'ir str> {
        let is_element = |named: &&'ir str| named.strip_prefix(name).is_some_and(|rest| rest.starts_with('['));
        let explicit = body.observables().iter().filter(|value| value.signal_nature().is_some()).map(|value| value.name.as_str());
        let mut elements: Vec<&'ir str> = explicit.filter(is_element).collect();
        if !elements.is_empty() {
            elements.extend(body.nodes().iter().map(|node| node.name.as_str()).filter(is_element));
            elements.sort_by_key(|element| Probe::element_indexes(element));
        }
        elements
    }

    /// Puts the elements of each array among `names`, which one declaration gives, in the order of their indexes, and the arrays (one for
    /// each placement of the module that declares it) in the order each is first named.
    fn order_elements(names: &mut [(&piperine_ir::IrOrigin, &str)]) {
        let array = |name: &str| name.split('[').next().unwrap_or(name).to_string();
        let mut first = std::collections::BTreeMap::new();
        for (place, (_, name)) in names.iter().enumerate() {
            first.entry(array(name)).or_insert(place);
        }
        names.sort_by_key(|(_, name)| (first.get(&array(name)).copied(), Probe::element_indexes(name)));
    }

    /// The indexes written in the name of an element: `[1, 0]` of `q[1][0]`; none for a name that is no element.
    pub(crate) fn element_indexes(name: &str) -> Vec<u64> {
        name.split('[').skip(1).filter_map(|index| index.split(']').next()?.parse().ok()).collect()
    }

    /// The subscripts of the carriers that are the elements of the array of resolved carriers `name`, in order: `[0]`, `[1]`, …;
    /// none when `name` is no such array.
    fn separate_elements<'carriers>(carriers: &'carriers [piperine_ir::Carrier], name: &str) -> Vec<&'carriers str> {
        carriers
            .iter()
            .filter(|carrier| matches!(carrier.role, piperine_ir::CarrierRole::Resolved { .. }))
            .filter_map(|carrier| carrier.name.strip_prefix(name))
            .filter(|after| after.starts_with('[') && !after.contains('.'))
            .collect()
    }

    /// Whether `net` is the net of a carrier the elaborator made for its own use (`CarrierRole::Internal`): a host never
    /// names it.
    pub(crate) fn is_internal(net: &piperine_ir::NetHandle<'_>) -> bool {
        Probe::declaration(net).is_some_and(|(_, carrier)| carrier.role == piperine_ir::CarrierRole::Internal)
    }

    /// The type a net holds as a host reads it: its carrier's type, and for the net of an array of carriers the array of
    /// them, every element in order (`Top.lines` is `[false, true, ..]`, `Top.lines[3]` its leaf), one level inside another for a
    /// nested array (`Top.grid[1][0]`). The elements of an array with a gap stand one after another.
    pub(crate) fn net_type(net: &piperine_ir::NetHandle<'_>) -> ValueType {
        let element = net.value_type().clone();
        let Some((declared, carrier)) = Probe::declaration(net) else { return element };
        let Some(count) = carrier.count else { return element };
        match declared.body().element_names(&carrier.name).filter(|names| names.held.is_none()) {
            Some(names) => names.lengths.iter().rev().fold(element, |inner, length| ValueType::Array(Box::new(inner), *length)),
            None => ValueType::Array(Box::new(element), count),
        }
    }

    /// The place, in the net of an array of carriers, of the one its subscripts `leaf` name (`[2]`, `[1][0]` of a nested array):
    /// `None` for the net of one carrier, for an element there is not and for a part of an element.
    pub(crate) fn element_place(net: &piperine_ir::NetHandle<'_>, leaf: &str) -> Option<u64> {
        let (declared, carrier) = Probe::declaration(net)?;
        let count = carrier.count?;
        let inner = leaf.strip_prefix('[')?.strip_suffix(']')?;
        let indexes: Vec<u64> = inner.split("][").map(|index| index.trim().parse().ok()).collect::<Option<_>>()?;
        let place = match declared.body().element_names(&carrier.name) {
            Some(names) => names.stored(&indexes)?,
            None => *indexes.first().filter(|_| indexes.len() == 1)?,
        };
        (place < count).then_some(place)
    }

    /// The probe of the discrete net `path` of type `ty`: a plain one for a scalar, a shaped one for an
    /// enum, a tuple, an array, a struct or an `Option`, which reads its parts and an enum's variant name.
    fn of_net(ir: &Ir, ty: &ValueType, path: String, leaf: Option<String>) -> Probe {
        let scalar = matches!(ty, ValueType::Bool | ValueType::F64 | ValueType::UnsignedInteger(_) | ValueType::Integer(_));
        match CellShape::of(ir, ty) {
            Some(shape) if !scalar => Probe::Shaped { path, shape, leaf, written: None },
            _ => Probe::Net { value_type: ir.carried(ty), path, written: None },
        }
    }

    /// The net a path names with a leaf after it: `Top.st.n` is the leaf `n` of the net `Top.st`,
    /// `Top.v[2]` the leaf `[2]` of `Top.v`, `Top.pin[1].level` the leaf `level` of the element `Top.pin[1]` of an array of
    /// resolved carriers, a net of its own. The longest net path wins.
    pub(crate) fn leaf_of<'ir>(ir: &'ir Ir, entry: &str) -> Option<(piperine_ir::NetHandle<'ir>, String)> {
        entry.rmatch_indices(['.', '[']).find_map(|(at, mark)| {
            let leaf = if mark == "[" { &entry[at..] } else { &entry[at + 1..] };
            Some((ir.net_at(&entry[..at])?, leaf.to_string()))
        })
    }

    /// The cell of an array of no element: `[]` at every row.
    pub(crate) fn empty_array() -> TableCell {
        TableCell::Composite(Box::new(crate::composite::CompositeCell::Array(Vec::new())))
    }

    /// The value a shaped probe shows from the bytes of its net: the whole value, or the one leaf.
    pub(crate) fn shown(shape: &CellShape, leaf: Option<&str>, bytes: &[u8]) -> Result<TableCell, Failure> {
        // of an array, an element asked for is decoded alone
        let part = ArrayPart::of(shape, leaf);
        let value = match part.within(bytes) {
            Some(read) => part.shape.decode(read)?,
            None => shape.decode(bytes)?,
        };
        let (shape, asked) = (part.shape.as_ref(), leaf);
        match (part.leaf.as_deref(), value) {
            (None, value) => Ok(value),
            // a leaf of a variant the value does not hold, or the `value` of an absent `Option`, is the absent cell at this row
            (Some(leaf), TableCell::Composite(whole)) => match whole.leaf(leaf) {
                Some(cell) => Ok(cell),
                None if shape.can_hold_leaf(leaf) => Ok(TableCell::Absent),
                None => Err(Failure::Backend(format!("the value has no leaf `{}`", asked.unwrap_or(leaf)))),
            },
            (Some(leaf), other) => (leaf.is_empty()).then_some(other).ok_or_else(|| Failure::Backend(format!("the value has no leaf `{}`", asked.unwrap_or(leaf)))),
        }
    }

    /// The most elements an array of carriers has for the default table to show it. A column of an array holds every
    /// element at every row, and an array costs what is written, not what it declares (§5.1.8).
    const MOST_DEFAULT_ELEMENTS: u64 = 1024;

    /// The top's own signals and ports, in declaration order: its nodes and its discrete
    /// carriers, never a child's nor an item of an anonymous instance (§21 rule 3), and no array of more than
    /// [`Probe::MOST_DEFAULT_ELEMENTS`] carriers, which [`Probe::defaults_left_out`] names.
    pub fn defaults(ir: &Ir, top: &str) -> Vec<Probe> {
        let Some(instance) = ir.instance_at(top) else { return Vec::new() };
        let body = instance.body();
        // a node reached into a child is the child's: what a `let` of the child holds, read by the top, has a name the elaborator made
        let own = body.nodes().iter().filter(|node| node.role != piperine_ir::NodeRole::Reached);
        let mut declared: Vec<(&piperine_ir::IrOrigin, &str)> = own.map(|n| (&n.origin, n.name.as_str())).collect();
        // a carrier the elaborator made for its own use is no name of the source (`CarrierRole::Internal`)
        declared.extend(body.carriers().iter().filter(|c| c.role != piperine_ir::CarrierRole::Internal && !Probe::is_too_long_for_defaults(c)).map(|c| (&c.origin, c.name.as_str())));
        // an explicit node is a signal of the source, though the body holds no node for it (Part II §6 rule 19)
        declared.extend(body.observables().iter().filter(|value| value.signal_nature().is_some()).map(|value| (&value.origin, value.name.as_str())));
        declared.retain(|(_, name)| !InstancePathComponent::is_anonymous_in(name));
        declared.sort_by_key(|(o, _)| (o.file.clone(), o.line, o.column));
        // the elements of an array share a declaration: they stand in the order of their indexes, a node and an explicit node alike
        for shared in declared.chunk_by_mut(|(first, _), (second, _)| (&first.file, first.line, first.column) == (&second.file, second.line, second.column)) {
            Probe::order_elements(shared);
        }
        declared
            .into_iter()
            .flat_map(|(_, name)| Probe::resolve_all(ir, top, name).unwrap_or_default())
            .collect()
    }

    /// What a run whose request names no probe says of each array the default table of `top` leaves out: the array, its length
    /// and how to print it.
    pub(crate) fn defaults_left_out(ir: &Ir, top: &str) -> Vec<String> {
        let Some(instance) = ir.instance_at(top) else { return Vec::new() };
        let carriers = instance.body().carriers().iter();
        carriers
            .filter(|carrier| carrier.role != piperine_ir::CarrierRole::Internal && Probe::is_too_long_for_defaults(carrier))
            .map(|carrier| {
                let path = format!("{}.{}", instance.path(), carrier.name);
                let (count, most) = (carrier.count.unwrap_or_default(), Probe::MOST_DEFAULT_ELEMENTS);
                format!("warning: the default table leaves out `{path}`, an array of {count} elements (more than {most}): name it, or an element of it, with `print`")
            })
            .collect()
    }

    /// What a probe that shows whole an array of more carriers than the default table does, with a float in each, shows: its path
    /// and length. `None` for any other probe.
    pub(crate) fn long_array_of_reals(&self, ir: &Ir) -> Option<String> {
        let Probe::Shaped { path, leaf: None, shape, .. } = self else { return None };
        let net = ir.net_at(path)?;
        let (_, carrier) = Probe::declaration(&net)?;
        let long = Probe::is_too_long_for_defaults(carrier) && shape.holds_float();
        long.then(|| format!("`{path}`, an array of {} elements (more than {}),", carrier.count.unwrap_or_default(), Probe::MOST_DEFAULT_ELEMENTS))
    }

    /// Whether `carrier` is an array of more carriers than the default table shows.
    fn is_too_long_for_defaults(carrier: &piperine_ir::Carrier) -> bool {
        carrier.count.is_some_and(|count| count > Probe::MOST_DEFAULT_ELEMENTS)
    }

    /// The probe of the `str` param `param` of `instance` at `path`: the text it was bound to.
    fn text_param(ir: &Ir, instance: &piperine_ir::InstanceHandle<'_>, param: &str, path: String) -> Result<Probe, Failure> {
        let bound = instance.body().params().iter().position(|p| p.name == param).and_then(|i| instance.param(i));
        Probe::text_constant(ir, bound, path)
    }

    /// The probe of the `str` param `path`, which holds `bound`, the index of its text in the design's table.
    fn text_constant(ir: &Ir, bound: Option<&piperine_ir::TypeConstant>, path: String) -> Result<Probe, Failure> {
        let text = match bound {
            Some(piperine_ir::TypeConstant::Integer(index)) => usize::try_from(*index).ok().and_then(|index| ir.texts().get(index)),
            _ => None,
        };
        let Some(text) = text else { return Err(Failure::Backend(format!("the `str` param `{path}` holds no text of the design"))) };
        Ok(Probe::Constant { path, cell: TableCell::Text(text.clone()) })
    }

    /// Whether this is an analog signal, which has a value at every step of the continuous side and a Fourier table: a node,
    /// a flow, or an `f64` operating-point variable. A discrete net and a param are not.
    pub(crate) fn is_analog_signal(&self) -> bool {
        matches!(self, Probe::Node { .. } | Probe::Flow { .. } | Probe::Current { .. } | Probe::OperatingPointVariable { value_type: ValueType::F64, shape: None, .. })
    }

    /// Whether this is an operating-point variable whose value a small-signal analysis holds as it is: any but an explicit node.
    pub(crate) fn is_held_variable(&self) -> bool {
        matches!(self, Probe::OperatingPointVariable { is_signal: false, .. })
    }

    /// Whether this is the potential of an explicit node.
    pub(crate) fn is_explicit_node(&self) -> bool {
        matches!(self, Probe::OperatingPointVariable { is_signal: true, .. })
    }

    /// Why an `ac` run prints no column of this probe: a discrete net or a param has no phasor (`E0801`); `None` for
    /// anything it prints.
    pub(crate) fn without_phasor(&self) -> Option<Failure> {
        let (Probe::Net { path, .. } | Probe::Param { path, .. } | Probe::Shaped { path, .. } | Probe::Empty { path } | Probe::Constant { path, .. }) = self else { return None };
        let message = format!("`{path}` is a discrete net or a param: an `ac` run prints nodes and flows, which have a phasor");
        Some(Failure::Host { code: "E0801", message })
    }

    /// Why a `noise` run prints no column of this probe, which `entry` of `print` names: it prints its densities and
    /// operating-point variables only (`P0010`); `None` for an operating-point variable.
    pub(crate) fn outside_noise(&self, entry: &str) -> Option<Failure> {
        if self.is_held_variable() {
            return None;
        }
        let message = format!("`{entry}` is named by `print`, but a `noise` run prints its densities and operating-point variables only: name what to measure as `output`");
        Some(Failure::Host { code: "P0010", message })
    }

    /// Why a `sens` run prints no column of this probe: it differentiates a node, an explicit one included, or a flow (`P0010`);
    /// `None` for one of them.
    pub(crate) fn without_derivative(&self) -> Option<Failure> {
        if matches!(self, Probe::Node { .. } | Probe::Flow { .. } | Probe::Current { .. }) || self.is_explicit_node() {
            return None;
        }
        let path = self.label();
        let message = format!("`{path}` is a discrete net, a param or an operating-point variable: a `sens` run differentiates nodes and flows, not a discrete value");
        Some(Failure::Host { code: "P0010", message })
    }

    /// Why a run of `analysis` prints no column of this probe, which `entry` names; `None` for one it prints. The analyses whose
    /// table is no list of signals (`tf`, `pz`, `sp`) judge the `print` of the request themselves.
    pub(crate) fn outside(&self, analysis: &RequestAnalysis, entry: &str) -> Option<Failure> {
        match analysis {
            RequestAnalysis::Ac { .. } => self.without_phasor(),
            RequestAnalysis::Noise { .. } => self.outside_noise(entry),
            RequestAnalysis::Sensitivity { .. } => self.without_derivative(),
            RequestAnalysis::Op
            | RequestAnalysis::Dc { .. }
            | RequestAnalysis::Transient { .. }
            | RequestAnalysis::Pss { .. }
            | RequestAnalysis::Tf { .. }
            | RequestAnalysis::Pz { .. }
            | RequestAnalysis::Sp { .. } => None,
        }
    }

    /// Those of `defaults`, the signals of the top, that a run of `analysis` with no `print` gives: every one it can print, and
    /// none where the table is no list of signals.
    pub(crate) fn printed_by_default(analysis: &RequestAnalysis, defaults: Vec<Probe>) -> Vec<Probe> {
        if !analysis.prints_signals() {
            return Vec::new();
        }
        defaults.into_iter().filter(|probe| probe.outside(analysis, &probe.label()).is_none()).collect()
    }

    /// The column's name: the full path, `i(<full instance path>)` for a flow.
    pub fn label(&self) -> String {
        match self {
            Probe::Shaped { written: Some(written), .. } | Probe::Net { written: Some(written), .. } => written.clone(),
            Probe::Node { path, .. } | Probe::Net { path, .. } | Probe::Param { path, .. } | Probe::Empty { path } | Probe::Constant { path, .. } | Probe::OperatingPointVariable { path, .. } => path.clone(),
            Probe::Shaped { path, leaf: None, .. } => path.clone(),
            Probe::Shaped { path, leaf: Some(leaf), .. } => if leaf.starts_with('[') { format!("{path}{leaf}") } else { format!("{path}.{leaf}") },
            Probe::Current { path, .. } => format!("i({path})"),
            Probe::Flow { instance, .. } => format!("i({instance})"),
        }
    }

    /// Where this probe's value sits in a run of `circuit`: a node or a flow to its index in the
    /// solution, a discrete net to its id in the digital plan. A probe with neither is a
    /// `Failure::Backend` naming its label, before any step.
    pub fn column(&self, circuit: &CircuitInstance) -> Result<Column, Failure> {
        self.column_in(circuit, circuit.bound().digital.plan())
    }

    /// [`Probe::column`] with the digital plan given: a live transient holds the engine, and its plan, outside the circuit
    /// (`Session::digital_plan`).
    pub(crate) fn column_in(&self, circuit: &CircuitInstance, plan: &DigitalPlan) -> Result<Column, Failure> {
        let none = |why: &str| Failure::Backend(format!("`{}` has no value in the circuit: {why}", self.label()));
        match self {
            Probe::Node { .. } if self.is_ground() => Ok(Column::Constant { cell: TableCell::Real(0.0) }),
            Probe::Node { id, minus, .. } => {
                let place = |node: &NodeIdentifier| {
                    if node.is_ground() {
                        return Ok(None);
                    }
                    let found = Probe::unknown(circuit, AnalogVariable::Node(node.clone())).ok_or_else(|| none("no unknown of the solution is that node"))?;
                    Ok(Some(found))
                };
                Ok(Column::Unknown { index: place(id)?, minus: minus.as_ref().map(place).transpose()?.flatten() })
            }
            Probe::Flow { branch, .. } => Probe::unknown(circuit, AnalogVariable::Branch(branch.clone())).map(|index| Column::Unknown { index: Some(index), minus: None }).ok_or_else(|| none("no unknown of the solution is that branch current")),
            Probe::Current { .. } => {
                let (mut unknowns, mut terms) = (Vec::new(), Vec::new());
                for part in self.current_parts(circuit)? {
                    match part.source {
                        FlowOrigin::Unknown(branch) => unknowns.push((part.negated, Probe::unknown(circuit, AnalogVariable::Branch(branch)).ok_or_else(|| none("no unknown of the solution is that branch current"))?)),
                        FlowOrigin::Terms { instance, terms: names } => terms.extend(names.into_iter().map(|term| (part.negated, FlowTerm { instance: instance.clone(), term }))),
                    }
                }
                Ok(Column::Current { unknowns, terms })
            }
            Probe::Empty { .. } => Ok(Column::Empty),
            Probe::Constant { cell, .. } => Ok(Column::Constant { cell: cell.clone() }),
            Probe::OperatingPointVariable { instance, name, value_type, shape, .. } => Ok(Column::Variable { instance: instance.clone(), name: name.clone(), value_type: value_type.clone(), shape: shape.clone() }),
            Probe::Shaped { path, shape, leaf, .. } => {
                let at = plan.net_by_name(path).ok_or_else(|| none("no net of the digital plan has that path"))?.0;
                if plan.element_count(DigitalNetId(at)) > 0 {
                    return Ok(Column::Array { id: at, path: path.clone(), shape: shape.clone(), leaf: leaf.clone() });
                }
                Ok(Column::Shaped { id: at, path: path.clone(), shape: shape.clone(), leaf: leaf.clone() })
            }
            Probe::Net { path, value_type: ty, .. } | Probe::Param { path, value_type: ty } => {
                let at = plan.net_by_name(path).ok_or_else(|| none("no net of the digital plan has that path"))?.0;
                Ok(if matches!(self, Probe::Param { .. }) { Column::Param { id: at, path: path.clone(), value_type: ty.clone() } } else { Column::Net { id: at, path: path.clone(), value_type: ty.clone() } })
            }
        }
    }

    /// [`Probe::column`], a param the circuit has no net for read from `held`.
    pub fn column_with(&self, circuit: &CircuitInstance, held: &[Held]) -> Result<Column, Failure> {
        self.column_with_in(circuit, circuit.bound().digital.plan(), held)
    }

    /// [`Probe::column_with`] with the digital plan given, as [`Probe::column_in`] takes it.
    pub(crate) fn column_with_in(&self, circuit: &CircuitInstance, plan: &DigitalPlan, held: &[Held]) -> Result<Column, Failure> {
        let found = match self {
            Probe::Param { path, .. } => held.iter().find(|h| h.path == *path),
            Probe::Shaped { path, leaf, .. } => held.iter().find(|h| h.shows(path, leaf.as_deref())),
            _ => None,
        };
        match found {
            Some(found) => Ok(Column::Held { held: found.clone() }),
            None => self.column_in(circuit, plan),
        }
    }

    /// The parts of a `Probe::Current` as `circuit` has them: each branch unknown, and of each term part the flow, the charge or
    /// both, those its device has (a resistor has no charge, a capacitor no flow, a diode both), a branch with neither carrying
    /// none. Asking the solver for a term the device does not have is an error, so a run asks for these. Empty for a probe of any
    /// other kind; `E0801` when no part is left.
    pub(crate) fn current_parts(&self, circuit: &CircuitInstance) -> Result<Vec<FlowPart>, Failure> {
        let Probe::Current { parts, .. } = self else { return Ok(Vec::new()) };
        let mut held = Vec::with_capacity(parts.len());
        for part in parts {
            let source = match &part.source {
                FlowOrigin::Unknown(branch) => FlowOrigin::Unknown(branch.clone()),
                FlowOrigin::Terms { instance, terms } => {
                    let (declared, _) = circuit.bound().analog.observable_names(instance).ok_or_else(|| Failure::Backend(format!("the circuit has no instance `{instance}`")))?;
                    let found: Vec<String> = terms.iter().filter(|name| declared.contains(&name.as_str())).cloned().collect();
                    if found.is_empty() {
                        continue;
                    }
                    FlowOrigin::Terms { instance: instance.clone(), terms: found }
                }
            };
            held.push(FlowPart { negated: part.negated, source });
        }
        if held.is_empty() {
            return Err(Probe::nothing(&self.label(), "no branch of it has a flow or a charge"));
        }
        Ok(held)
    }

    /// The names the terms of the current of the branch `branch` of a body can have: its flow and its charge.
    fn flow_term_names(branch: usize) -> Vec<String> {
        vec![format!("b{branch}.flow"), format!("b{branch}.charge")]
    }

    /// The terms of [`Probe::current_parts`], which the solver is asked for: empty for a probe of any other kind.
    pub(crate) fn flow_outputs(&self, circuit: &CircuitInstance) -> Result<Vec<FlowTerm>, Failure> {
        let asked = |part: FlowPart| match part.source {
            FlowOrigin::Terms { instance, terms } => terms.into_iter().map(|term| FlowTerm { instance: instance.clone(), term }).collect(),
            FlowOrigin::Unknown(_) => Vec::new(),
        };
        Ok(self.current_parts(circuit)?.into_iter().flat_map(asked).collect())
    }

    /// Whether this is a current with a part read from terms, which a run is asked for.
    pub(crate) fn has_flow_terms(&self) -> bool {
        matches!(self, Probe::Current { parts, .. } if parts.iter().any(|part| matches!(part.source, FlowOrigin::Terms { .. })))
    }

    /// The value of this `Probe::Current`: the flows `term` gives of `terms`, which [`Probe::flow_outputs`] gave, and the branch
    /// unknowns `unknown` reads, added up with their signs. `None` when one is missing, never a partial sum.
    pub(crate) fn sum_of_flows<T: std::ops::Neg<Output = T> + std::iter::Sum>(&self, terms: &[FlowTerm], term: impl Fn(&FlowTerm) -> Option<T>, unknown: impl Fn(&BranchIdentifier) -> Option<T>) -> Option<T> {
        let Probe::Current { parts, .. } = self else { return None };
        let signed = |negated: bool, value: T| if negated { -value } else { value };
        let takes_off = |asked: &FlowTerm| parts.iter().any(|part| part.negated && matches!(&part.source, FlowOrigin::Terms { instance, terms } if *instance == asked.instance && terms.contains(&asked.term)));
        let read = terms.iter().map(|asked| term(asked).map(|value| signed(takes_off(asked), value)));
        let solved = parts.iter().filter_map(|part| match &part.source {
            FlowOrigin::Unknown(branch) => Some(unknown(branch).map(|value| signed(part.negated, value))),
            FlowOrigin::Terms { .. } => None,
        });
        read.chain(solved).sum()
    }

    /// The terms a small-signal analysis is asked for to give the phasor of this probe, which add up to it: [`Probe::flow_outputs`],
    /// and the readout of an explicit node. Empty for a probe that is an unknown of the solution or that has no phasor.
    pub(crate) fn phasor_outputs(&self, circuit: &CircuitInstance) -> Result<Vec<FlowTerm>, Failure> {
        match self {
            Probe::OperatingPointVariable { instance, name, is_signal: true, .. } => Ok(vec![FlowTerm { instance: instance.clone(), term: BodyPlan::signal_term(name) }]),
            _ => self.flow_outputs(circuit),
        }
    }

    /// What `probes` read of the analog solve of `circuit`: the flows of the branches and the flow terms they name.
    pub(crate) fn host_reads<'p>(probes: impl IntoIterator<Item = &'p Probe>, circuit: &CircuitInstance) -> Result<HostReads, Failure> {
        let mut reads = HostReads::default();
        for probe in probes {
            if let Probe::Flow { branch, .. } = probe {
                reads.flows.push(branch.clone());
            }
            reads.flows.extend(probe.current_parts(circuit)?.into_iter().filter_map(|part| match part.source {
                FlowOrigin::Unknown(branch) => Some(branch),
                FlowOrigin::Terms { .. } => None,
            }));
            reads.terms.extend(probe.flow_outputs(circuit)?.into_iter().map(|flow| (flow.instance, flow.term)));
        }
        Ok(reads)
    }

    /// Resolves an analog variable to its circuit unknown column, if present.
    fn unknown(circuit: &CircuitInstance, variable: AnalogVariable) -> Option<usize> {
        circuit.netlist().reference_for(&variable)?.index()
    }

    /// The branch whose flow is the current of the instance `holder`, which `entry` names `name`, as `i(source)` and the input of a
    /// transfer analysis read it (Part III 8.3): the one branch it is sought among, a potential, switch or flow one. `E0801` for
    /// none, and for several, naming each by its ends.
    fn source_flow(entry: &str, name: &str, holder: &SourceHolder<'_>) -> Result<SourceFlow, Failure> {
        match holder.branches_to_read().as_slice() {
            [(index, only)] => Ok(SourceFlow { branch: *index, private: only.kind != BranchKind::Flow }),
            [] => Err(Probe::nothing(entry, "the instance has no potential branch and no flow contribution, so no flow to read")),
            several => {
                let forms: Vec<String> = several.iter().filter_map(|(_, branch)| holder.written_form(name, branch)).collect();
                Err(Probe::nothing(entry, &format!("the instance `{}` has more than one branch: name one by its two ends, {}", holder.path, forms.join(" or "))))
            }
        }
    }

    /// The node the terminal `terminal` of the body of `instance` is bound to, as the solver names it (`gnd` for ground). A
    /// terminal the instance does not bind is refused by name (`P0010`), never read as ground.
    pub(crate) fn node_of_terminal(instance: &piperine_ir::InstanceHandle<'_>, terminal: piperine_ir::Terminal) -> Result<NodeIdentifier, Failure> {
        match terminal {
            piperine_ir::Terminal::Ground => Ok(NodeIdentifier::Gnd),
            piperine_ir::Terminal::Node(index) => match instance.binding(index as usize) {
                Some(piperine_ir::NodeRef::Node(node)) => Ok(NodeIdentifier::Anonymous(node.index())),
                Some(piperine_ir::NodeRef::Ground) => Ok(NodeIdentifier::Gnd),
                None => Err(Failure::Host { code: "P0010", message: format!("the instance `{}` has a branch on its node {index}, which it does not bind ({} bound), so no transfer input names it", instance.path(), instance.bindings().len()) }),
            },
            piperine_ir::Terminal::Own(_) => Err(Failure::Host { code: "P0010", message: format!("the instance `{}` has a branch on a terminal of a child, which no transfer input names", instance.path()) }),
        }
    }

    /// Reports why a requested probe cannot be resolved.
    fn nothing(entry: &str, why: &str) -> Failure {
        Failure::Host { code: "E0801", message: format!("`{entry}` names nothing in the design: {why}") }
    }

    /// `E0801` for the path `entry` nothing of `ir` has: why, or that it goes through a placement elaboration pruned.
    fn missing(ir: &Ir, top: &str, entry: &str, why: &str) -> Failure {
        PrunedPlacement::refusal(ir, top, entry).unwrap_or_else(|| Probe::nothing(entry, why))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use piperine_ir::{BodyNode, BodySpec, InstanceSpec, IrBuilder, IrOrigin, IrQuantity, IrReal, NodeRef, NodeRole, Terminal};

    #[test]
    fn a_terminal_the_instance_does_not_bind_is_refused_by_name_never_read_as_ground() {
        // code rule 2: a body node the instance binds to ground is ground; one it does not bind at all (an IR built through the
        // API with fewer bindings than nodes) is `P0010` naming the instance, never the ground node
        let origin = IrOrigin { file: "top.msl".into(), line: 1, column: 1 };
        let mut b = IrBuilder::new();
        let voltage = IrQuantity { name: "Voltage".into(), access: "v".into(), units: "V".into(), abstol: IrReal::new(1e-6) };
        let current = IrQuantity { name: "Current".into(), access: "i".into(), units: "A".into(), abstol: IrReal::new(1e-12) };
        let electrical = b.nature("Electrical", voltage, Some(current));
        let node = |name: &str| BodyNode { name: name.into(), nature: electrical, role: NodeRole::Port, initial_value: None, origin: origin.clone() };
        let body = b.body(BodySpec { name: "Top".into(), origin: origin.clone(), params: vec![], nodes: vec![node("p"), node("n")], branches: vec![], limits: vec![], stimuli: vec![], locals: vec![], analog: None, children: vec![] });
        let top = b.instance(InstanceSpec { path: "Top".into(), name: "Top".into(), body, parent: None, nodes: vec![NodeRef::Ground], params: vec![], origin });
        let ir = b.finish(top);
        let instance = ir.top();
        assert_eq!(Probe::node_of_terminal(&instance, Terminal::Node(0)).expect("node 0 is bound to ground"), NodeIdentifier::Gnd);
        match Probe::node_of_terminal(&instance, Terminal::Node(1)) {
            Err(Failure::Host { code: "P0010", message }) => assert!(message.contains("`Top`") && message.contains("node 1"), "{message}"),
            other => panic!("an unbound node is refused by name: {other:?}"),
        }
    }
}
