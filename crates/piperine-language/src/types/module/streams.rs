//! The streams of the design (§19 rule 12): a stream is global, so a field of one name has one type at every site of the
//! stream, in any module or function (`E0605`). A field whose type names a generic parameter is judged by elaboration,
//! which has the type of each instance (`elaboration/digital/stream_fields.rs`).

use std::collections::BTreeMap;

use crate::msl::{Diagnostic, ForeignLabel, Span};
use crate::pom::{DeclarationId, DeclarationKind, Design, FileId};

use super::record::TypedRecordSite;
use super::ModuleTyping;
use crate::types::CheckedType;

/// The first site that gave a field of a stream its type: what a later site is held to.
struct FirstSite {
    /// The field's type there.
    value_type: CheckedType,
    /// The module or function the site is written in.
    owner: DeclarationId,
    /// The file of the site.
    file: FileId,
    /// Where the field is written.
    span: Span,
}

impl ModuleTyping<'_, '_> {
    /// One field has one type per stream in the design (`E0605`, §19 rule 12): the sites of the modules and of the
    /// functions they call, the library's read first, so the one that disagrees is the model's own.
    pub(in crate::types) fn record_conflicts(&mut self) {
        let mut firsts: BTreeMap<(String, String), FirstSite> = BTreeMap::new();
        for owner in self.record_owners() {
            for site in self.sites_of(owner) {
                for (field, value_type, span, file) in site.fields {
                    // a float literal's width is settled once every declaration is checked (§1.4.4)
                    let value_type = self.state.literals.with_widths(&value_type);
                    if value_type.has_param() {
                        continue;
                    }
                    let key = (site.stream.clone(), field);
                    match firsts.get(&key) {
                        Some(first) if first.value_type != value_type => {
                            let diagnostic = self.field_conflict(&key, &value_type, (file, span), first);
                            self.report(file, diagnostic);
                        }
                        Some(_) => {}
                        None => {
                            firsts.insert(key, FirstSite { value_type, owner, file, span });
                        }
                    }
                }
            }
        }
    }

    /// Every module of the design and every function one calls that reaches `emit`, each once, a function before what
    /// calls it.
    fn record_owners(&self) -> Vec<DeclarationId> {
        let modules = self.state.result.reached.iter().copied().filter(|d| matches!(self.state.design.declaration_data(*d).kind, DeclarationKind::Module(_)));
        let mut owners = Vec::new();
        for module in modules {
            let mut reached = Vec::new();
            self.called_from(module, &mut reached, &mut vec![module]);
            reached.push(module);
            for owner in reached {
                if !owners.contains(&owner) {
                    owners.push(owner);
                }
            }
        }
        owners
    }

    /// The sites written in the module or function `owner`.
    fn sites_of(&self, owner: DeclarationId) -> Vec<TypedRecordSite> {
        self.state.modules.records.sites.iter().filter(|site| site.owner == owner).cloned().collect()
    }

    /// `E0605` at `at`, where the field `key` (stream, name) has type `found`, naming the `first` site too.
    fn field_conflict(&self, key: &(String, String), found: &CheckedType, at: (FileId, Span), first: &FirstSite) -> Diagnostic {
        let owner = self.state.design.declaration_data(first.owner).name.as_ref().map_or_else(|| "a module".to_string(), |name| format!("`{}`", name.text));
        let conflict = StreamFieldConflict {
            key,
            found: &found.name(self.state.design),
            fixed: &first.value_type.name(self.state.design),
            first_site: &format!("the site in {owner}"),
            at,
            first: (first.file, first.span),
        };
        conflict.diagnostic(self.state.design)
    }
}

/// Two sites of a stream that give one field two types (`E0605`, §19 rule 12).
pub(crate) struct StreamFieldConflict<'a> {
    /// The stream and the field.
    pub(crate) key: &'a (String, String),
    /// The field's type at the refused site, as written.
    pub(crate) found: &'a str,
    /// The field's type at the first site, as written.
    pub(crate) fixed: &'a str,
    /// What the message calls the first site.
    pub(crate) first_site: &'a str,
    /// The refused site.
    pub(crate) at: (FileId, Span),
    /// The first site.
    pub(crate) first: (FileId, Span),
}

impl StreamFieldConflict<'_> {
    /// The diagnostic at the refused site, labelling the first one too.
    pub(crate) fn diagnostic(&self, design: &Design) -> Diagnostic {
        let (stream, field) = self.key;
        let message = format!("the field `{field}` of the stream `{stream}` has type `{}` here and `{}` at {} (§19 rule 12)", self.found, self.fixed, self.first_site);
        let mut diagnostic = Diagnostic::new("E0605", message, self.at.1, "a field with two types");
        let (file, span) = self.first;
        if file == self.at.0 {
            diagnostic = diagnostic.with_label(span, "the other site of the stream");
        } else {
            let data = design.file_data(file);
            diagnostic.foreign.push(ForeignLabel { name: data.name.clone(), text: data.text.clone(), span, label: "the other site of the stream".to_string() });
        }
        diagnostic
    }
}
