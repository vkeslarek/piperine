//! Named variadic parameters (Part I §3.2.11 to §3.2.15): a function's last parameter written `..name: F`, `F` a type
//! parameter of the function bounded by `RecordFields`. At a call, the arguments past the ones that bind the other
//! parameters are **fields**: `name: value` naming no optional parameter, or a bare identifier meaning `name: name`. The
//! fields form an anonymous record type ([`CheckedType::Record`]), which is the call's `F`; each field's type implements
//! `RecordValue`, and no name is written twice (`E0604`). In a body, the named variadic is passed whole to another call,
//! `..name`, after its own fields; it is read nowhere else (`E0145`).

use crate::msl::Span;
use crate::pom::{BodyArgument, DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, FileId, FnParamData, PomResolution};

use super::ExpressionTyping;
use crate::types::generics::bounds::BoundCheck;
use crate::types::{GenericSignature, RecordArgument, RecordField, RecordType, CheckedType};

/// Where one argument of a call of a function with a named variadic stands (§3.2.12).
enum FieldPosition {
    /// It binds one of the other parameters.
    Parameter,
    /// It is the field of this name.
    Field(String),
    /// It is neither, and `E0145` is reported.
    Refused,
}

/// The arguments of one call of a function that declares a named variadic, taken apart: the ones that bind its other
/// parameters, and the record type its fields form.
pub(in crate::types) struct RecordCall {
    /// The arguments that bind the parameters before the named variadic, as written.
    pub(in crate::types) bound: Vec<BodyArgument>,
    /// The anonymous record type of the fields (§3.2.13).
    pub(in crate::types) record: CheckedType,
}

impl ExpressionTyping<'_, '_> {
    /// The type of the named variadic `param` of `function`, written `written` (§3.2.11): the last parameter, the only
    /// one, and of a type parameter of `function` bounded by `RecordFields`. Anything else is `E0144` and `None`.
    pub(in crate::types) fn named_variadic_type(&mut self, function: DeclarationId, param: DeclarationId, written: Option<CheckedType>) -> Option<CheckedType> {
        let (file, span) = (self.state.design.declaration_data(param).file, self.state.design.declaration_data(param).span);
        let params: Vec<DeclarationId> = self.state.design.declaration_data(function).children.iter().copied().filter(|child| matches!(self.state.design.declaration_data(*child).kind, DeclarationKind::FnParam(_))).collect();
        if params.last() != Some(&param) {
            self.coded(file, "E0144", span, "a named variadic is the last parameter of its function (§3.2.11)".to_string(), "a parameter follows the named variadic");
            return None;
        }
        let written = written?;
        let own = GenericSignature::of(self.state.design, function).parameters().iter().any(|parameter| CheckedType::Param(parameter.declaration) == written);
        if !own || !BoundCheck::new(self.checker).is_record_fields(&written) {
            let message = format!("the type of a named variadic is a type parameter of its function bounded by `RecordFields`, not `{}` (§3.2.11)", written.name(self.state.design));
            self.coded(file, "E0144", span, message, "not a type parameter bounded by `RecordFields`");
            return None;
        }
        Some(written)
    }

    /// The arguments of the call `expr` of `function`, whose named variadic is `variadic`, taken apart (§3.2.12): the
    /// positional ones up to the count of the other parameters and the named ones that name a parameter bind it; the
    /// others are fields, recorded for the elaborator. `None` after a diagnostic, every argument still typed.
    pub(in crate::types) fn record_call(&mut self, expr: BodyExpressionId, function: DeclarationId, variadic: DeclarationId, args: &[BodyArgument]) -> Option<RecordCall> {
        let file = self.file_of_expression(expr);
        let others = self.state.design.declaration_data(function).children.iter().filter(|child| **child != variadic && matches!(self.state.design.declaration_data(**child).kind, DeclarationKind::FnParam(_))).count();
        let (mut bound, mut fields) = (Vec::new(), Vec::new());
        let mut record = RecordType { fields: Vec::new(), forward: None };
        let mut ok = true;
        for (index, arg) in args.iter().enumerate() {
            if record.forward.is_some() {
                let message = "`..name` closes the fields of a call: no argument follows it (§3.2.15)".to_string();
                self.coded(file, "E0145", arg.span, message, "an argument after `..name`");
                self.infer(arg.value);
                ok = false;
            } else if arg.forward {
                let forward = self.forward_of(file, arg);
                ok &= forward.is_some();
                if let Some((parameter, given)) = forward {
                    record.forward = Some(given);
                    fields.push(RecordArgument::Forward { variadic: parameter });
                }
            } else {
                match self.field_position(file, arg, index < others) {
                    FieldPosition::Parameter => bound.push(arg.clone()),
                    FieldPosition::Field(name) => match self.typed_field(file, arg, name, &record) {
                        Some(field) => {
                            fields.push(RecordArgument::Field { name: field.name.clone(), value: arg.value });
                            record.fields.push(field);
                        }
                        None => ok = false,
                    },
                    FieldPosition::Refused => ok = false,
                }
            }
        }
        if !ok {
            return None;
        }
        self.state.result.record_arguments.insert(expr, fields);
        Some(RecordCall { bound, record: CheckedType::Record(record) })
    }

    /// Whether the parameter `parameter` is optional: its type implements `Omittable` (§3.2.2).
    fn is_optional_parameter(&mut self, parameter: DeclarationId) -> bool {
        let Some(written) = self.state.design.declared_type(parameter) else { return false };
        self.lower_type_quietly(written).is_some_and(|ty| self.omission(&ty).is_some())
    }

    /// Where the argument `arg`, written neither `..name` nor after one, stands in a call of a function with a named
    /// variadic (§3.2.12): it binds a parameter when it names an optional one or is positional within the count of the
    /// other parameters (`within`); else it is a field, named or a bare identifier, and anything else is `E0145`.
    fn field_position(&mut self, file: FileId, arg: &BodyArgument, within: bool) -> FieldPosition {
        match (&arg.name, arg.resolution) {
            (Some(_), PomResolution::Declaration(parameter)) if self.is_optional_parameter(parameter) => FieldPosition::Parameter,
            (Some(written), _) => FieldPosition::Field(written.text.clone()),
            (None, _) if within => FieldPosition::Parameter,
            (None, _) => match self.bare_identifier(arg.value) {
                Some(name) => FieldPosition::Field(name),
                None => {
                    let message = "a field of a named variadic is written `name: value` or as an identifier (§3.2.12)".to_string();
                    self.coded(file, "E0145", arg.span, message, "neither `name: value` nor an identifier");
                    self.infer(arg.value);
                    FieldPosition::Refused
                }
            },
        }
    }

    /// The field `name` the argument `arg` writes, typed: a name already in `record` is `E0604`, a type that does not
    /// implement `RecordValue` `E0606` (§3.2.12, §3.2.13). `None` after a diagnostic.
    fn typed_field(&mut self, file: FileId, arg: &BodyArgument, name: String, record: &RecordType) -> Option<RecordField> {
        let typed = self.infer(arg.value);
        if record.fields.iter().any(|field| field.name == name) {
            let message = format!("the field `{name}` is written twice in one call (§3.2.12)");
            self.coded(file, "E0604", arg.span, message, "a field name that is not free");
            return None;
        }
        let ty = typed?;
        // `()` implements `RecordValue` (H.8 rule 7), but no stream field of width 0 is carried yet: the field stays refused here, where it
        // was, until the elaborator lowers one (NAME-08 AC 3, T195)
        if ty == CheckedType::Unit || !BoundCheck::new(self.checker).carries_record_value(&ty) {
            let message = if ty == CheckedType::Unit {
                format!("the field `{name}` has type `()`, which implements `RecordValue` with a width of 0, and no field of a stream carries one (§3.2.13)")
            } else {
                format!("the field `{name}` has type `{}`, which does not implement `RecordValue` (§3.2.13)", ty.name(self.state.design))
            };
            self.coded(file, "E0606", arg.span, message, "no field type");
            return None;
        }
        Some(RecordField { name, value_type: ty })
    }

    /// The name of `value` when it is a bare identifier, a path of one segment and no generic arguments (§3.2.12).
    fn bare_identifier(&self, value: BodyExpressionId) -> Option<String> {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(value).kind else { return None };
        match self.state.design.path_node(*path).segments.as_slice() {
            [segment] if segment.arguments.is_none() => Some(segment.name.text.clone()),
            _ => None,
        }
    }

    /// The named variadic `..name` forwards and its type parameter: a named variadic of the function the call stands in
    /// (§3.2.15). Anything else is `E0145`.
    fn forward_of(&mut self, file: FileId, arg: &BodyArgument) -> Option<(DeclarationId, DeclarationId)> {
        let named = match self.state.design.expression_node(arg.value).kind {
            BodyExpressionKind::Path(path) => self.state.design.path_node(path).segments.last().map(|segment| segment.resolution),
            _ => None,
        };
        let variadic = match named {
            Some(PomResolution::Declaration(decl)) if matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::FnParam(FnParamData::Variadic { .. })) => Some(decl),
            _ => None,
        };
        let given = variadic.and_then(|decl| match self.state.result.locals.get(&decl) {
            Some(CheckedType::Param(parameter)) => Some((decl, *parameter)),
            _ => None,
        });
        if let Some((_, parameter)) = given {
            self.state.result.expressions[arg.value.index()] = Some(CheckedType::Param(parameter));
        }
        if given.is_none() && variadic.is_none() {
            self.forward_outside_variadic(file, arg.span);
        }
        given
    }

    /// `E0145` for `..name` where no named variadic is given: its name is no named variadic, or the callee declares
    /// none (§3.2.15).
    pub(in crate::types) fn forward_outside_variadic(&mut self, file: FileId, span: Span) {
        let message = "`..name` forwards a named variadic of the enclosing function to a function that declares one (§3.2.15)".to_string();
        self.coded(file, "E0145", span, message, "no named variadic to forward");
    }

    /// `E0145` for every argument written `..name` of a call whose callee, named by the expression `callee`, declares no
    /// named variadic (§3.2.15): whether there was one.
    pub(in crate::types) fn refuse_forward(&mut self, file: FileId, callee: BodyExpressionId, args: &[BodyArgument]) -> bool {
        if matches!(self.callee_resolution(callee), Some(PomResolution::Declaration(decl)) if self.state.design.named_variadic(decl).is_some()) {
            return false;
        }
        let forwards: Vec<Span> = args.iter().filter(|arg| arg.forward).map(|arg| arg.span).collect();
        for span in &forwards {
            self.forward_outside_variadic(file, *span);
        }
        !forwards.is_empty()
    }

    /// `E0145` for a read of the named variadic `param` anywhere but `..name` (§3.2.15): its fields are passed whole, so
    /// the record is no value of the body, and the read has no type.
    pub(in crate::types) fn variadic_read(&mut self, file: FileId, span: Span, param: DeclarationId) -> Option<CheckedType> {
        let name = self.state.design.declaration_data(param).name.as_ref().map_or_else(String::new, |name| name.text.clone());
        let message = format!("the named variadic `{name}` is passed whole to another call, written `..{name}`, and read nowhere else (§3.2.15)");
        self.coded(file, "E0145", span, message, "a named variadic read as a value");
        None
    }
}
