//! `LinkTarget`: the library an `extern "cosim"` module names with `#[link("file", model = "name")]` (Part III §8.5.9),
//! resolved as `include_str!` resolves its file (§20, `IncludedFiles`): relative to the directory of the source file that
//! declares the module, an absolute path as it is. The language never opens the library: the host does when it opens the
//! design. A missing, repeated or malformed `#[link]` (an empty file included), or a relative path in a source with no directory, is `E0372` at elaboration.

use std::path::{Path, PathBuf};

use super::ValueLowering;
use super::files::IncludedFiles;
use crate::msl::ast::Literal;
use crate::msl::{Diagnostic, Span};
use crate::pom::{AttributeArgumentNode, AttributeInputNode, AttributeNode, DeclarationId, DeclarationKind, Design};

/// The library and the model an extern module's `#[link]` names, the path resolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkTarget {
    /// The library file, resolved against the directory of the declaring source.
    library: PathBuf,
    /// The model of the library, `model = "name"`; `None` when the link names none.
    model: Option<String>,
}

/// Why an extern module has no [`LinkTarget`]: `E0372` (§8.5.9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExternalLinkFault {
    /// The module has no `#[link]`.
    Missing,
    /// The `#[link]` names no file: its first argument is not a string, or is the empty string.
    NoFile,
    /// The module has more than one `#[link]`: one module runs from one library.
    Repeated {
        /// The file of the first `#[link]`, as the source writes it.
        first: String,
        /// The file of the second `#[link]`, as the source writes it.
        second: String,
    },
    /// The `#[link]` has an argument other than the file and `model = "name"`, written as `written`.
    UnknownArgument {
        /// The argument as the source writes it.
        written: String,
    },
    /// The file is a relative path and the declaring source has no directory to resolve it against.
    NoDirectory {
        /// The path as the source wrote it.
        path: PathBuf,
    },
}

impl ExternalLinkFault {
    /// The code of the diagnostic (§8.5 errors table).
    pub const CODE: &'static str = "E0372";

    /// The message of the diagnostic, naming the module `module`.
    pub fn message(&self, module: &str) -> String {
        match self {
            ExternalLinkFault::Missing => format!("the extern module `{module}` has no `#[link(\"file\")]`: it names the library the module runs from (§8.5.9)"),
            ExternalLinkFault::NoFile => format!("the `#[link]` of `{module}` names no file: its first argument is the library's path as a string (§8.5.9)"),
            ExternalLinkFault::Repeated { first, second } => {
                format!("the extern module `{module}` has two `#[link]`s, `{first}` and `{second}`: one module runs from one library (§8.5.9)")
            }
            ExternalLinkFault::UnknownArgument { written } => format!("the `#[link]` of `{module}` has the argument `{written}`: it takes the file and `model = \"name\"` only (§8.5.9)"),
            ExternalLinkFault::NoDirectory { path } => {
                format!("the library `{}` of `{module}` cannot be found: the source that declares it has no directory to resolve it against (§8.5.9)", path.display())
            }
        }
    }
}

impl LinkTarget {
    /// The link of the extern module `module` of `design`, or why it has none.
    pub fn of(design: &Design, module: DeclarationId) -> Result<LinkTarget, ExternalLinkFault> {
        let data = design.declaration_data(module);
        let links: Vec<&AttributeNode> = data.meta.attributes.iter().filter(|attribute| LinkTarget::is_link(design, attribute)).collect();
        let link = match links.as_slice() {
            [] => return Err(ExternalLinkFault::Missing),
            [only] => *only,
            [first, second, ..] => return Err(ExternalLinkFault::Repeated { first: LinkTarget::file_text(first), second: LinkTarget::file_text(second) }),
        };
        let written = LinkTarget::file_of(link).ok_or(ExternalLinkFault::NoFile)?;
        let AttributeInputNode::List(arguments) = &link.input else { return Err(ExternalLinkFault::NoFile) };
        let model = arguments.iter().skip(1).try_fold(None, |model, argument| LinkTarget::model_of(design, model, argument))?;
        let source = design.file_data(data.file).path.clone();
        let library = IncludedFiles::resolved(source.as_deref(), &written).ok_or_else(|| ExternalLinkFault::NoDirectory { path: PathBuf::from(&written) })?;
        Ok(LinkTarget { library, model })
    }

    /// The library file, resolved.
    pub fn library(&self) -> &Path {
        &self.library
    }

    /// The model the link names, when it names one.
    pub fn model(&self) -> Option<&str> {
        self.model.as_deref()
    }

    /// The file `link` names: its first argument, a string that is not empty.
    fn file_of(link: &AttributeNode) -> Option<String> {
        let AttributeInputNode::List(arguments) = &link.input else { return None };
        let Some(AttributeArgumentNode::Literal(file)) = arguments.first() else { return None };
        file.str_value().filter(|written| !written.is_empty())
    }

    /// The file of `link` as a message shows it; `no file` when it names none.
    fn file_text(link: &AttributeNode) -> String {
        LinkTarget::file_of(link).unwrap_or_else(|| "no file".to_string())
    }

    /// Whether `attribute` is `#[link(..)]`.
    fn is_link(design: &Design, attribute: &AttributeNode) -> bool {
        matches!(design.path_node(attribute.path).segments.as_slice(), [only] if only.name.text == LinkTarget::ATTRIBUTE)
    }

    /// The name of the attribute (Appendix A.1).
    const ATTRIBUTE: &'static str = "link";

    /// The key of the model argument (§8.5.9: the only key).
    const MODEL_KEY: &'static str = "model";

    /// `model` after one more argument: `model = "name"` gives it; any other argument, or a second `model`, is a fault.
    fn model_of(design: &Design, model: Option<String>, argument: &AttributeArgumentNode) -> Result<Option<String>, ExternalLinkFault> {
        match argument {
            AttributeArgumentNode::NameValue(key, value) if key.text == LinkTarget::MODEL_KEY && model.is_none() => {
                value.str_value().map(Some).ok_or_else(|| ExternalLinkFault::UnknownArgument { written: format!("{} = ..", key.text) })
            }
            AttributeArgumentNode::NameValue(key, _) => Err(ExternalLinkFault::UnknownArgument { written: format!("{} = ..", key.text) }),
            AttributeArgumentNode::Path(path) => {
                Err(ExternalLinkFault::UnknownArgument { written: design.path_node(*path).segments.iter().map(|segment| segment.name.text.as_str()).collect::<Vec<_>>().join("::") })
            }
            AttributeArgumentNode::Literal(literal) => Err(ExternalLinkFault::UnknownArgument { written: LinkTarget::literal_text(literal) }),
        }
    }

    /// A literal argument as a message shows it.
    fn literal_text(literal: &Literal) -> String {
        literal.str_value().map_or_else(|| "a literal".to_string(), |text| format!("{text:?}"))
    }
}

impl ValueLowering<'_, '_, '_> {
    /// Resolves the `#[link]` of every reached `extern "cosim"` module (§8.5.9). A module with no link target is `E0372` at
    /// its `#[link]`, or at the module when it has none; the library itself is never opened here.
    pub(in crate::elaboration) fn resolve_links(&mut self, reached: &[DeclarationId]) {
        let cosim: Vec<DeclarationId> =
            reached.iter().copied().filter(|module| matches!(&self.state.design.declaration_data(*module).kind, DeclarationKind::Module(m) if m.abi.as_ref().is_some_and(Literal::is_cosim_abi))).collect();
        for module in cosim {
            if let Err(fault) = LinkTarget::of(self.state.design, module) {
                let data = self.state.design.declaration_data(module);
                let name = data.name.as_ref().map_or("?", |name| name.text.as_str()).to_string();
                // a repeated link is reported at the second one, every other fault at the first
                let shown = if matches!(fault, ExternalLinkFault::Repeated { .. }) { 1 } else { 0 };
                let span: Span = data.meta.attributes.iter().filter(|attribute| LinkTarget::is_link(self.state.design, attribute)).nth(shown).map_or(data.span, |link| link.span);
                let file = data.file;
                self.report(file, Diagnostic::new(ExternalLinkFault::CODE, fault.message(&name), span, "the library is named here"));
            }
        }
    }
}
