//! Discrete carriers: the type of a `signal` or a port of a discrete nature (`Bit<T>` or a project's),
//! the types a carrier may hold (`E0112`), initial values (`E0210`) and the history read `prev` (part II §5, part I §3.3).
//!
//! A carrier has the type `CheckedType::Carrier { nature, value }`; reading it gives `value`. The checker reads
//! the two edges of `Bit` and `prev` as built-ins only when the name
//! resolved to the stdlib's own item (§3.3.7): a project item of the same name is `P0001`.

use crate::msl::Span;
use crate::pom::{BodyArgument, DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, FileId, GenericArgumentNode, GenericArgumentsNode, GenericParamData, LanguageItem, PathId, PomResolution, BodyTypeId};

use super::CarrierTyping;
use crate::types::generics::generics::GenericSignature;
use crate::types::analog::nature_rules::NatureRules;
use crate::types::{Builtin, CheckedType, GenericBound};

impl CarrierTyping<'_, '_> {
    /// A discrete nature written at `path`, the stdlib's `Bit<T>` or a project's (§4 rule 12): a
    /// carrier of `nature` holding the `V` of its `impl Discrete<V>` (or its `value` field). A generic nature takes its
    /// type arguments in order and falls back to each parameter's default; a nature whose `V`
    /// is not one of its parameters holds that type for every argument list.
    pub(in crate::types) fn discrete_carrier_type(&mut self, nature: DeclarationId, file: FileId, span: crate::msl::Span, path: PathId) -> Option<CheckedType> {
        let name = self.state.design.declaration_data(nature).name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let discrete = self.state.design.discrete_value(nature)?;
        let parameters: Vec<DeclarationId> = self.state.design.declaration_data(nature).children.iter().copied().filter(|c| matches!(self.state.design.declaration_data(*c).kind, DeclarationKind::GenericParam(_))).collect();
        let arguments = match self.state.design.path_node(path).segments.last().and_then(|s| s.arguments.clone()) {
            Some(GenericArgumentsNode::Angle { arguments: args, .. }) => args,
            None => Vec::new(),
            Some(_) => {
                let message = format!("`{name}` takes its generic arguments in angle brackets, `{name}<T>` (§3.8.7)");
                self.coded(file, "E0187", span, message, "no generic argument list");
                return None;
            }
        };
        if arguments.len() > parameters.len() {
            self.generics().generic_argument_count(nature, arguments.len(), file, span);
            return None;
        }
        let held = match discrete.parameter {
            Some(parameter) if parameters.contains(&parameter) => {
                let position = parameters.iter().position(|p| *p == parameter)?;
                match arguments.get(position) {
                    Some(argument @ GenericArgumentNode::Type(t)) if self.state.design.constant_argument(argument).is_none() => *t,
                    Some(_) => {
                        self.coded(file, "E0187", span, format!("`{name}` takes a type here, found a constant (§3.8.5)"), "a type");
                        return None;
                    }
                    None => match &self.state.design.declaration_data(parameter).kind {
                        DeclarationKind::GenericParam(GenericParamData::Type { default: Some(default), .. }) => *default,
                        _ => {
                            self.generics().generic_argument_count(nature, arguments.len(), file, span);
                            return None;
                        }
                    },
                }
            }
            _ => discrete.written,
        };
        let value = self.carried_type(held)?;
        // a resolved nature's `impl`s are judged wherever a carrier of it is (§4 rule 8)
        for implementation in crate::types::analog::nature::ResolveImpls::declarations(&self.state.traits, nature) {
            self.reach(implementation);
            // the body of `resolve` is run by the net's resolver (`elab/resolvers.rs`): it is checked and typed with the model
            for item in self.state.design.declaration_data(implementation).children.clone() {
                if matches!(self.state.design.declaration_data(item).kind, DeclarationKind::Fn(_)) {
                    self.reach(item);
                }
            }
        }
        if NatureRules::of(self.state.design, nature).resolved && !self.state.result.resolve_tables.contains_key(&nature) {
            let table = crate::types::analog::nature::ResolveImpls::new(self).of(nature);
            self.state.result.resolve_tables.insert(nature, table);
        }
        if NatureRules::of_carrier(&self.state.traits, nature, &value).resolved {
            crate::types::analog::nature::ResolveImpls::new(self).bounds_hold(nature, &value, (file, span));
        }
        Some(CheckedType::Carrier { nature, value: Box::new(value) })
    }

    /// The type a carrier holds, `T` of `Bit<T>`: a type with `Repr` (part I §2), else `E0112`.
    /// An enum that does not derive `Repr` is `E0112` as well; a type of width 0 (`()`, a unit struct, a
    /// single-variant enum, `[T; 0]`) is carried like any other (§2).
    fn carried_type(&mut self, ty: BodyTypeId) -> Option<CheckedType> {
        let node = self.state.design.type_node(ty).clone();
        let file = self.state.design.declaration_data(node.owner).file;
        let value = self.expressions().lower_type(ty)?;
        match &value {
            CheckedType::Event => {
                let message = "`Event` has no `Repr`: it is never carried, committed or stored (§13 rule 8)".to_string();
                self.coded(file, "E0441", node.span, message, "an `Event` is not carried");
                None
            }
            // a type that reads a parameter has one by the bounds of the parameter (`fn f<T: Repr>(a: Bit<Option<T>>)`, §3.8.6)
            v if self.trait_typing().has_repr(v) => Some(value),
            other => {
                let name = other.name(self.state.design);
                self.no_repr(file, node.span, &name);
                None
            }
        }
    }

    /// Reports `E0112` for a type that cannot be held by a carrier because it lacks `Repr`.
    fn no_repr(&mut self, file: FileId, span: crate::msl::Span, what: &str) {
        let message = format!("`{what}` has no `Repr`: a carrier holds only a type that implements it (part I §2)");
        self.coded(file, "E0112", span, message, "no `Repr`");
    }

    /// The type of a port or a signal: a node of a conservative nature, a carrier of `Bit<T>`,
    /// or `P0001` and `None`.
    pub(in crate::types) fn port_type(&mut self, ty: BodyTypeId) -> Option<CheckedType> {
        let lowered = self.expressions().lower_type(ty)?;
        self.port_type_of(ty, lowered)
    }

    /// The port type of `ty` once it is lowered to `lowered`: the same classification as `port_type`, for a caller that
    /// already holds the lowered type (the port list check reads it first).
    pub(in crate::types) fn port_type_of(&mut self, ty: BodyTypeId, lowered: CheckedType) -> Option<CheckedType> {
        let node = self.state.design.type_node(ty).clone();
        let file = self.state.design.declaration_data(node.owner).file;
        match self.carrier_of_parameter(lowered)? {
            CheckedType::Node(nature) => {
                let rules = NatureRules::of(self.state.design, nature);
                if rules.flow || rules.signal_flow {
                    // A conservative node, or a signal-flow node (§6 rule 2): both are nodes of the
                    // analog solver.
                    Some(CheckedType::Node(nature))
                } else {
                    None
                }
            }
            carrier @ CheckedType::Carrier { .. } => Some(carrier),
            // a nature parameter of a generic module (`a: S`, `S: Nature`): a node of the nature the placement gives (GN-13)
            nature @ CheckedType::Param(_) if self.modules().is_nature_parameter(&nature) => Some(nature),
            // an array of carriers, or of conservative nodes (CV-23)
            array @ CheckedType::Array(..) if array.is_carrier_element() => Some(array),
            // an array of a nature parameter, at any depth: its elements are what one carrier of the parameter is, by its bounds
            array @ CheckedType::Array(..) if self.modules().is_nature_parameter(array.innermost()) => {
                let element = self.port_type_of(ty, array.innermost().clone())?;
                Some(array.with_element(array.array_levels(), &element))
            }
            // a type parameter that is no nature: an operand of a module with a result, and in the port list of one with none a value
            // type (`E0324`), as every other
            parameter @ CheckedType::Param(_) => {
                if self.refused_in_device_list(ty, &parameter) {
                    return None;
                }
                Some(parameter)
            }
            // A value input: a port of a value type (§8.1.4), the expression the caller wrote.
            value @ (CheckedType::F64 | CheckedType::F32 | CheckedType::F16 | CheckedType::F128 | CheckedType::Bool | CheckedType::UnsignedInteger(_) | CheckedType::Integer(_) | CheckedType::Enum(_)) => Some(value),
            // an operand of a composite value type: a struct, a tuple or an array of values (CALL-06 AC 2)
            composite @ (CheckedType::Struct(_) | CheckedType::Tuple(_) | CheckedType::Array(..)) if composite.is_value() => Some(composite),
            other => {
                if self.refused_in_device_list(ty, &other) {
                    return None;
                }
                // every other value is an operand too (`()`, a `str`); a module or an event is no value (§1.2)
                if other.is_value() && matches!(self.state.design.declaration_data(node.owner).kind, DeclarationKind::Port(_)) {
                    return Some(other);
                }
                let message = format!("`{}` does not implement `Nature`, and is no type of an operand: a carrier has a nature, an operand a value type (§8.1.4); a module is given as a param", other.name(self.state.design));
                self.coded(file, "E0187", node.span, message, "no nature and no operand type");
                None
            }
        }
    }

    /// `ty` with the nature parameter it is, or is an array of at any depth, read as the carrier its bounds make it: a parameter
    /// bounded by `Resolve<X, V>` or `Discrete<V>` (`w: W`, `W: Discrete<u8>`) is a carrier that holds a `V` (§4 rule 11). Any other
    /// type is itself. `None` for a bound whose types are refused.
    pub(in crate::types) fn carrier_of_parameter(&mut self, ty: CheckedType) -> Option<CheckedType> {
        let CheckedType::Param(param) = *ty.innermost() else { return Some(ty) };
        let carrier = if GenericSignature::resolve_bound(self.state.design, param).is_some() {
            self.resolved_parameter_carrier(param)?
        } else if let Some(value) = GenericSignature::discrete_bound(self.state.design, param) {
            CheckedType::Carrier { nature: param, value: Box::new(self.expressions().lower_type(value)?) }
        } else {
            return Some(ty);
        };
        Some(ty.with_element(ty.array_levels(), &carrier))
    }

    /// The `V` of the bound `Changes<V>` of the type parameter `ty` is (`a: N`, `N: Changes<u8>`): what `prev()` of a reference of it
    /// gives (§5.3). `None` for any other type.
    pub(in crate::types) fn history_of_parameter(&mut self, ty: &CheckedType) -> Option<CheckedType> {
        self.bound_value(ty, LanguageItem::ChangesChanged)
    }

    /// The value the drives of the carrier `carrier` combine into, what `others()` of it gives (§5.2.7): the value of a carrier of a
    /// resolved nature, or the `V` of the bound `Shared<V>` of its type parameter. `None` for a carrier of neither.
    pub(in crate::types) fn shared_value(&mut self, carrier: &CheckedType) -> Option<CheckedType> {
        match carrier {
            CheckedType::Carrier { nature, value } if NatureRules::of_carrier(&self.state.traits, *nature, value).resolved => Some((**value).clone()),
            CheckedType::Carrier { nature, .. } => self.bound_value(&CheckedType::Param(*nature), LanguageItem::SharedOthers),
            other => self.bound_value(other, LanguageItem::SharedOthers),
        }
    }

    /// The trait that declares the carrier method `method`.
    pub(in crate::types) fn trait_of_method(&self, method: LanguageItem) -> Option<DeclarationId> {
        let function = self.state.design.language_items().declaration(method)?;
        self.state.design.declaration_data(function).parent
    }

    /// The `V` of the bound of the type parameter `ty` by the trait, of one argument, that declares the carrier method `method`. `None` for
    /// a parameter with no such bound and for any other type.
    fn bound_value(&mut self, ty: &CheckedType, method: LanguageItem) -> Option<CheckedType> {
        let CheckedType::Param(parameter) = ty else { return None };
        let capability = self.trait_of_method(method)?;
        let value = self.generics().bounds_of(*parameter).into_iter().find_map(|bound| match bound {
            GenericBound::Trait { declaration, arguments } if declaration == capability => match arguments.first() {
                Some(GenericArgumentNode::Type(value)) => Some(*value),
                _ => None,
            },
            _ => None,
        })?;
        self.expressions().lower_type(value)
    }

    /// What the carrier `recv` names holds, for a method of its history (§5.3): the value of a discrete carrier, or the `V` of a
    /// parameter bounded by `Changes<V>`. The type `recv` has when it has no history.
    pub(in crate::types) fn history_value(&mut self, recv: BodyExpressionId) -> Result<CheckedType, Option<CheckedType>> {
        match self.modules().carrier_named(recv) {
            Some(CheckedType::Carrier { value, .. }) => Ok(*value),
            Some(other) => self.history_of_parameter(&other).ok_or(Some(other)),
            None if self.modules().is_carrier_part(recv) => {
                let held = self.expressions().receiver_once(recv).ok_or(None)?;
                let part = self.state.design.inside_parentheses(recv);
                self.state.result.part_histories.insert(part);
                Ok(held)
            }
            None => Err(None),
        }
    }

    /// Reports `E0324` and returns `true` when `ty` is the type of a port in the port list of a module with no result, which lists
    /// carriers only (§8.1.4), whatever the placement that reached the port: the list is judged in the definition.
    fn refused_in_device_list(&mut self, ty: BodyTypeId, found: &CheckedType) -> bool {
        let node = self.state.design.type_node(ty).clone();
        let file = self.state.design.declaration_data(node.owner).file;
        let DeclarationKind::Port(port) = &self.state.design.declaration_data(node.owner).kind else { return false };
        let port = port.clone();
        if !self.modules().lists_carriers_only(node.owner) {
            return false;
        }
        self.modules().value_type_in_device_list(node.owner, &port, file, found);
        true
    }

    /// The carrier a nature parameter bound by `Resolve<X, V>` stands for in a generic body: a carrier of the parameter that
    /// holds `V` (`X` when the bound is written `Resolve<X>`), resolved like the nature it becomes (§22.3). `None` for a
    /// bound whose types are refused.
    fn resolved_parameter_carrier(&mut self, param: DeclarationId) -> Option<CheckedType> {
        let table = crate::types::analog::nature::ResolveImpls::new(self).of(param);
        let entry = table.first()?.clone();
        self.state.result.resolve_tables.entry(param).or_insert(table);
        Some(CheckedType::Carrier { nature: param, value: Box::new(entry.value) })
    }

    /// The type a read of a port or a signal declaration has: a node is a node, a carrier gives
    /// the value it holds.
    pub(in crate::types) fn read_type(&mut self, decl: DeclarationId, ty: BodyTypeId) -> Option<CheckedType> {
        match self.port_type(ty)? {
            carrier @ CheckedType::Carrier { .. } => {
                let held = self.modules().generated_type(decl, carrier.clone());
                self.state.result.carriers.insert(decl, held);
                let CheckedType::Carrier { value, .. } = carrier else { return None };
                Some(*value)
            }
            // an array of carriers reads as the array of their values; an array of nodes is the array itself
            array @ CheckedType::Array(..) if array.is_carrier_element() => {
                let held = self.modules().generated_type(decl, array.clone());
                self.state.result.carriers.insert(decl, held);
                Some(array.read_value())
            }
            node => Some(node),
        }
    }

    /// Whether `expr` reads a port or a signal of a placed child (`c.p`, `c.bus.valid`, an element of one), which is none of
    /// the module being checked. A field of a bundle of its own is not one.
    pub(in crate::types) fn reads_a_placed_child(&mut self, expr: BodyExpressionId) -> bool {
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) | BodyExpressionKind::Index { expression: inner, .. } => self.reads_a_placed_child(*inner),
            BodyExpressionKind::Field { .. } if self.modules().is_field_of_a_bundle_reference(expr) => false,
            BodyExpressionKind::Field { .. } if self.state.design.bundle_place(expr).is_some_and(|place| self.state.design.leaf_owner(place.declaration).is_some()) => false,
            BodyExpressionKind::Field { resolution, .. } => matches!(resolution, PomResolution::Declaration(_)) || self.state.design.child_bundle_place(expr).is_some(),
            _ => false,
        }
    }

    /// The port or signal `expr` reads, through parentheses, with the type of its declaration.
    pub(in crate::types) fn declared_port(&mut self, expr: BodyExpressionId) -> Option<(DeclarationId, CheckedType)> {
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) => self.declared_port(*inner),
            // one element of an array of carriers, of nodes or of references of a type parameter (CV-24): what the element is, of the array's
            // declaration
            // a range of them is the array of their values, which names no carrier (§1.5.9)
            BodyExpressionKind::Index { index, .. } if matches!(self.state.design.expression_node(*index).kind, BodyExpressionKind::Range { .. }) => None,
            BodyExpressionKind::Index { expression: base, .. } => match self.declared_port(*base)? {
                (decl, CheckedType::Array(element, _)) if element.is_carrier_element() || self.modules().takes_reference(element.innermost()) => Some((decl, *element)),
                _ => None,
            },
            BodyExpressionKind::Path(path) => {
                let Some(PomResolution::Declaration(decl)) = self.state.design.path_node(*path).segments.last().map(|s| s.resolution) else { return None };
                if self.state.design.is_bundle_owner(decl) || self.state.design.is_bundle_group(decl) {
                    return None;
                }
                let ty = match &self.state.design.declaration_data(decl).kind {
                    DeclarationKind::Port(p) => p.value_type,
                    DeclarationKind::Signal(s) => s.value_type,
                    // a handle is the carrier the caller passes, a bound reference the one it stands for (§3.1.5)
                    DeclarationKind::FnParam(_) | DeclarationKind::Binding(_) => return self.modules().handle_type(decl).filter(|t| !self.modules().is_bundle_type(t)).map(|t| (decl, t)),
                    _ => return None,
                };
                let declared = self.port_type(ty)?;
                Some((decl, self.modules().generated_read(expr, decl, declared)))
            }
            // a field of a bundle handle: the carrier or node the `struct` field declares (`references.rs`)
            BodyExpressionKind::Field { .. } if self.modules().is_field_of_a_bundle_reference(expr) => self.modules().bundle_handle_field(expr).filter(|(_, ty)| !self.modules().is_bundle_type(ty)),
            // a field of a bundle port or signal: the carrier or node its leaf stands for (§7 rule 12), at an element of an array of
            // bundles the element of the leaf (`rx[k].valid`)
            BodyExpressionKind::Field { .. } if let Some(place) = self.state.design.bundle_place(expr).filter(|place| self.state.design.leaf_owner(place.declaration).is_some()) => self.modules().bundle_field_type(&place),
            // a field of a `pub` bundle of a placed child (`c.bus.valid`)
            BodyExpressionKind::Field { .. } if let Some((_, place)) = self.state.design.child_bundle_place(expr) => match self.state.design.leaf_owner(place.declaration).is_some() {
                true => self.modules().bundle_field_type(&place),
                false => None,
            },
            // `c.state`: a `pub` port or signal of a placed child (§8.2.8), one written in generation the array of its elements.
            BodyExpressionKind::Field { resolution: PomResolution::Declaration(decl), .. } => {
                let ty = match &self.state.design.declaration_data(*decl).kind {
                    DeclarationKind::Port(p) => p.value_type,
                    DeclarationKind::Signal(s) => s.value_type,
                    _ => return None,
                };
                let (decl, declared) = (*decl, self.port_type(ty)?);
                Some((decl, self.modules().generated_type(decl, declared)))
            }
            _ => None,
        }
    }

    /// The type a path's first segment names when it is the owner of an associated item
    /// (`T::WIDTH`, `T::default()`): a built-in scalar type, a struct or an enum. `None` for any
    /// other segment.
    pub(in crate::types) fn path_owner_type(&mut self, file: FileId, span: Span, owner: PomResolution) -> Option<CheckedType> {
        match owner {
            owner if let Some(primitive) = self.state.design.language_items().primitive(owner) => CheckedType::primitive(primitive).filter(|ty| *ty != CheckedType::Event),
            PomResolution::Declaration(decl) if self.generics().parameter_owner(owner).is_some() => Some(CheckedType::Param(decl)),
            PomResolution::Declaration(decl) if matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Enum(_)) => self.expressions().enum_type(decl, file, span),
            PomResolution::Declaration(decl) if matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Struct(_)) => self.expressions().struct_type(decl, file, span),
            _ => None,
        }
    }

    /// `T::WIDTH` written with a `Repr` type `T` as its first segment: the level count
    /// of `T`, a const `u32` (§2), known at the instantiation when `T` reads a parameter. `None` when `expr` is not such a path, so
    /// the caller reports it as it reports any other built-in name.
    pub(in crate::types) fn width_read(&mut self, expr: BodyExpressionId) -> Option<CheckedType> {
        let node = self.state.design.expression_node(expr).clone();
        let BodyExpressionKind::Path(path) = &node.kind else { return None };
        let segments = self.state.design.path_node(*path).segments.clone();
        let [owner, member] = segments.as_slice() else { return None };
        if !self.state.design.is_library_member(member, LanguageItem::ReprWidth) {
            return None;
        }
        let file = self.file_of_expression(expr);
        // `G::<[(); 3]>::WIDTH`: the arguments written on the owner are the type's
        let owner_type = if owner.arguments.is_some() { self.expressions().path_owner_type(expr)? } else { self.path_owner_type(file, node.span, owner.resolution)? };
        if let CheckedType::Param(param) = owner_type {
            return self.generics().parameter_width(param, file, node.span);
        }
        if owner_type.has_param() {
            // `Option::<T>::WIDTH`: known when `T` is
            return self.trait_typing().has_repr(&owner_type).then(|| {
                self.state.result.open_widths.insert(expr, owner_type);
                CheckedType::UnsignedInteger(32)
            });
        }
        let levels = self.trait_typing().repr_levels(&owner_type)?;
        self.state.result.widths.insert(expr, levels);
        Some(CheckedType::UnsignedInteger(32))
    }

    /// `s.others()` written on a carrier of a one-driver nature is `E0224` naming the carrier: the
    /// method reads the drives of a resolved carrier other than the module's own, and a one-driver
    /// carrier has no other (§5.2.7). Returns whether the rule fired, so the caller stops there; a
    /// resolved carrier is not this rule's (until the resolved carriers are typed it stays `P0001`).
    pub(in crate::types) fn others_on_one_driver(&mut self, expr: BodyExpressionId, recv: BodyExpressionId, args: &[BodyArgument]) -> bool {
        let Some((decl, CheckedType::Carrier { nature, value })) = self.declared_port(recv) else { return false };
        let is_shared = self.shared_value(&CheckedType::Param(nature)).is_some();
        if is_shared || !NatureRules::of_carrier(&self.state.traits, nature, &value).one_driver {
            return false;
        }
        let file = self.file_of_expression(expr);
        let span = self.state.design.expression_node(expr).span;
        let name = self.state.design.declaration_data(decl).name.as_ref().map_or("", |n| n.text.as_str()).to_string();
        let nature_name = self.state.design.declaration_data(nature).name.as_ref().map_or("", |n| n.text.as_str()).to_string();
        let message = format!("`{name}.others()`: `{name}` is a carrier of `{nature_name}`, which has no `resolve`, so it has one drive and no other to read (§5.2.7)");
        self.coded(file, "E0224", span, message, "`others()` on a one-driver carrier");
        for arg in args {
            self.expressions().infer(arg.value);
        }
        true
    }

    /// `c.prev()` on a discrete carrier: the value before its most recent change, of the
    /// carrier's value type (§5.3). On a node it is `E0230`.
    pub(in crate::types) fn prev_read(&mut self, expr: BodyExpressionId, recv: BodyExpressionId, args: &[BodyArgument]) -> Option<CheckedType> {
        let file = self.file_of_expression(expr);
        let span = self.state.design.expression_node(expr).span;
        match self.history_value(recv) {
            Ok(value) => {
                self.expressions().apply(expr, &[], args)?;
                self.state.result.builtins.insert(expr, Builtin::Prev);
                self.expressions().receiver_once(recv);
                Some(value)
            }
            Err(Some(CheckedType::Node(_))) => {
                self.coded(file, "E0230", span, "`prev()` applies to a discrete carrier: a node has no past (§5.3.2)".to_string(), "`prev()` on a node");
                None
            }
            Err(other) => self.no_carrier_impl((file, span), "prev", "Changes<V>", "E0230", other),
        }
    }

    /// `s.others()` on a resolved carrier (§5.2.7): the resolution of every drive but this module's
    /// own, of the nature's `value` type. The one-driver carrier was `E0224` before this is asked.
    pub(in crate::types) fn others_read(&mut self, expr: BodyExpressionId, recv: BodyExpressionId, args: &[BodyArgument]) -> Option<CheckedType> {
        let file = self.file_of_expression(expr);
        let span = self.state.design.expression_node(expr).span;
        let carrier = self.modules().carrier_named(recv);
        let Some(value) = carrier.as_ref().and_then(|carrier| self.shared_value(carrier)) else {
            return self.no_carrier_impl((file, span), "others", "Shared<V>", "E0224", carrier);
        };
        self.expressions().apply(expr, &[], args)?;
        self.state.result.builtins.insert(expr, Builtin::Others);
        self.expressions().receiver_once(recv);
        Some(value)
    }

    /// The code of the carrier method `method` called on a receiver `receiver` that has no impl of the trait `needed`
    /// (§5.1.7): `E0211` on an array of carriers (the call is written on an element), else `code`, the code the
    /// method's own row gives (`E0230` for `changed` and `prev`, `E0224` for `others`). Always `None`.
    pub(in crate::types) fn no_carrier_impl(&mut self, call: (crate::pom::FileId, crate::msl::Span), method: &str, needed: &str, code: &'static str, receiver: Option<CheckedType>) -> Option<CheckedType> {
        let (file, span) = call;
        if matches!(receiver, Some(CheckedType::Array(..))) {
            let message = format!("`{method}()` applies to one carrier: on an array of carriers it is written on an element, `lines[k].{method}()` (§5.1.7)");
            self.coded(file, "E0211", span, message, "a carrier method on an array of carriers");
        } else {
            let message = format!("`{method}()` needs a receiver with an impl of `{needed}`; this receiver has none (§5.1.7)");
            self.coded(file, code, span, message, "a receiver with no impl of the trait of this method");
        }
        None
    }
}
