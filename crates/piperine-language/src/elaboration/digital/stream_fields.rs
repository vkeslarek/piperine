//! The field types of each stream over the elaborated design (§19 rule 12): a stream is global, so a field of one name
//! has one type at every site of every instance (`E0605`). The checker judges the types a definition writes
//! (`types/streams.rs`); here each instance has its own, so a generic width or a stream given by a parameter is judged.

use std::collections::BTreeMap;

use piperine_ir::ValueType;

use crate::msl::{Diagnostic, ForeignLabel, Span};
use crate::pom::FileId;

use super::DigitalLowering;

/// The first site that gave a field of a stream its type.
struct FieldSite {
    /// The field's type there.
    value_type: ValueType,
    /// The file of the site.
    file: FileId,
    /// Where the site is written.
    span: Span,
}

/// Per stream and field name, the site that fixed the field's type.
#[derive(Default)]
pub(in crate::elaboration) struct StreamFieldTypes {
    /// The first site of each (stream, field).
    first: BTreeMap<(String, String), FieldSite>,
}

impl DigitalLowering<'_, '_, '_> {
    /// Holds the field `key` (stream, name), of type `value_type` at `at`, to the type the design gave it first: `E0605`
    /// naming both sites when it differs. Whether it agrees.
    pub(super) fn one_type_per_field(&mut self, key: (String, String), value_type: ValueType, at: (FileId, Span)) -> bool {
        let Some(first) = self.state.digital.stream_fields.first.get(&key) else {
            self.state.digital.stream_fields.first.insert(key, FieldSite { value_type, file: at.0, span: at.1 });
            return true;
        };
        if first.value_type == value_type {
            return true;
        }
        let (stream, field) = &key;
        let (found, fixed) = (self.state.builder.written(&value_type), self.state.builder.written(&first.value_type));
        let message = format!("the field `{field}` of the stream `{stream}` has type `{found}` here and `{fixed}` at another site (§19 rule 12)");
        let mut diagnostic = Diagnostic::new("E0605", message, at.1, "a field with two types");
        if first.file == at.0 {
            diagnostic = diagnostic.with_label(first.span, "the other site of the stream");
        } else {
            let data = self.state.design.file_data(first.file);
            diagnostic.foreign.push(ForeignLabel { name: data.name.clone(), text: data.text.clone(), span: first.span, label: "the other site of the stream".to_string() });
        }
        self.report(at.0, diagnostic);
        false
    }
}
