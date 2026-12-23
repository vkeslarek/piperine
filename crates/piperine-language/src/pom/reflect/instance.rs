//! The placement view over a call expression classified as an instance.

use super::{Declaration, ReflectedExpression, FieldBinding, ReflectedModule, ReflectedPort, Reflect};
use crate::pom::body::{BodyExpressionKind, BodyFieldInitializer};
use crate::pom::declaration::DeclarationKind;
use crate::pom::Design;
use crate::pom::resolution::{CallClass, PomResolution};
use crate::pom::ids::BodyExpressionId;



/// A placement: a view over a call expression classified as an instance. It
/// is not a declaration and not a node of its own.
#[derive(Clone, Copy)]
pub struct ReflectedInstance<'d> {
    design: &'d Design,
    expression: BodyExpressionId,
}


impl<'d> ReflectedInstance<'d> {
    /// Creates a placement view over a classified call in the design.
    pub(crate) fn new(design: &'d Design, expr: BodyExpressionId) -> Self {
        ReflectedInstance { design, expression: expr }
    }

    /// The call parts: callee, connections, param block, class.
    fn call(self) -> (BodyExpressionId, &'d [crate::pom::body::BodyArgument], Option<&'d Vec<BodyFieldInitializer>>, CallClass) {
        match &self.design.expression_node(self.expression).kind {
            BodyExpressionKind::Call { callee, arguments: args, params, class } => (*callee, args, params.as_ref(), *class),
            _ => unreachable!("Instance over a non-call expression"),
        }
    }

    /// The call expression.
    pub fn expression(self) -> ReflectedExpression<'d> {
        self.design.expression(self.expression)
    }

    /// The name of the `let` whose whole value is this call, when its
    /// pattern is one identifier; none for an anonymous instance.
    pub fn name(self) -> Option<&'d str> {
        let owner = self.design.expression_node(self.expression).owner;
        let DeclarationKind::Let(l) = &self.design.declaration_data(owner).kind else { return None };
        if l.value != self.expression {
            return None;
        }
        match &self.design.pattern_node(l.pattern).kind {
            crate::pom::body::BodyPatternKind::Identifier { name, sub: None, .. } => Some(name.text.as_str()),
            _ => None,
        }
    }

    /// Whether the placement has no name from a single-identifier `let` binding.
    pub fn is_anonymous(self) -> bool {
        self.name().is_none()
    }

    /// The module placed, when a declaration names it.
    pub fn module(self) -> Option<ReflectedModule<'d>> {
        match self.call().3 {
            CallClass::Instance { module: Some(m), .. } => Declaration::new(self.design, m).as_module(),
            _ => None,
        }
    }

    /// The template (param, value input, constant, binding or function) the
    /// call was written through.
    pub fn via(self) -> Option<Declaration<'d>> {
        match self.call().3 {
            CallClass::Instance { via: Some(v), .. } => Some(Declaration::new(self.design, v)),
            _ => None,
        }
    }

    /// Whether the call was written through a template declaration.
    pub fn via_template(self) -> bool {
        self.via().is_some()
    }

    /// The called expression.
    pub fn callee(self) -> ReflectedExpression<'d> {
        self.design.expression(self.call().0)
    }

    /// The declaration the head names as written, when the head is a path name resolution linked: the alias a placement
    /// is written through (`CMim(a, b) { .. }`), else the module (`Resistor(a, b) { .. }`), a template value or a function.
    /// The POM keeps the head as written; the module an alias places is [`ReflectedInstance::module`].
    pub fn head(self) -> Option<Declaration<'d>> {
        self.callee().as_path()?.target()
    }

    /// The alias the placement is written through, when its head names one (§8.6.6).
    pub fn alias(self) -> Option<super::ReflectedAlias<'d>> {
        self.head()?.as_alias()
    }

    /// The declaration the placement is written in: the module body or
    /// generation for a `let`, the block or reaction otherwise.
    pub fn declared_in(self) -> Declaration<'d> {
        let owner = self.design.expression_node(self.expression).owner;
        let at = Declaration::new(self.design, owner);
        match at.kind() {
            DeclarationKind::Let(_) => at.declared_in().unwrap_or(at),
            _ => at,
        }
    }

    /// The connection arguments, in order.
    pub fn connections(self) -> Vec<ReflectedExpression<'d>> {
        self.call().1.iter().map(|a| self.design.expression(a.value)).collect()
    }

    /// The argument written for `port`: the connection named after it, else
    /// the unnamed one at its position. None when the instance's module is
    /// unknown, is not the port's module, or no argument is written there.
    pub fn connection(self, port: ReflectedPort<'d>) -> Option<ReflectedExpression<'d>> {
        let module = self.module()?;
        if port.declared_in()? != module.declaration() {
            return None;
        }
        let args = self.call().1;
        let named = args.iter().find(|a| a.resolution == PomResolution::Declaration(port.declaration().id()));
        let arg = named.or_else(|| args.get(port.index()).filter(|a| a.name.is_none()))?;
        Some(self.design.expression(arg.value))
    }

    /// The `{ name: value }` param bindings as written.
    pub fn param_bindings(self) -> Vec<FieldBinding<'d>> {
        self.expression().fields()
    }

    /// The core module this call places (`cross(x)`, `noise(psd)`): the `extern "intrinsic"` module of `std` its callee names,
    /// whose body the simulator provides. None for a module of the design and for a call the classifier could not place.
    pub fn core_module(self) -> Option<ReflectedModule<'d>> {
        let PomResolution::Declaration(declaration) = self.callee().resolution() else { return None };
        Declaration::new(self.design, declaration).as_module().filter(|module| module.is_intrinsic())
    }
}


impl<'d> PartialEq for ReflectedInstance<'d> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.design, other.design) && self.expression == other.expression
    }
}


impl std::fmt::Debug for ReflectedInstance<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Instance({:?})", self.expression)
    }
}
