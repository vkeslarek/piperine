//! Handles over modules: their ports, params, signals, `let` names, definitions and generation.

use super::{Behavior, Declaration, ReflectedExpression, ReflectedInstance, ReflectedNature, ReflectedPattern, Reflect, ReflectedType};
use crate::pom::body::{BehaviorKind, BodyTypeKind};
use crate::pom::declaration::{
    BindingData, BindingOrigin, DeclarationKind, DefinitionData, Direction, GenerationElseNode, GenerationData, LetData,
    ModuleData, ParamData, PortData, SignalData,
};
use crate::pom::bundles::BundleView;
use crate::pom::Design;
use crate::pom::ids::DeclarationId;
use crate::pom::resolution::{PortKind, PomResolution};
use crate::pom::body::LiteralKind;
use crate::pom::language_items::LanguageItem;



/// `[extern "abi"] module Name<..>(ports) -> ret where cond { body }`
#[derive(Clone, Copy)]
pub struct ReflectedModule<'d> {
    declaration: Declaration<'d>,
}


impl<'d> ReflectedModule<'d> {
    /// The module data behind this typed declaration handle.
    fn data(self) -> &'d ModuleData {
        match self.declaration.kind() {
            DeclarationKind::Module(m) => m,
            _ => unreachable!("Module handle over a non-module declaration"),
        }
    }

    /// The module's generic parameters in declaration order.
    pub fn generics(self) -> Vec<super::ReflectedGenericParam<'d>> {
        self.declaration.children().into_iter().filter_map(|c| c.as_generic_param()).collect()
    }

    /// The behavior blocks of this module (in its file), in source order.
    pub fn behaviors(self) -> Vec<Behavior<'d>> {
        let design = self.declaration.design();
        self.data().behaviors.iter().filter_map(|b| Declaration::new(design, *b).as_behavior()).collect()
    }

    /// Every instance placed by this module's body and blocks, in source
    /// order: named ones written as `let name = Callee(..)` and anonymous
    /// ones (a built-in or declared module called in a block). Generation is
    /// not unrolled: an instance in a loop body is listed once.
    pub fn instances(self) -> Vec<ReflectedInstance<'d>> {
        let design = self.declaration.design();
        self.data().instances.iter().map(|e| ReflectedInstance::new(design, *e)).collect()
    }

    /// The instance named `name` by its `let`.
    pub fn instance(self, name: &str) -> Option<ReflectedInstance<'d>> {
        self.instances().into_iter().find(|i| i.name() == Some(name))
    }

    /// The `analog` blocks of this module, in source order.
    pub fn analog_blocks(self) -> Vec<Behavior<'d>> {
        self.behaviors().into_iter().filter(|b| b.kind() == BehaviorKind::Analog).collect()
    }

    /// The `digital` blocks of this module, in source order.
    pub fn digital_blocks(self) -> Vec<Behavior<'d>> {
        self.behaviors().into_iter().filter(|b| b.kind() == BehaviorKind::Digital).collect()
    }

    /// The first port, param or signal of this module named `name` that
    /// `cast` accepts, from the sorted member table (generation entered).
    fn first_declared<T>(self, name: &str, cast: impl Fn(Declaration<'d>) -> Option<T>) -> Option<T> {
        let design = self.declaration.design();
        let ids = design.tables().members.get(&(self.declaration.id(), name.to_string()))?;
        ids.iter().find_map(|id| cast(Declaration::new(design, *id)))
    }

    /// The ports in source order.
    pub fn ports(self) -> Vec<ReflectedPort<'d>> {
        self.declaration.children().into_iter().filter_map(|c| c.as_port()).collect()
    }

    /// Whether the module can be a run's top with nothing said of it: it has no port and no result, so nothing outside it
    /// connects to it or reads it (§23.1 rule 1).
    pub fn stands_alone(self) -> bool {
        self.ports().is_empty() && self.result_type().is_none()
    }

    /// The first port named `name` in the member table, if present.
    pub fn port(self, name: &str) -> Option<ReflectedPort<'d>> {
        self.first_declared(name, Declaration::as_port)
    }

    /// The body's items in source order, generation held as one item.
    pub fn items(self) -> Vec<Declaration<'d>> {
        let is_body = |k: &DeclarationKind| {
            matches!(
                k,
                DeclarationKind::Param(_) | DeclarationKind::Signal(_) | DeclarationKind::Let(_) | DeclarationKind::Definition(_) | DeclarationKind::Generation(_) | DeclarationKind::Error
            )
        };
        self.declaration.children().into_iter().filter(|c| is_body(c.kind())).collect()
    }

    /// Child declarations with generation nodes replaced recursively by their items.
    fn deep(self) -> Vec<Declaration<'d>> {
        let mut out = Vec::new();
        self.declaration.deep_items(&mut out);
        out
    }

    /// The params in source order.
    pub fn params(self) -> Vec<ReflectedParam<'d>> {
        self.deep().into_iter().filter_map(|c| c.as_param()).collect()
    }

    /// The first param named `name` in the member table, including generation.
    pub fn param(self, name: &str) -> Option<ReflectedParam<'d>> {
        self.first_declared(name, Declaration::as_param)
    }

    /// The signals in source order, including those written inside
    /// generation.
    pub fn signals(self) -> Vec<Signal<'d>> {
        self.deep().into_iter().filter_map(|c| c.as_signal()).collect()
    }

    /// The first signal named `name` in the member table, including generation.
    pub fn signal(self, name: &str) -> Option<Signal<'d>> {
        self.first_declared(name, Declaration::as_signal)
    }

    /// The `let` items in source order, including those inside generation.
    pub fn lets(self) -> Vec<Let<'d>> {
        self.deep().into_iter().filter_map(|c| c.as_let()).collect()
    }

    /// The named expression `name` introduced by a body `let`: of a name the alternatives of an or-pattern bind, the declaration
    /// a read of it resolves to.
    pub fn named(self, name: &str) -> Option<ReflectedBinding<'d>> {
        let design = self.declaration.design();
        let (_, binding) = self.lets().into_iter().flat_map(|l| design.names_defined_by(l.data().pattern)).find(|(bound, _)| bound == name)?;
        Declaration::new(design, binding).as_binding()
    }

    /// The definitions in source order, including those inside generation.
    pub fn definitions(self) -> Vec<Definition<'d>> {
        self.deep().into_iter().filter_map(|c| c.as_definition()).collect()
    }

    /// The generation items written directly in the body.
    pub fn generations(self) -> Vec<Generation<'d>> {
        self.declaration.children().into_iter().filter_map(|c| c.as_generation()).collect()
    }

    /// What the name `name` denotes in the module: a port, param, signal or
    /// `let`-named expression, as a declaration.
    pub fn member(self, name: &str) -> Option<Declaration<'d>> {
        let named = |d: &Declaration<'d>| d.name() == Some(name);
        if let Some(p) = self.ports().into_iter().map(|p| p.declaration()).find(named) {
            return Some(p);
        }
        if let Some(d) = self.deep().into_iter().find(|d| named(d) && !matches!(d.kind(), DeclarationKind::Let(_))) {
            return Some(d);
        }
        self.named(name).map(|b| b.declaration())
    }

    /// The trailing expression: the module's result.
    pub fn result(self) -> Option<ReflectedExpression<'d>> {
        self.data().result.map(|e| self.declaration.design().expression(e))
    }

    /// The `-> T` type.
    pub fn result_type(self) -> Option<ReflectedType<'d>> {
        self.data().return_type.map(|t| self.declaration.design().value_type(t))
    }

    /// The module's authored `where` condition, if present.
    pub fn where_clause(self) -> Option<ReflectedExpression<'d>> {
        self.data().where_.map(|e| self.declaration.design().expression(e))
    }

    /// Whether the module has an extern ABI annotation.
    pub fn is_extern(self) -> bool {
        self.data().abi.is_some()
    }

    /// The ABI string of `extern "abi" module`, without quotes.
    pub fn abi(self) -> Option<&'d str> {
        match &self.data().abi {
            Some(l) => match &l.kind {
                LiteralKind::Str { text, .. } => Some(text.as_str()),
                _ => None,
            },
            None => None,
        }
    }

    /// Is this an `extern "intrinsic" module`: a core module whose body the simulator provides, declared only in the crate
    /// `std` (`noise`, `at`, §14)?
    pub fn is_intrinsic(self) -> bool {
        self.data().abi.as_ref().is_some_and(crate::pom::body::Literal::is_intrinsic_abi)
    }
}


/// One port of a module.
#[derive(Clone, Copy)]
pub struct ReflectedPort<'d> {
    declaration: Declaration<'d>,
}


impl<'d> ReflectedPort<'d> {
    /// The port data behind this typed declaration handle.
    fn data(self) -> &'d PortData {
        match self.declaration.kind() {
            DeclarationKind::Port(p) => p,
            _ => unreachable!("Port handle over a non-port declaration"),
        }
    }

    /// The 0-based position among the module's ports.
    pub fn index(self) -> usize {
        match self.declared_in().and_then(|m| m.as_module()) {
            Some(m) => m.ports().iter().position(|p| *p == self).unwrap_or(0),
            None => 0,
        }
    }

    /// The authored direction, or none when omitted.
    pub fn direction(self) -> Option<Direction> {
        self.data().direction
    }

    /// The port's declared type.
    pub fn value_type(self) -> ReflectedType<'d> {
        self.declaration.design().value_type(self.data().value_type)
    }

    /// The port's default expression, if written.
    pub fn default(self) -> Option<ReflectedExpression<'d>> {
        self.data().default.map(|e| self.declaration.design().expression(e))
    }

    /// The classification of the port (`Unknown` until classified).
    pub fn kind(self) -> PortKind {
        self.data().kind
    }

    /// The nature of the port's type, through arrays and `flip`.
    pub fn nature(self) -> Option<ReflectedNature<'d>> {
        let design = self.declaration.design();
        design.nature_of(self.data().value_type).and_then(|n| Declaration::new(design, n).as_nature())
    }

    /// The view of a bundle port (`tx: Stream` a producer, `rx: flip Stream` a consumer, `in s: Stream` an observer);
    /// none for any other port. The port stays one port with its bundle type: its fields are no ports of the module.
    pub fn bundle_view(self) -> Option<BundleView> {
        let design = self.declaration.design();
        design.is_bundle_owner(self.declaration.id()).then(|| BundleView::of_port(design, self.data().direction, self.data().value_type))
    }
}


/// `name: ty = default where cond;` in a module body.
#[derive(Clone, Copy)]
pub struct ReflectedParam<'d> {
    declaration: Declaration<'d>,
}


impl<'d> ReflectedParam<'d> {
    /// The param data behind this typed declaration handle.
    fn data(self) -> &'d ParamData {
        match self.declaration.kind() {
            DeclarationKind::Param(p) => p,
            _ => unreachable!("Param handle over a non-param declaration"),
        }
    }

    /// The param's declared type.
    pub fn value_type(self) -> ReflectedType<'d> {
        self.declaration.design().value_type(self.data().value_type)
    }

    /// The param's default expression, if written.
    pub fn default(self) -> Option<ReflectedExpression<'d>> {
        self.data().default.map(|e| self.declaration.design().expression(e))
    }

    /// The param's authored `where` condition, if present.
    pub fn where_clause(self) -> Option<ReflectedExpression<'d>> {
        self.data().where_.map(|e| self.declaration.design().expression(e))
    }

    /// No default, and a type that is neither `Option<t>` nor `t?` of `std/option.msl` (§3.2.7).
    pub fn is_required(self) -> bool {
        if self.data().default.is_some() {
            return false;
        }
        let design = self.declaration.design();
        match &design.type_node(self.data().value_type).kind {
            BodyTypeKind::Path(p) => design.path_node(*p).segments.last().is_none_or(|s| !design.language_items().names(s.resolution, LanguageItem::Option)),
            // `t?` is the same type as `Option<t>`: omitting it is allowed
            BodyTypeKind::Optional(_) => false,
            _ => true,
        }
    }
}


/// `signal name: ty = init;`
#[derive(Clone, Copy)]
pub struct Signal<'d> {
    declaration: Declaration<'d>,
}


impl<'d> Signal<'d> {
    /// The signal data behind this typed declaration handle.
    fn data(self) -> &'d SignalData {
        match self.declaration.kind() {
            DeclarationKind::Signal(s) => s,
            _ => unreachable!("Signal handle over a non-signal declaration"),
        }
    }

    /// The signal's declared type.
    pub fn value_type(self) -> ReflectedType<'d> {
        self.declaration.design().value_type(self.data().value_type)
    }

    /// The signal's initial-value expression, if written.
    pub fn initial_value(self) -> Option<ReflectedExpression<'d>> {
        self.data().initial_value.map(|e| self.declaration.design().expression(e))
    }

    /// The `where` the signal's committed values meet, if written.
    pub fn where_clause(self) -> Option<ReflectedExpression<'d>> {
        self.data().where_.map(|e| self.declaration.design().expression(e))
    }

    /// The nature of the signal's type, through arrays and `flip`.
    pub fn nature(self) -> Option<ReflectedNature<'d>> {
        let design = self.declaration.design();
        design.nature_of(self.data().value_type).and_then(|n| Declaration::new(design, n).as_nature())
    }

    /// The generation the signal is written in, if its parent is one.
    pub fn generation(self) -> Option<Generation<'d>> {
        self.declared_in().and_then(|d| d.as_generation())
    }
}


/// `let pat = value;` in a module body.
#[derive(Clone, Copy)]
pub struct Let<'d> {
    declaration: Declaration<'d>,
}


impl<'d> Let<'d> {
    /// The let data behind this typed declaration handle.
    fn data(self) -> &'d LetData {
        match self.declaration.kind() {
            DeclarationKind::Let(l) => l,
            _ => unreachable!("Let handle over a non-let declaration"),
        }
    }

    /// The pattern on the left side of the `let`.
    pub fn pattern(self) -> ReflectedPattern<'d> {
        self.declaration.design().pattern(self.data().pattern)
    }

    /// The whole value expression.
    pub fn value(self) -> ReflectedExpression<'d> {
        self.declaration.design().expression(self.data().value)
    }

    /// The names the pattern introduces as written, in source order: one for each alternative of an or-pattern.
    pub fn bindings(self) -> Vec<ReflectedBinding<'d>> {
        self.declaration.children().into_iter().filter_map(|c| c.as_binding()).collect()
    }
}


/// One identifier a pattern introduces.
#[derive(Clone, Copy)]
pub struct ReflectedBinding<'d> {
    declaration: Declaration<'d>,
}


impl<'d> ReflectedBinding<'d> {
    /// The binding data behind this typed declaration handle.
    fn data(self) -> &'d BindingData {
        match self.declaration.kind() {
            DeclarationKind::Binding(b) => b,
            _ => unreachable!("Binding handle over a non-binding declaration"),
        }
    }

    /// The kind of construct whose pattern introduced this name.
    pub fn origin(self) -> BindingOrigin {
        self.data().origin
    }

    /// Does the name bind a value? It does not when the pattern is a plain
    /// identifier that names a constant, a unit variant or a unit struct:
    /// that pattern is a path (§1), and this declaration stays for navigation.
    pub fn is_binding(self) -> bool {
        !matches!(self.pattern().kind(), crate::pom::body::BodyPatternKind::Identifier { resolution: res, .. } if *res != PomResolution::Unresolved)
    }

    /// The pattern that introduces the name.
    pub fn pattern(self) -> ReflectedPattern<'d> {
        self.declaration.design().pattern(self.data().pattern)
    }

    /// The `let` item the name comes from, for a body `let`.
    pub fn let_item(self) -> Option<Let<'d>> {
        self.declared_in().and_then(|d| d.as_let())
    }

    /// The instance this name names: the `let` value is a call classified as
    /// an instance and the pattern is this one identifier.
    pub fn instance(self) -> Option<ReflectedInstance<'d>> {
        let value = self.value()?;
        let instance = value.as_instance()?;
        (instance.name() == self.name()).then_some(instance)
    }

    /// The value of the `let` the name comes from: the whole expression,
    /// the pattern is not matched against it.
    pub fn value(self) -> Option<ReflectedExpression<'d>> {
        self.let_item().map(|l| l.value())
    }
}


/// `place = value after delay;`
#[derive(Clone, Copy)]
pub struct Definition<'d> {
    declaration: Declaration<'d>,
}


impl<'d> Definition<'d> {
    /// The definition data behind this typed declaration handle.
    fn data(self) -> &'d DefinitionData {
        match self.declaration.kind() {
            DeclarationKind::Definition(d) => d,
            _ => unreachable!("Definition handle over a non-definition declaration"),
        }
    }

    /// The expression naming the place being defined.
    pub fn place(self) -> ReflectedExpression<'d> {
        self.declaration.design().expression(self.data().place)
    }

    /// The expression assigned to the place.
    pub fn value(self) -> ReflectedExpression<'d> {
        self.declaration.design().expression(self.data().value)
    }

    /// The expression after `after`, if a delay was written.
    pub fn after(self) -> Option<ReflectedExpression<'d>> {
        self.data().after.map(|e| self.declaration.design().expression(e))
    }
}


/// A generation `for` or `if` over module or digital items.
#[derive(Clone, Copy)]
pub struct Generation<'d> {
    declaration: Declaration<'d>,
}


impl<'d> Generation<'d> {
    /// The generation data behind this typed declaration handle.
    fn data(self) -> &'d GenerationData {
        match self.declaration.kind() {
            DeclarationKind::Generation(g) => g,
            _ => unreachable!("Generation handle over a non-generation declaration"),
        }
    }

    /// Whether this is a `for` generation rather than an `if` generation.
    pub fn is_for(self) -> bool {
        matches!(self.data(), GenerationData::For { .. })
    }

    /// The pattern of a `for`.
    pub fn pattern(self) -> Option<ReflectedPattern<'d>> {
        match self.data() {
            GenerationData::For { pattern: pat, .. } => Some(self.declaration.design().pattern(*pat)),
            GenerationData::If { .. } => None,
        }
    }

    /// The iterated expression of a `for`.
    pub fn iter(self) -> Option<ReflectedExpression<'d>> {
        match self.data() {
            GenerationData::For { iter, .. } => Some(self.declaration.design().expression(*iter)),
            GenerationData::If { .. } => None,
        }
    }

    /// The items of the `for` body, or of every arm of an `if` chain in
    /// source order (`else if` arms included; the nested generation is not
    /// itself an item here, see [`Generation::arms`]).
    pub fn items(self) -> Vec<Declaration<'d>> {
        let design = self.declaration.design();
        match self.data() {
            GenerationData::For { body, .. } => body.iter().map(|d| Declaration::new(design, *d)).collect(),
            GenerationData::If { .. } => self.arms().into_iter().flat_map(GenerationArm::items).collect(),
        }
    }

    /// The arms of an `if` chain in order: each `if` and `else if`
    /// condition, then the final `else` with none. A `for` has no arms.
    pub fn arms(self) -> Vec<GenerationArm<'d>> {
        let design = self.declaration.design();
        let mut arms = Vec::new();
        let mut at = Some(self);
        while let Some(g) = at.take() {
            let GenerationData::If { condition: cond, then, else_ } = g.data() else { break };
            arms.push(GenerationArm { design, condition: Some(*cond), items: then });
            match else_ {
                Some(GenerationElseNode::If(next)) => at = Declaration::new(design, *next).as_generation(),
                Some(GenerationElseNode::Block(items)) => arms.push(GenerationArm { design, condition: None, items }),
                None => {}
            }
        }
        arms
    }

    /// The generations written directly inside this one (an `else if` is
    /// one of them).
    pub fn generations(self) -> Vec<Generation<'d>> {
        self.declaration.children().into_iter().filter_map(|c| c.as_generation()).collect()
    }
}


/// One arm of a generation `if` chain.
#[derive(Clone, Copy)]
pub struct GenerationArm<'d> {
    design: &'d Design,
    condition: Option<crate::pom::ids::BodyExpressionId>,
    items: &'d [DeclarationId],
}


impl<'d> GenerationArm<'d> {
    /// The arm's condition; none for the final `else`.
    pub fn condition(self) -> Option<ReflectedExpression<'d>> {
        self.condition.map(|e| self.design.expression(e))
    }

    /// The declarations written directly in this arm, in source order.
    pub fn items(self) -> Vec<Declaration<'d>> {
        self.items.iter().map(|d| Declaration::new(self.design, *d)).collect()
    }
}


impl<'d> Reflect<'d> for ReflectedModule<'d> {
    fn declaration(self) -> Declaration<'d> {
        self.declaration
    }
}


impl PartialEq for ReflectedModule<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.declaration == other.declaration
    }
}


impl std::fmt::Debug for ReflectedModule<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Module({:?})", self.declaration.id())
    }
}


impl<'d> Reflect<'d> for ReflectedPort<'d> {
    fn declaration(self) -> Declaration<'d> {
        self.declaration
    }
}


impl PartialEq for ReflectedPort<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.declaration == other.declaration
    }
}


impl std::fmt::Debug for ReflectedPort<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Port({:?})", self.declaration.id())
    }
}


impl<'d> Reflect<'d> for ReflectedParam<'d> {
    fn declaration(self) -> Declaration<'d> {
        self.declaration
    }
}


impl PartialEq for ReflectedParam<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.declaration == other.declaration
    }
}


impl std::fmt::Debug for ReflectedParam<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Param({:?})", self.declaration.id())
    }
}


impl<'d> Reflect<'d> for Signal<'d> {
    fn declaration(self) -> Declaration<'d> {
        self.declaration
    }
}


impl PartialEq for Signal<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.declaration == other.declaration
    }
}


impl std::fmt::Debug for Signal<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Signal({:?})", self.declaration.id())
    }
}


impl<'d> Reflect<'d> for Let<'d> {
    fn declaration(self) -> Declaration<'d> {
        self.declaration
    }
}


impl PartialEq for Let<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.declaration == other.declaration
    }
}


impl std::fmt::Debug for Let<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Let({:?})", self.declaration.id())
    }
}


impl<'d> Reflect<'d> for ReflectedBinding<'d> {
    fn declaration(self) -> Declaration<'d> {
        self.declaration
    }
}


impl PartialEq for ReflectedBinding<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.declaration == other.declaration
    }
}


impl std::fmt::Debug for ReflectedBinding<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Binding({:?})", self.declaration.id())
    }
}


impl<'d> Reflect<'d> for Definition<'d> {
    fn declaration(self) -> Declaration<'d> {
        self.declaration
    }
}


impl PartialEq for Definition<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.declaration == other.declaration
    }
}


impl std::fmt::Debug for Definition<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Definition({:?})", self.declaration.id())
    }
}


impl<'d> Reflect<'d> for Generation<'d> {
    fn declaration(self) -> Declaration<'d> {
        self.declaration
    }
}


impl PartialEq for Generation<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.declaration == other.declaration
    }
}


impl std::fmt::Debug for Generation<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Generation({:?})", self.declaration.id())
    }
}

impl<'d> Declaration<'d> {
    /// Cast this declaration to a module, or return none for another kind.
    pub fn as_module(self) -> Option<ReflectedModule<'d>> {
        matches!(self.kind(), DeclarationKind::Module(_)).then_some(ReflectedModule { declaration: self })
    }

    /// Cast this declaration to a port, or return none for another kind.
    pub fn as_port(self) -> Option<ReflectedPort<'d>> {
        matches!(self.kind(), DeclarationKind::Port(_)).then_some(ReflectedPort { declaration: self })
    }

    /// Cast this declaration to a param, or return none for another kind.
    pub fn as_param(self) -> Option<ReflectedParam<'d>> {
        matches!(self.kind(), DeclarationKind::Param(_)).then_some(ReflectedParam { declaration: self })
    }

    /// Cast this declaration to a signal, or return none for another kind.
    pub fn as_signal(self) -> Option<Signal<'d>> {
        matches!(self.kind(), DeclarationKind::Signal(_)).then_some(Signal { declaration: self })
    }

    /// Cast this declaration to a let item, or return none for another kind.
    pub fn as_let(self) -> Option<Let<'d>> {
        matches!(self.kind(), DeclarationKind::Let(_)).then_some(Let { declaration: self })
    }

    /// Cast this declaration to a pattern binding, or return none for another kind.
    pub fn as_binding(self) -> Option<ReflectedBinding<'d>> {
        matches!(self.kind(), DeclarationKind::Binding(_)).then_some(ReflectedBinding { declaration: self })
    }

    /// Cast this declaration to a definition, or return none for another kind.
    pub fn as_definition(self) -> Option<Definition<'d>> {
        matches!(self.kind(), DeclarationKind::Definition(_)).then_some(Definition { declaration: self })
    }

    /// Cast this declaration to a generation, or return none for another kind.
    pub fn as_generation(self) -> Option<Generation<'d>> {
        matches!(self.kind(), DeclarationKind::Generation(_)).then_some(Generation { declaration: self })
    }
}

impl<'d> Signal<'d> {
    /// Every definition and commit whose place is rooted at this signal
    /// (`s`, `s[i]`, `s.f`, `(s)`), in source order.
    pub fn writers(self) -> Vec<super::ReflectedWriter<'d>> {
        self.declaration().writers_of()
    }
}

impl<'d> ReflectedPort<'d> {
    /// Every definition and commit whose place is rooted at this port, in
    /// source order.
    pub fn writers(self) -> Vec<super::ReflectedWriter<'d>> {
        self.declaration().writers_of()
    }
}

impl<'d> ReflectedModule<'d> {
    /// Every instance, in the whole design, whose `module()` is this module,
    /// in source order.
    pub fn instantiated_by(self) -> Vec<super::ReflectedInstance<'d>> {
        let design = self.declaration().design();
        design.index.instantiated_by(self.declaration().id()).iter().map(|e| super::ReflectedInstance::new(design, *e)).collect()
    }
}
