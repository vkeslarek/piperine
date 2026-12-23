//! Which `impl Resolve<X, V>` a drive of a nature picks (§5.2.15): the one whose `X` is the type
//! the drive holds (`E0180` when none is, `E0181` for a literal several accept). Two drives of one carrier holding
//! different types are `E0225`, which the elaborator reports once the drives of a net are known.

use crate::pom::{BodyExpressionId, DeclarationId};
use crate::types::analog::nature::{ResolveImpl, ResolveImpls};
use crate::types::check::Checker;
use crate::types::CheckedType;

/// The choice of an `impl Resolve` for one drive, made through the checker.
pub(in crate::types) struct ResolveChoice<'checker, 'design> {
    /// The checker the choice is made through.
    checker: &'checker mut Checker<'design>,
}

impl<'checker, 'design> ResolveChoice<'checker, 'design> {
    /// The choice of a drive, asked through `checker`.
    pub(in crate::types) fn new(checker: &'checker mut Checker<'design>) -> Self {
        ResolveChoice { checker }
    }

    /// The `impl` a drive of a part of a carrier of `nature` that holds a `carried` picks: `impl Resolve<V>`, whose drives are of
    /// the type the carrier reads. `None` after `E0180` at `value` when the nature has none.
    pub(in crate::types) fn pick_carried(&mut self, (nature, carried): (DeclarationId, &CheckedType), value: BodyExpressionId) -> Option<ResolveImpl> {
        let picked = ResolveImpls::new(self.checker).of_carrier(nature, carried).into_iter().find(|candidate| candidate.driven == *carried);
        if picked.is_none() {
            let design = self.checker.state.design;
            let name = design.declaration_data(nature).name.as_ref().map_or_else(String::new, |name| name.text.clone());
            let (file, span) = (self.checker.file_of_expression(value), design.expression_node(value).span);
            let message = format!("a drive of a part of a carrier of `{name}` is a drive of the type it reads, `{0}`, and `{name}` has no `impl Resolve<{0}>` (§5.2.15)", carried.name(design));
            self.checker.coded(file, "E0180", span, message, "no drive of this type");
            self.checker.expressions().infer(value);
        }
        picked
    }

    /// The `impl` the drive `value` of a carrier of `nature` that holds a `carried` picks (§5.2.15), among those written for the
    /// nature with that argument: the one whose `X` is the type of the expression. A type no `impl` takes is `E0180` naming the nature and the types its
    /// `impl`s take; a literal several `impl`s accept is `E0181`. The pick is recorded for the
    /// elaborator; `None` after a report.
    ///
    /// `(held, levels)` is what the place reads: for a whole array of carriers, of `levels` levels, the value is the array of the
    /// drives of its elements, each an `X`.
    pub(in crate::types) fn pick(&mut self, (nature, carried): (DeclarationId, &CheckedType), (held, levels): (&CheckedType, usize), value: BodyExpressionId) -> Option<ResolveImpl> {
        let written = |driven: &CheckedType| held.with_element(levels, driven);
        let design = self.checker.state.design;
        let impls = ResolveImpls::new(self.checker).of_carrier(nature, carried);
        let nature_name = design.declaration_data(nature).name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let takes = impls.iter().map(|candidate| format!("`{}`", candidate.driven.name(design))).collect::<Vec<_>>().join(", ");
        let (file, span) = (self.checker.file_of_expression(value), design.expression_node(value).span);
        let picked = match impls.as_slice() {
            [] => return None,
            [only] => {
                let mark = self.checker.state.diagnostics.count();
                self.checker.expressions().check_as(value, &written(&only.driven), "E0180");
                self.checker.state.diagnostics.annotate_since(mark, "E0180", &format!(": a drive of `{nature_name}` is a `{}` (its `impl Resolve`, §5.2.15)", only.driven.name(design)));
                only.clone()
            }
            several => {
                let bare = self.checker.expressions().integer_literal_text(value).filter(|text| text.chars().all(|c| c.is_ascii_digit() || c == '_'));
                let accepting: Vec<&ResolveImpl> = match &bare {
                    Some(_) => several.iter().filter(|candidate| matches!(candidate.driven, CheckedType::UnsignedInteger(_) | CheckedType::Integer(_))).collect(),
                    None => {
                        let found = self.checker.expressions().infer(value)?;
                        several.iter().filter(|candidate| found.fits(&written(&candidate.driven))).collect()
                    }
                };
                match accepting.as_slice() {
                    [] => {
                        let message = format!("a drive of `{nature_name}` has no `impl Resolve` that takes it: the `impl`s of `{nature_name}` take {takes} (§5.2.15)");
                        self.checker.coded(file, "E0180", span, message, "no `impl Resolve` takes this type");
                        return None;
                    }
                    [one] => {
                        if bare.is_some() {
                            self.checker.expressions().check_as(value, &written(&one.driven), "E0180");
                        }
                        (*one).clone()
                    }
                    ambiguous => {
                        let names = ambiguous.iter().map(|candidate| format!("`{}`", candidate.driven.name(design))).collect::<Vec<_>>().join(", ");
                        let message = format!("this literal fits more than one `impl Resolve` of `{nature_name}`: {names}; write its type (§5.2.15)");
                        self.checker.coded(file, "E0181", span, message, "an ambiguous literal");
                        self.checker.expressions().infer(value);
                        return None;
                    }
                }
            }
        };
        self.checker.state.result.drive_impls.insert(value, picked.implementation);
        Some(picked)
    }
}
