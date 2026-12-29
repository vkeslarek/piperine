//! The field types of each stream over the elaborated design (§19 rule 12): a stream is global, so a field of one name
//! has one type at every site of every instance (`E0605`). The checker judges the types a definition writes
//! (`types/module/streams.rs`); here each instance has its own, so a generic width or a stream given by a parameter is judged.

use std::collections::BTreeMap;

use piperine_ir::ValueType;

use crate::msl::Span;
use crate::pom::FileId;
use crate::types::StreamFieldConflict;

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
        let conflict = StreamFieldConflict {
            key: &key,
            found: &self.state.builder.written(&value_type).to_string(),
            fixed: &self.state.builder.written(&first.value_type).to_string(),
            first_site: "another site",
            at,
            first: (first.file, first.span),
        };
        let diagnostic = conflict.diagnostic(self.state.design);
        self.report(at.0, diagnostic);
        false
    }
}
