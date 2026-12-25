//! The invariants of arrays of carriers and of nodes: an element form names an
//! array carrier, its index is an integer, a constant index lies below the count, a whole read is typed as the
//! array of its elements' values, an element event names an element below the count, and an array of nodes names
//! consecutive body nodes `name[k]` (`name[r][c]` for a nested one), in the order of their indexes: an array generation made
//! may lack some (§8.2.7).

use super::walk::CodeWalk;
use super::{IdCheck, TypeCheck};
use crate::ids::ExpressionId;
use crate::model::{BodyData, CommitTarget, ElementNames, Expression, IrOrigin, Projection, ModelTypeKind, ValueType};

impl TypeCheck<'_> {
    /// An element read of carrier `carrier` at `index`: `form` names the read in the message, `value_type` is the type the
    /// expression records and `want_bool` says it is `x[k].changed()` (a `bool`) rather than a value of the element.
    pub(super) fn element_read(&mut self, walk: &CodeWalk, origin: &IrOrigin, form: &str, carrier: u32, index: ExpressionId, value_type: &ValueType, want_bool: bool) {
        if !walk.owner.in_body {
            self.wrong(walk, origin.clone(), format!("{form} outside a body"));
            return;
        }
        let Some(element) = walk.owner.bounds.carriers.get(carrier as usize) else {
            self.wrong(walk, origin.clone(), format!("{form} of carrier {carrier}, out of range ({} carriers)", walk.owner.bounds.carriers.len()));
            return;
        };
        let Some(count) = walk.owner.bounds.counts.get(carrier as usize).copied().flatten() else {
            self.wrong(walk, origin.clone(), format!("{form} of carrier {carrier}, which is no array of carriers"));
            return;
        };
        let want = if want_bool { ValueType::Bool } else { element.clone() };
        self.own(walk, origin, value_type, &want);
        self.index_in_range(walk, origin, form, index, count);
    }

    /// `index` is an integer expression, and when it is a constant it is below `count` (owns the run-time case).
    pub(super) fn index_in_range(&mut self, walk: &CodeWalk, origin: &IrOrigin, form: &str, index: ExpressionId, count: u64) {
        if let Some(got) = self.reader.type_of(index) {
            if !got.is_integer() {
                self.wrong(walk, origin.clone(), format!("the index of {form} must be an integer, found {got}"));
            }
        }
        if let Some(Expression::Integer(n)) = self.reader.ir.expressions.get(index.index()).map(|d| &d.kind) {
            if *n < 0 || *n as u128 >= count as u128 {
                self.wrong(walk, origin.clone(), format!("the constant index {n} of {form} is out of range for an array of {count}"));
            }
        }
    }

    /// The element `element` of an element event names an array carrier of the body, below its count.
    pub(super) fn element_event(&mut self, item: &str, origin: &IrOrigin, body: &BodyData, carrier: u32, element: u64) {
        match body.carriers.get(carrier as usize) {
            None => self.findings.report(item.to_string(), origin.clone(), format!("element event of carrier {carrier}, out of range ({} carriers)", body.carriers.len())),
            Some(c) => match c.count {
                None => self.findings.report(item.to_string(), origin.clone(), format!("element event of carrier {}, which is no array of carriers", c.name)),
                Some(count) if element >= count => {
                    self.findings.report(item.to_string(), origin.clone(), format!("element event {element} of carrier {}, out of range for an array of {count}", c.name))
                }
                Some(_) => {}
            },
        }
    }

    /// The type of the levels `path` names inside a value of type `value_type`: a field of a struct or a tuple, an element of
    /// a value array (an integer index, a constant one below the length). `Err` names the first step that fails.
    pub(super) fn projected(&self, value_type: &ValueType, path: &[Projection]) -> Result<ValueType, String> {
        let mut at = value_type.clone();
        for step in path {
            at = match (step, &at) {
                (Projection::Field(k), ValueType::Tuple(parts)) => {
                    parts.get(*k as usize).cloned().ok_or_else(|| format!("field {k} of a tuple of {}", parts.len()))?
                }
                (Projection::Field(k), ValueType::Struct(id)) => match self.reader.ir.types.get(id.index()).map(|t| &t.kind) {
                    Some(ModelTypeKind::Struct { fields, .. }) => {
                        fields.get(*k as usize).map(|(_, value_type)| value_type.clone()).ok_or_else(|| format!("field {k} of a struct of {}", fields.len()))?
                    }
                    _ => return Err(format!("field {k} of a type that is no struct")),
                },
                (Projection::Index(index), ValueType::Array(element, length)) => {
                    if self.reader.type_of(*index).is_some_and(|t| !t.is_integer()) {
                        return Err("an index that is no integer".to_string());
                    }
                    if let Some(Expression::Integer(n)) = self.reader.ir.expressions.get(index.index()).map(|d| &d.kind) {
                        if *n < 0 || *n as u128 >= *length as u128 {
                            return Err(format!("the constant index {n} of an array of {length}"));
                        }
                    }
                    (**element).clone()
                }
                (step, value_type) => return Err(format!("{step:?} into a value of type {value_type}")),
            };
        }
        Ok(at)
    }

    /// The type a commit or a definition of carrier `carrier` (holding `value_type`) writes through `element` and `path`: the
    /// carrier's whole value, an element of an array carrier, or the levels the projections name inside either. `None`
    /// after reporting a target that does not fit the carrier.
    pub(super) fn written_type(
        &mut self,
        walk: &CodeWalk,
        origin: &IrOrigin,
        carrier: u32,
        value_type: &ValueType,
        element: Option<&dyn ElementOf>,
        path: &[Projection],
    ) -> Option<ValueType> {
        let count = walk.owner.bounds.counts.get(carrier as usize).copied().flatten();
        let base = match (count, element) {
            (Some(count), Some(element)) => {
                element.check(self, walk, origin, count);
                value_type.clone()
            }
            (Some(_), None) => {
                // the ABI commits through an element (ABI §8.6): a statement's range is inside one element
                self.wrong(walk, origin.clone(), format!("a whole array of carriers (carrier {carrier}) cannot be committed or defined; name an element"));
                return None;
            }
            (None, Some(_)) => {
                self.wrong(walk, origin.clone(), format!("an element of carrier {carrier}, which is no array of carriers"));
                return None;
            }
            (None, None) => value_type.clone(),
        };
        if let Some(Projection::Index(index)) =
            path.iter().find(|step| matches!(step, Projection::Index(i) if !matches!(self.reader.ir.expressions.get(i.index()).map(|d| &d.kind), Some(Expression::Integer(_)))))
        {
            self.wrong(walk, origin.clone(), format!("a run-time index {index:?} into the value of carrier {carrier}: a commit's byte range is fixed in the shape"));
            return None;
        }
        match self.projected(&base, path) {
            Ok(written) => Some(written),
            Err(what) => {
                self.wrong(walk, origin.clone(), format!("a target of carrier {carrier} that does not fit it: {what}"));
                None
            }
        }
    }

    /// The target of a commit: its element (an expression) and its steps.
    pub(super) fn commit_type(&mut self, walk: &CodeWalk, origin: &IrOrigin, carrier: u32, value_type: &ValueType, target: Option<&CommitTarget>) -> Option<ValueType> {
        match target {
            None => self.written_type(walk, origin, carrier, value_type, None, &[]),
            Some(target) => {
                let element = target.element.map(ExpressionElement);
                self.written_type(walk, origin, carrier, value_type, element.as_ref().map(|e| e as &dyn ElementOf), &target.path)
            }
        }
    }

    /// The type a definition of carrier `carrier` writes through `element` and `path`.
    pub(super) fn drive_type(&mut self, walk: &CodeWalk, origin: &IrOrigin, carrier: u32, value_type: &ValueType, element: Option<u64>, path: &[Projection]) -> Option<ValueType> {
        let element = element.map(ConstantElement);
        self.written_type(walk, origin, carrier, value_type, element.as_ref().map(|e| e as &dyn ElementOf), path)
    }
}

impl IdCheck<'_> {
    /// The subscripts of `node`, an element of the array `array`: `[1, 0]` for `ps[1][0]`; `None` for any other name.
    fn element_subscripts(array: &str, node: &str) -> Option<Vec<u32>> {
        let written = node.strip_prefix(array)?.strip_prefix('[')?.strip_suffix(']')?;
        written.split("][").map(|subscript| subscript.parse().ok()).collect()
    }

    /// The arrays of nodes of `body`: each names `count` consecutive nodes, `name[0]` to `name[count - 1]` (`name[0][0]` on for a
    /// nested array), each index after the one before; one generation made lacks the elements no iteration elaborated. A
    /// carrier's `count` is never zero, and the names of its elements are one for each.
    pub(super) fn carrier_arrays(&mut self, item: &str, body: &BodyData) {
        for array in &body.node_arrays {
            let end = array.first as u64 + array.count as u64;
            if array.count == 0 || end > body.nodes.len() as u64 {
                self.findings.report(item.to_string(), array.origin.clone(), format!("array of nodes {} holds nodes {}..{end}, out of range ({} nodes)", array.name, array.first, body.nodes.len()));
                continue;
            }
            let mut last: Option<Vec<u32>> = None;
            for k in 0..array.count {
                let node = &body.nodes[(array.first + k) as usize];
                let subscripts = Self::element_subscripts(&array.name, &node.name).filter(|subscripts| last.as_ref().is_none_or(|last| last.len() == subscripts.len() && last < subscripts));
                if subscripts.is_none() {
                    self.findings.report(item.to_string(), array.origin.clone(), format!("node {} of the array {} is named {}, which is no element after the one before it", array.first + k, array.name, node.name));
                    break;
                }
                last = subscripts;
            }
        }
        for carrier in &body.carriers {
            if carrier.count == Some(0) {
                self.findings.report(format!("{item} carrier {}", carrier.name), carrier.origin.clone(), format!("carrier {} is an array of no element", carrier.name));
            }
        }
        for names in &body.element_names {
            self.element_names(item, body, names);
        }
    }

    /// The names of the elements of one array of carriers: of an array the body has, one place for each of its elements, ascending
    /// and inside the lengths.
    fn element_names(&mut self, item: &str, body: &BodyData, names: &ElementNames) {
        let Some(count) = body.carriers.iter().find(|carrier| carrier.name == names.name).and_then(|carrier| carrier.count) else {
            self.findings.report(item.to_string(), names.origin.clone(), format!("the element names of {}, which is no array of carriers", names.name));
            return;
        };
        let fits = match &names.held {
            Some(held) => held.len() as u64 == count && held.windows(2).all(|pair| pair[0] < pair[1]) && held.last().is_none_or(|last| *last < names.places()),
            None => names.places() == count,
        };
        if !fits {
            self.findings.report(item.to_string(), names.origin.clone(), format!("the element names of {} do not name its {count} elements", names.name));
        }
    }

    /// The windows of arrays of carriers a placement gives its child's carrier ports: parallel to the bindings, each
    /// naming an array carrier of the parent and a run (or one element) inside it.
    pub(super) fn child_windows(&mut self, item: &str, body: &BodyData) {
        for (ci, windows) in body.child_windows.iter().enumerate() {
            // a child given no window (the list is empty) binds whole arrays and scalars only
            if windows.is_empty() {
                continue;
            }
            let Some(child) = body.children.get(ci) else {
                self.findings.report(item.to_string(), body.origin.clone(), format!("windows of child {ci}, out of range ({} children)", body.children.len()));
                continue;
            };
            let bound = body.child_carriers.get(ci).map_or(&[][..], Vec::as_slice);
            if windows.len() != bound.len() {
                self.findings.report(item.to_string(), child.origin.clone(), format!("child {} has {} windows for {} carrier bindings", child.name, windows.len(), bound.len()));
                continue;
            }
            for (port, (window, binding)) in windows.iter().zip(bound).enumerate() {
                let Some(window) = window else { continue };
                let count = binding.and_then(|c| body.carriers.get(c as usize)).and_then(|c| c.count);
                let Some(count) = count else {
                    self.findings.report(item.to_string(), child.origin.clone(), format!("child {}: port {port} has a window of a carrier that is no array of carriers", child.name));
                    continue;
                };
                let length = window.length.unwrap_or(1);
                if length == 0 || window.first.checked_add(length).is_none_or(|end| end > count) {
                    self.findings.report(
                        item.to_string(),
                        child.origin.clone(),
                        format!("child {}: port {port} has the window {}..+{length} of an array of {count}", child.name, window.first),
                    );
                }
            }
        }
    }
}

/// An element of an array carrier a commit or a definition names, checked against the array's count.
pub(super) trait ElementOf {
    /// Reports an element that does not fit an array of `count`.
    fn check(&self, checker: &mut TypeCheck<'_>, walk: &CodeWalk, origin: &IrOrigin, count: u64);
}

/// A commit's element: an integer expression, constant or not.
pub(super) struct ExpressionElement(ExpressionId);

impl ElementOf for ExpressionElement {
    fn check(&self, checker: &mut TypeCheck<'_>, walk: &CodeWalk, origin: &IrOrigin, count: u64) {
        checker.index_in_range(walk, origin, "a commit's element", self.0, count);
    }
}

/// A definition's element: a constant (a definition's index folds at elaboration).
pub(super) struct ConstantElement(u64);

impl ElementOf for ConstantElement {
    fn check(&self, checker: &mut TypeCheck<'_>, walk: &CodeWalk, origin: &IrOrigin, count: u64) {
        if self.0 >= count {
            checker.wrong(walk, origin.clone(), format!("the element {} of a definition is out of range for an array of {count}", self.0));
        }
    }
}
