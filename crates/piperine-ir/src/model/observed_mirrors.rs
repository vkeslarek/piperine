//! The mirrors an observed `let` reads the elements of an array of carriers through (§21 rule 5, ABI §7.3 condition 3).
//! The variable's writer is an analog function, and an analog function reads no array pin: each element its value reads
//! is a single carrier `<array>$analog[<element>]` of the body, defined as that element, exactly as an `analog` block
//! reads one. The mirrors are made when a host asks for the `let` (`Ir::with_observed`), so a body whose `let` no host
//! reads has none. An element chosen at run time is that index into the array of every element's mirror.

use std::collections::{BTreeMap, BTreeSet};

use crate::ids::{BodyId, ExpressionId, IrNetId, StatementId};
use crate::model::{Carrier, CarrierRole, Drive, Expression, ExpressionData, Ir, IrOrigin, NetData, Statement, ValueType};

/// Which value of an element a read takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MirroredPart {
    /// The value the element holds.
    Value,
    /// The value it held before its last change.
    Previous,
}

impl MirroredPart {
    /// The read of this part of the single carrier `mirror`.
    fn read(self, mirror: u32) -> Expression {
        match self {
            MirroredPart::Value => Expression::Carrier(mirror),
            MirroredPart::Previous => Expression::Previous(mirror),
        }
    }
}

/// The mirrors of one body, made as the reads of its observed `let`s ask for them.
pub(crate) struct ObservedMirrors<'ir> {
    /// The design the mirrors are added to.
    ir: &'ir mut Ir,
    /// The body whose `let`s are read.
    body: BodyId,
    /// The mirror of each element read so far, by array carrier and element.
    mirrors: BTreeMap<(u32, u64), u32>,
}

impl<'ir> ObservedMirrors<'ir> {
    /// Makes the observable `at` of `body` read every element of an array of carriers through its mirror. The value of a
    /// body `let` is lowered for its observable alone, in the statements of the observation that give the locals it reads, so its
    /// expressions are rewritten where they stand; that of an `analog` `let` is a local, which the block computed from mirrors
    /// already.
    pub(crate) fn observe(ir: &'ir mut Ir, body: BodyId, at: usize) {
        let Some(observable) = ir.bodies.get(body.index()).and_then(|data| data.observables.get(at)) else { return };
        let root = observable.expression;
        let mut mirrors = ObservedMirrors { ir, body, mirrors: BTreeMap::new() };
        for read in mirrors.reached_from(root) {
            mirrors.rewrite(read);
        }
    }

    /// The expressions `root` evaluates, itself among them, through its blocks and closures and through the statements of the
    /// observation that give the locals it reads.
    fn reached_from(&self, root: ExpressionId) -> BTreeSet<ExpressionId> {
        let givers = self.observation_givers();
        let mut seen = BTreeSet::new();
        let mut expressions = vec![root];
        let mut statements: Vec<StatementId> = Vec::new();
        loop {
            if let Some(id) = expressions.pop() {
                if let Some(data) = self.ir.expressions.get(id.index()).filter(|_| seen.insert(id)) {
                    expressions.extend(data.kind.operands());
                    statements.extend_from_slice(data.kind.statements());
                    if let Expression::Local(local) = data.kind {
                        statements.extend(givers.get(&local).into_iter().flatten());
                    }
                }
            } else if let Some(id) = statements.pop() {
                expressions.extend(self.ir.statements.get(id.index()).map(Statement::operands).unwrap_or_default());
            } else {
                return seen;
            }
        }
    }

    /// The statements of the observation of the body that bind or write each local, themselves or in what they hold.
    fn observation_givers(&self) -> BTreeMap<u32, Vec<StatementId>> {
        let mut givers: BTreeMap<u32, Vec<StatementId>> = BTreeMap::new();
        for statement in &self.ir.bodies[self.body.index()].observation {
            let (mut statements, mut expressions, mut seen) = (vec![*statement], Vec::new(), BTreeSet::new());
            while let Some(id) = statements.pop() {
                let Some(kind) = self.ir.statements.get(id.index()) else { continue };
                match kind {
                    Statement::Let { local, .. } => givers.entry(*local).or_default().push(*statement),
                    Statement::Assign { place, .. } => givers.entry(place.local).or_default().push(*statement),
                    _ => {}
                }
                expressions.extend(kind.operands());
                while let Some(id) = expressions.pop() {
                    let Some(data) = self.ir.expressions.get(id.index()).filter(|_| seen.insert(id)) else { continue };
                    expressions.extend(data.kind.operands());
                    statements.extend_from_slice(data.kind.statements());
                }
            }
        }
        givers
    }

    /// Replaces the read `id` when it reads an array of carriers: one element, or the whole array.
    fn rewrite(&mut self, id: ExpressionId) {
        let data = self.ir.expressions[id.index()].clone();
        let read = match data.kind {
            Expression::Carrier(carrier) if self.count(carrier).is_some() => self.every_element(carrier, MirroredPart::Value, &data.origin),
            Expression::CarrierElement { carrier, index } => self.element(carrier, index, MirroredPart::Value, &data.origin),
            Expression::ElementPrevious { carrier, index } => self.element(carrier, index, MirroredPart::Previous, &data.origin),
            _ => return,
        };
        self.ir.expressions[id.index()].kind = read;
    }

    /// The length of the array of carriers `carrier`; `None` for a single one.
    fn count(&self, carrier: u32) -> Option<u64> {
        self.ir.bodies[self.body.index()].carriers.get(carrier as usize)?.count
    }

    /// `part` of the element `index` of `carrier`: its mirror when the index is a constant, else that index into the array
    /// of every element's.
    fn element(&mut self, carrier: u32, index: ExpressionId, part: MirroredPart, origin: &IrOrigin) -> Expression {
        let constant = match self.ir.expressions.get(index.index()).map(|data| &data.kind) {
            Some(Expression::Integer(at)) => u64::try_from(*at).ok(),
            _ => None,
        };
        match constant {
            Some(at) => part.read(self.mirror(carrier, at)),
            None => {
                let elements = self.every_element(carrier, part, origin);
                let value_type = ValueType::Array(Box::new(self.element_type(carrier)), self.count(carrier).unwrap_or(0));
                Expression::Index { expression: self.expression(elements, value_type, origin), index }
            }
        }
    }

    /// The array of `part` of every element of `carrier`.
    fn every_element(&mut self, carrier: u32, part: MirroredPart, origin: &IrOrigin) -> Expression {
        let value_type = self.element_type(carrier);
        let elements = (0..self.count(carrier).unwrap_or(0)).map(|at| {
            let read = part.read(self.mirror(carrier, at));
            self.expression(read, value_type.clone(), origin)
        });
        Expression::Array(elements.collect())
    }

    /// The type one element of `carrier` holds.
    fn element_type(&self, carrier: u32) -> ValueType {
        self.ir.bodies[self.body.index()].carriers[carrier as usize].value_type.clone()
    }

    /// Adds an expression to the design.
    fn expression(&mut self, kind: Expression, value_type: ValueType, origin: &IrOrigin) -> ExpressionId {
        self.ir.expressions.push(ExpressionData { kind, value_type, origin: origin.clone() });
        ExpressionId(self.ir.expressions.len() as u32 - 1)
    }

    /// The mirror of the element `at` of `carrier`: the one an `analog` block of the body made, or a new one.
    fn mirror(&mut self, carrier: u32, at: u64) -> u32 {
        if let Some(mirror) = self.mirrors.get(&(carrier, at)) {
            return *mirror;
        }
        let held = self.ir.bodies[self.body.index()].carriers[carrier as usize].clone();
        let name = CarrierRole::analog_mirror_name(&held.name, at);
        let made = self.ir.bodies[self.body.index()].carriers.iter().position(|known| known.role == CarrierRole::Internal && known.name == name);
        let mirror = match made {
            Some(known) => known as u32,
            None => self.add_mirror(carrier, at, name, held),
        };
        self.mirrors.insert((carrier, at), mirror);
        mirror
    }

    /// Adds the carrier `name`, defined as the element `at` of `carrier` (`held`), to the body, and its net to every
    /// instance of the body.
    fn add_mirror(&mut self, carrier: u32, at: u64, name: String, held: Carrier) -> u32 {
        let index = self.expression(Expression::Integer(i128::from(at)), ValueType::UnsignedInteger(64), &held.origin);
        let value = self.expression(Expression::CarrierElement { carrier, index }, held.value_type.clone(), &held.origin);
        let body = &mut self.ir.bodies[self.body.index()];
        let mirror = body.carriers.len() as u32;
        body.drives.push(Drive { carrier: mirror, value, after: None, origin: held.origin.clone(), element: None, path: Vec::new() });
        body.carriers.push(Carrier { name: name.clone(), value_type: held.value_type.clone(), role: CarrierRole::Internal, initial_value: None, origin: held.origin.clone(), count: None });
        for (instance, placed) in self.ir.instances.iter_mut().enumerate().filter(|(_, placed)| placed.body == self.body) {
            placed.nets.push(IrNetId(self.ir.nets.len() as u32));
            self.ir.nets.push(NetData {
                path: format!("{}.{name}", placed.path),
                value_type: held.value_type.clone(),
                declared_by: crate::ids::InstanceId(instance as u32),
                initial_value: None,
                origin: held.origin.clone(),
                resolution: None,
            });
        }
        mirror
    }
}
