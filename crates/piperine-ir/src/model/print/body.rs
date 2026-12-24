//! The `body`, `function` and `instance` sections of the printed tree.

use std::fmt::Write;

use crate::model::{BodyData, BranchKind, HistoryInterpolation, CarrierRole, ChildValue, EventSource, Expression, ExpressionData, FunctionData, InstanceData, NodeRef, ObservableScope, Projection, StartItem, Terminal, UnlistedPlacement};

use super::{PrintPiece, IrPrinter, PrintScope};

impl<'a> IrPrinter<'a> {
    /// One body: its header, then one section per kind of record, in the order the text has always had.
    pub(super) fn body(&mut self, body: &BodyData) {
        let at = self.at(&body.origin);
        let instance = body.instance.as_ref().map(|instance| format!("  instance of {}", instance.item)).unwrap_or_default();
        self.line(0, &format!("body {}{at}{instance}", IrPrinter::name(&body.name)));
        self.external(body);
        let scope = PrintScope { locals: &body.locals, params: &body.params, nodes: &body.nodes, carriers: &body.carriers, streams: &body.streams, session_parameters: &body.session_parameters };
        self.params(scope, body);
        self.signals(body);
        self.branches(scope, body);
        self.sites(scope, body);
        self.observables(scope, body);
        self.unlisted_observables(body);
        self.structure(scope, body);
        self.locals(1, &body.locals);
        self.children(scope, body);
        self.drives(PrintScope { locals: body.locals_of_drives(), ..scope }, body);
        self.events(PrintScope { locals: body.locals_of_drives(), ..scope }, body);
        self.behavior(scope, body);
    }

    /// The `extern` line of an external body: its interface, its library and the model it binds.
    fn external(&mut self, body: &BodyData) {
        let Some(external) = &body.external else { return };
        let model = external.model.as_deref().map(|model| format!(" model {}", IrPrinter::name(model))).unwrap_or_default();
        let at = self.at(&external.origin);
        // the path's own quoted form: a path that is not UTF-8 keeps its bytes escaped, so no two paths print alike
        let library = format!("{:?}", external.library);
        self.line(1, &format!("extern \"{}\" link {library}{model}{at}", external.abi.text()));
    }

    /// The `param` lines: type, default, `where` check and `structural` mark.
    fn params(&mut self, scope: PrintScope<'_>, body: &BodyData) {
        for param in &body.params {
            let mut text = format!("param {}: {}", IrPrinter::name(&param.name), param.value_type);
            if let Some(default) = &param.default {
                let _ = write!(text, " = {default}");
            }
            if let Some(check) = param.check {
                let _ = write!(text, " where {}", self.render(scope, PrintPiece::Expression(check)));
                if let Some(label) = &param.check_label {
                    let _ = write!(text, " judges {}", IrPrinter::name(label));
                }
            }
            if param.structural {
                text.push_str(" structural");
            }
            text.push_str(&self.at(&param.origin));
            self.line(1, &text);
        }
    }

    /// The param `item` of `body` starts at, as its line ends with it; empty for an item with no live start.
    fn start_of(body: &BodyData, item: StartItem) -> String {
        body.live_starts.iter().find(|start| start.item == item).map_or_else(String::new, |start| format!(" init param {}", IrPrinter::param_of(Some(body), start.param)))
    }

    /// The `node`, `carrier` and `stream` lines.
    fn signals(&mut self, body: &BodyData) {
        for (index, node) in body.nodes.iter().enumerate() {
            let nature = self.nature_name(node.nature.index());
            let role = match node.role {
                crate::model::NodeRole::Port => "port",
                crate::model::NodeRole::Signal => "signal",
                crate::model::NodeRole::Reached => "reached",
            };
            let initial_value = node.initial_value.map_or_else(|| Self::start_of(body, StartItem::Node(index as u32)), |r| format!(" init {}", IrPrinter::real(r)));
            let at = self.at(&node.origin);
            self.line(1, &format!("node {}: {nature} {role}{initial_value}{at}", IrPrinter::name(&node.name)));
        }
        for (index, carrier) in body.carriers.iter().enumerate() {
            let role = match &carrier.role {
                CarrierRole::In => "in".to_string(),
                CarrierRole::Out => "out".to_string(),
                CarrierRole::Signal => "signal".to_string(),
                CarrierRole::Reached => "reached".to_string(),
                CarrierRole::Resolved { driven: Some(driven), .. } => format!("resolved {driven}"),
                CarrierRole::Resolved { driven: None, .. } => "resolved".to_string(),
                CarrierRole::Internal => "internal".to_string(),
            };
            let kept = if body.kept_initial_values.contains(&(index as u32)) { " kept" } else { "" };
            let initial_value = carrier.initial_value.map_or_else(|| Self::start_of(body, StartItem::Carrier(index as u32)), |c| format!(" init {c}{kept}"));
            let at = self.at(&carrier.origin);
            self.line(1, &format!("carrier {}: {} {role}{initial_value}{at}", IrPrinter::name(&carrier.name), carrier.value_type));
        }
        for stream in &body.streams {
            let fields: Vec<String> = stream.fields.iter().map(|f| format!("{}: {}", IrPrinter::name(&f.name), f.value_type)).collect();
            self.line(1, &format!("stream {} ({})", IrPrinter::name(&stream.name), fields.join(", ")));
        }
    }

    /// The `branch` lines.
    fn branches(&mut self, scope: PrintScope<'_>, body: &BodyData) {
        for (i, branch) in body.branches.iter().enumerate() {
            let kind = match branch.kind {
                BranchKind::Flow => "flow",
                BranchKind::Potential => "potential",
                BranchKind::Switch => "switch",
            };
            let plus = IrPrinter::terminal(scope, branch.plus);
            let minus = IrPrinter::terminal(scope, branch.minus);
            self.line(1, &format!("branch b{i} ({plus}, {minus}) {kind}"));
        }
    }

    /// The `observable` lines: the named `let`s of the body the host reads by path, none for a body that lists none.
    fn observables(&mut self, scope: PrintScope<'_>, body: &BodyData) {
        for observable in &body.observables {
            let at = self.at(&observable.origin);
            let value = self.render(scope, PrintPiece::Expression(observable.expression));
            let place = match observable.scope {
                ObservableScope::Signal(nature) => format!("Signal {}", self.nature_name(nature.index())),
                ObservableScope::Body => "Body".to_string(),
                ObservableScope::Analog => "Analog".to_string(),
            };
            self.line(1, &format!("observable {:?} {place} = {value}{at}", observable.host_name()));
        }
    }

    /// The `unlisted` lines: the named `let`s of the body whose value places a primitive or a module, which the host cannot read
    /// by path, each with what it places.
    fn unlisted_observables(&mut self, body: &BodyData) {
        for unlisted in &body.unlisted_observables {
            let at = self.at(&unlisted.origin);
            let placement = match &unlisted.placement {
                UnlistedPlacement::Primitive => "primitive".to_string(),
                UnlistedPlacement::Module(module) => format!("module {module:?}"),
            };
            self.line(1, &format!("unlisted {:?} {placement}{at}", unlisted.name));
        }
    }

    /// The sites the code of the body refers to by index: `limit`, `stim`, `derivative`, `delay`, `ddx`, `trace`, `session`, `noise` and `hoisted`.
    fn sites(&mut self, scope: PrintScope<'_>, body: &BodyData) {
        for (i, site) in body.limits.iter().enumerate() {
            let enabled = site.enabled.map_or(String::new(), |e| format!(" enabled {}", self.render(scope, PrintPiece::Expression(e))));
            let at = self.at(&site.origin);
            self.line(1, &format!("limit L{i} {:?}{enabled}{at}", site.name));
        }
        for (i, site) in body.stimuli.iter().enumerate() {
            let at = self.at(&site.origin);
            self.line(1, &format!("stim S{i} {:?}{at}", site.name));
        }
        for (i, site) in body.derivatives.iter().enumerate() {
            let mut text = format!("derivative D{i} {:?} state {}", site.name, self.render(scope, PrintPiece::Expression(site.state)));
            if let Some(abstol) = site.abstol {
                let _ = write!(text, " abstol {}", self.render(scope, PrintPiece::Expression(abstol)));
            }
            text.push_str(&self.at(&site.origin));
            self.line(1, &text);
        }
        self.operator_sites(scope, body);
        for (i, partial) in body.partial_derivatives.iter().enumerate() {
            let at = self.at(&partial.origin);
            self.line(1, &format!("ddx{i} {:?}{at}", partial.name));
        }
        // A whole `ddt` with the session's tolerance records only where it was written: the structural form prints no origin.
        for (i, whole) in body.whole_derivatives.iter().enumerate() {
            let tolerance = whole.abstol.map_or_else(String::new, |abstol| format!(" abstol {:?}", abstol.get()));
            if !self.structural {
                self.line(1, &format!("whole ddt{i} e{}{tolerance}{}", whole.value.0, self.at(&whole.origin)));
            } else if whole.abstol.is_some() {
                self.line(1, &format!("whole ddt{i}{tolerance}"));
            }
        }
        for (i, site) in body.traces.iter().enumerate() {
            let stream = body.streams.get(site.stream as usize).map_or(format!("<bad stream {}>", site.stream), |s| format!("{:?}", s.name));
            let at = self.at(&site.origin);
            self.line(1, &format!("trace{i} {stream}{at}"));
        }
        for (i, parameter) in body.session_parameters.iter().enumerate() {
            let at = self.at(&parameter.origin);
            self.line(1, &format!("session S{i} {:?}{at}", parameter.name));
        }
        for (i, source) in body.noise_sources.iter().enumerate() {
            let group = source.group.as_ref().map_or("none".to_string(), |g| format!("{g:?}"));
            let mut text = format!("noise{i}({}, {group}) {:?}", self.render(scope, PrintPiece::Expression(source.density)), source.name);
            text.push_str(&self.at(&source.origin));
            self.line(1, &text);
        }
        for hoisted in &body.hoisted {
            let at = self.at(&hoisted.origin);
            self.line(1, &format!("hoisted {}: {}{at}", IrPrinter::name(&hoisted.name), IrPrinter::name(&hoisted.module)));
        }
    }

    /// The scope of the code of a site whose table is `own`: the block's, when the site has none.
    fn site_scope<'s>(scope: PrintScope<'s>, own: &'s [crate::model::Local]) -> PrintScope<'s> {
        if own.is_empty() { scope } else { PrintScope { locals: own, ..scope } }
    }

    /// The sites of the core operators the code refers to by index: `delay`, `last_accepted` and `convolution`.
    fn operator_sites(&mut self, scope: PrintScope<'_>, body: &BodyData) {
        for (i, site) in body.delays.iter().enumerate() {
            // the input, the time and the maximum read the site's own locals, or the block's
            let own = Self::site_scope(scope, &site.locals);
            let maximum = site.maximum.map_or(String::new(), |m| format!(", {}", self.render(own, PrintPiece::Expression(m))));
            let order = match site.interpolation {
                HistoryInterpolation::Linear => String::new(),
                other => format!(" {other:?}"),
            };
            let mut text = format!("delay{i}({}, {}{maximum}){order} {:?}", self.render(own, PrintPiece::Expression(site.input)), self.render(own, PrintPiece::Expression(site.time)), site.name);
            text.push_str(&self.at(&site.origin));
            self.line(1, &text);
            self.locals(2, &site.locals);
        }
        for (i, site) in body.last_accepted.iter().enumerate() {
            let mut text = format!("last_accepted{i}({}) {:?}", self.render(scope, PrintPiece::Expression(site.input)), site.name);
            text.push_str(&self.at(&site.origin));
            self.line(1, &text);
        }
        for (i, site) in body.convolutions.iter().enumerate() {
            // the input, the steady gain and the closures read the site's own locals, or the block's
            let closures = Self::site_scope(scope, &site.locals);
            let roots = [(Some(site.input), closures), (Some(site.second_integral), closures), (Some(site.steady), closures), (Some(site.response), closures), (site.relative_tolerance, scope), (site.absolute_tolerance, scope)];
            let parts: Vec<String> = roots.iter().map(|(root, at)| root.map_or_else(|| "_".to_string(), |id| self.render(*at, PrintPiece::Expression(id)))).collect();
            let mut text = format!("convolution{i}({}) {:?}", parts.join(", "), site.name);
            text.push_str(&self.at(&site.origin));
            self.line(1, &text);
            self.locals(2, &site.locals);
        }
    }

    /// The structure records: `merge`, `reach`, `frozen`, `live` and `inflow`.
    fn structure(&mut self, scope: PrintScope<'_>, body: &BodyData) {
        for merge in &body.merges {
            self.line(1, &format!("merge ({}, {})", IrPrinter::terminal(scope, merge.plus), IrPrinter::terminal(scope, merge.minus)));
        }
        for reach in &body.reaches {
            let child = body.children.get(reach.child as usize);
            let callee = child.and_then(|c| self.ir.bodies.get(c.body.index()));
            let child_name = child.map_or("<bad child>".to_string(), |c| IrPrinter::name(&c.name));
            let text = match reach.item {
                crate::model::ReachedItem::Node { node, child_node } => {
                    let own = scope.nodes.get(node as usize).map_or(format!("<bad node {node}>"), |n| IrPrinter::name(&n.name));
                    let theirs = callee.and_then(|b| b.nodes.get(child_node as usize)).map_or(format!("<bad node {child_node}>"), |n| IrPrinter::name(&n.name));
                    format!("reach node {own} = {child_name}.{theirs}")
                }
                crate::model::ReachedItem::Carrier { carrier, child_carrier } => {
                    let own = IrPrinter::carrier(scope, carrier);
                    let theirs = callee.and_then(|b| b.carriers.get(child_carrier as usize)).map_or(format!("<bad carrier {child_carrier}>"), |c| IrPrinter::name(&c.name));
                    format!("reach carrier {own} = {child_name}.{theirs}")
                }
            };
            self.line(1, &text);
        }
        for frozen in &body.frozen_params {
            self.line(1, &format!("frozen {}.{}", frozen.instance, IrPrinter::name(&frozen.param)));
        }
        for param in &body.initial_params {
            self.line(1, &format!("initial {}", IrPrinter::name(param)));
        }
        for default in &body.live_defaults {
            let text = format!("live {} = {}", IrPrinter::param_of(Some(body), default.param), self.render(scope, PrintPiece::Expression(default.expression)));
            self.line(1, &text);
        }
        for inflow in &body.inflows {
            let port = scope.nodes.get(inflow.port as usize).map_or(format!("<bad node {}>", inflow.port), |n| IrPrinter::name(&n.name));
            self.line(1, &format!("inflow {port} measured by b{}", inflow.branch));
        }
    }

    /// The `child` lines: the callee, its nodes, params and carriers.
    fn children(&mut self, scope: PrintScope<'_>, body: &BodyData) {
        for (ci, child) in body.children.iter().enumerate() {
            let callee = self.ir.bodies.get(child.body.index());
            let name = callee.map_or("<bad body>".to_string(), |b| IrPrinter::name(&b.name));
            // A child's own node reads as the callee names it: `own:<name>` (Q1).
            let own = |k: u32| callee.and_then(|b| b.nodes.get(k as usize)).map_or(format!("own:<bad node {k}>"), |n| format!("own:{}", IrPrinter::name(&n.name)));
            let nodes: Vec<String> = child.nodes.iter().map(|t| match t {
                Terminal::Own(k) => own(*k),
                other => IrPrinter::terminal(scope, *other),
            }).collect();
            let pname = |i: u32| callee.and_then(|b| b.params.get(i as usize)).map_or("<bad param>".to_string(), |p| IrPrinter::name(&p.name));
            // A value set beside the child (`ChildValue`) shows in place of the constant of the
            // same param; one with no constant follows the constants.
            let entries: &[(u32, ChildValue)] = body.child_params.get(ci).map_or(&[], Vec::as_slice);
            let mut params: Vec<String> = Vec::new();
            for (i, v) in &child.params {
                match entries.iter().find(|(j, _)| j == i) {
                    Some((_, value)) => params.push(format!("{} = {}", pname(*i), self.child_value(scope, value))),
                    None => params.push(format!("{} = {v}", pname(*i))),
                }
            }
            for (i, value) in entries {
                if !child.params.iter().any(|(j, _)| j == i) {
                    params.push(format!("{} = {}", pname(*i), self.child_value(scope, value)));
                }
            }
            // The carriers the placement connects, by the parent's names: `_` for an open port.
            let bound = body.child_carriers.get(ci).map_or(&[][..], Vec::as_slice);
            let carriers = if bound.is_empty() {
                String::new()
            } else {
                let names: Vec<String> = bound.iter().map(|c| c.map_or("_".to_string(), |c| IrPrinter::carrier(scope, c))).collect();
                format!("  carriers ({})", names.join(", "))
            };
            let at = self.at(&child.origin);
            self.line(
                1,
                &format!("child {}: {name}  nodes ({})  params ({}){carriers}{at}", IrPrinter::name(&child.name), nodes.join(", "), params.join(", ")),
            );
        }
    }

    /// The `drive` lines.
    fn drives(&mut self, scope: PrintScope<'_>, body: &BodyData) {
        if !body.drive_locals.is_empty() {
            self.line(1, "drive locals");
            self.locals(2, &body.drive_locals);
        }
        for drive in &body.drives {
            let mut text = format!("drive {}", IrPrinter::carrier(scope, drive.carrier));
            if let Some(element) = drive.element {
                text.push_str(&format!("[{element}]"));
            }
            for step in &drive.path {
                match step {
                    Projection::Field(k) => text.push_str(&format!(".{k}")),
                    Projection::Index(index) => text.push_str(&format!("[{}]", self.render(scope, PrintPiece::Expression(*index)))),
                }
            }
            text.push_str(" = ");
            text.push_str(&self.render(scope, PrintPiece::Expression(drive.value)));
            if let Some(after) = drive.after {
                text.push_str(" after ");
                text.push_str(&self.render(scope, PrintPiece::Expression(after)));
            }
            text.push_str(&self.at(&drive.origin));
            self.line(1, &text);
        }
    }

    /// The `event` lines.
    fn events(&mut self, scope: PrintScope<'_>, body: &BodyData) {
        for (k, event) in body.events.iter().enumerate() {
            let mut text = format!("event E{k} ");
            match &event.source {
                EventSource::Changed(c) => text.push_str(&format!("changed {}", IrPrinter::carrier(scope, *c))),
                // `settle` (§13 rule 17) names no carrier, param or expression.
                EventSource::Settle => text.push_str("settle"),
                EventSource::ElementChanged { carrier, element } => {
                    text.push_str(&format!("changed {}[{element}]", IrPrinter::carrier(scope, *carrier)))
                }
                EventSource::ParamChanged(p) => {
                    let name = scope.params.get(*p as usize).map_or(format!("<bad param {p}>"), |param| IrPrinter::name(&param.name));
                    text.push_str(&format!("param_changed {name}"));
                }
                EventSource::Cross { expression: e, ttol, etol } => {
                    text.push_str("cross ");
                    text.push_str(&self.render(scope, PrintPiece::Expression(*e)));
                    for (name, tol) in [("ttol", ttol), ("etol", etol)] {
                        if let Some(tol) = tol {
                            text.push_str(&format!(" {name} {}", self.render(scope, PrintPiece::Expression(*tol))));
                        }
                    }
                }
                EventSource::At(e) => {
                    text.push_str("at ");
                    text.push_str(&self.render(scope, PrintPiece::Expression(*e)));
                }
            }
            if let Some(guard) = event.guard {
                text.push_str(" guard ");
                text.push_str(&self.render(scope, PrintPiece::Expression(guard)));
            }
            text.push_str(&self.at(&event.origin));
            self.line(1, &text);
        }
    }

    /// The `analog` block, the statements run for the observables and the reactions.
    fn behavior(&mut self, scope: PrintScope<'_>, body: &BodyData) {
        if let Some(analog) = &body.analog {
            self.line(1, "analog");
            for &statement in analog {
                let text = self.render(scope, PrintPiece::Statement(statement));
                self.line(2, &text);
            }
        }
        if !body.observation.is_empty() {
            self.line(1, "observation");
            for &statement in &body.observation {
                let text = self.render(scope, PrintPiece::Statement(statement));
                self.line(2, &text);
            }
        }
        for (k, reaction) in body.reactions.iter().enumerate() {
            let on: Vec<String> = reaction.on.iter().map(|e| format!("E{e}")).collect();
            let at = self.at(&reaction.origin);
            self.line(1, &format!("reaction R{k} on ({}){at}", on.join(", ")));
            self.locals(2, &reaction.locals);
            let scope = PrintScope { locals: &reaction.locals, ..scope };
            for &statement in &reaction.statements {
                let text = self.render(scope, PrintPiece::Statement(statement));
                self.line(2, &text);
            }
        }
    }

    /// A param value of a placement: a constant as written, an expression in the parent's scope.
    pub(super) fn child_value(&mut self, scope: PrintScope<'_>, value: &ChildValue) -> String {
        match value {
            ChildValue::Const(c) => c.to_string(),
            ChildValue::Expression(e) => self.render(scope, PrintPiece::Expression(*e)),
        }
    }

    /// One function: its signature, its locals and its body, one statement per line.
    pub(super) fn function(&mut self, function: &FunctionData) {
        let params: Vec<String> = function.params.iter().map(|p| format!("{}: {}", IrPrinter::name(&p.name), p.value_type)).collect();
        let at = self.at(&function.origin);
        let instance = function.instance.as_ref().map(|instance| format!("  // instance of {}", instance.item)).unwrap_or_default();
        self.line(0, &format!("fn {}({}) -> {}{at}{instance}", IrPrinter::name(&function.name), params.join(", "), function.return_type));
        self.locals(1, &function.locals);
        let scope = PrintScope { locals: &function.locals, params: &[], nodes: &[], carriers: &[], streams: &[], session_parameters: &[] };
        let body = function.body;
        // A block body prints one statement per line. In the full text its id is printed and on
        // the stack meanwhile. In the structural form each line is a statement of its own,
        // guarded by its own walk, and a block whose type its value does not imply prints whole,
        // with its type.
        let lines = match self.ir.expressions.get(body.index()) {
            Some(ExpressionData { kind: Expression::Block { statements, value }, value_type, .. }) => {
                let fresh = if self.structural { *value_type == IrPrinter::block_type(self.ir, value) } else { !self.printed.contains(&body) };
                fresh.then_some((statements, value))
            }
            _ => None,
        };
        let Some((statements, value)) = lines else {
            let text = self.render(scope, PrintPiece::Expression(body));
            self.line(1, &text);
            return;
        };
        if !self.structural {
            self.printed.insert(body);
            self.on_stack.insert(body);
        }
        for &statement in statements {
            let text = self.render(scope, PrintPiece::Statement(statement));
            self.line(1, &text);
        }
        if let Some(value) = value {
            let text = self.render(scope, PrintPiece::Expression(*value));
            self.line(1, &text);
        }
        if !self.structural {
            self.on_stack.remove(&body);
        }
    }

    /// The name of param `index` of `body`, or that there is none.
    fn param_of(body: Option<&BodyData>, index: u32) -> String {
        body.and_then(|body| body.params.get(index as usize)).map_or("<bad param>".to_string(), |param| IrPrinter::name(&param.name))
    }

    /// One instance line: its body, nodes, params, the params that hold their default, nets and whether it is the top.
    pub(super) fn instance(&mut self, index: usize, instance: &InstanceData) {
        let body = self.ir.bodies.get(instance.body.index());
        let body_name = body.map_or("<bad body>".to_string(), |b| IrPrinter::name(&b.name));
        let nodes: Vec<String> = instance
            .nodes
            .iter()
            .map(|n| match n {
                NodeRef::Ground => "gnd".to_string(),
                NodeRef::Node(id) => self.ir.nodes.get(id.index()).map_or(format!("<bad node {}>", id.0), |n| IrPrinter::name(&n.path)),
            })
            .collect();
        let params: Vec<String> = instance
            .params
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let pname = body.and_then(|b| b.params.get(i)).map_or("<bad param>".to_string(), |p| IrPrinter::name(&p.name));
                format!("{pname} = {v}")
            })
            .collect();
        let top = if self.ir.top.index() == index { "  top" } else { "" };
        let at = self.at(&instance.origin);
        let nets = if instance.nets.is_empty() {
            String::new()
        } else {
            let nets: Vec<String> = instance
                .nets
                .iter()
                .map(|id| self.ir.nets.get(id.index()).map_or(format!("<bad net {}>", id.0), |n| IrPrinter::name(&n.path)))
                .collect();
            format!("  nets ({})", nets.join(", "))
        };
        // printed only for an instance placed through an alias: every other instance prints as before
        let origins = if !crate::model::ParamOrigin::is_shown(&instance.param_origins) {
            String::new()
        } else {
            let origins: Vec<String> = instance
                .param_origins
                .iter()
                .enumerate()
                .map(|(i, origin)| format!("{} = {origin}", body.and_then(|b| b.params.get(i)).map_or("<bad param>".to_string(), |p| IrPrinter::name(&p.name))))
                .collect();
            format!("  origins ({})", origins.join(", "))
        };
        let live = if instance.live_defaults.is_empty() {
            String::new()
        } else {
            format!("  live ({})", instance.live_defaults.iter().map(|&param| IrPrinter::param_of(body, param)).collect::<Vec<_>>().join(", "))
        };
        self.line(
            0,
            &format!(
                "instance {}: {body_name}  nodes ({})  params ({}){live}{origins}{nets}{top}{at}",
                IrPrinter::name(&instance.path),
                nodes.join(", "),
                params.join(", ")
            ),
        );
    }
}
