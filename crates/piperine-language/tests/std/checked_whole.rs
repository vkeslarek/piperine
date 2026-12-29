//! Scope: the standard library passes the check every crate passes, bodies included. One design imports every namespace of the
//! embedded library, `std::spice` and `std::mcu` too, and `Types::check_model` types every module, function, `const`, `impl`,
//! struct and enum of it by the rules of a project; one finding fails the test and is printed with its file.
//!
//! What `std` alone may write, each by a rule of the specification, and none of them a body the check skips:
//!
//! - `extern "intrinsic"` on an item, and the `#[stage]` that goes with it (§3 rule 10, Appendix A.1; elsewhere `E0125`);
//! - an `impl` of an intrinsic trait (`Nature`, `Fn`, `Probe`, `RecordFields`, `As`, `Changes`, `Shared`, `Conserved`) and of
//!   `Integer`, `RecordValue` and `TableRow` (§3.7.7; elsewhere `E0187`);
//! - an inherent `impl` on a primitive type or on a type form, which `std` declares (§3.1.9, §3.7.7; elsewhere `E0187`);
//! - `#[on_demand]` on a namespace (§3.6.2, Appendix A.1).

use piperine_language::pom::{Design, DesignDiagnostic};
use piperine_language::types::Types;

use crate::on_demand::WholeLibrary;

/// The check of the whole embedded library.
struct LibraryCheck;

impl LibraryCheck {
    /// Each finding as `file:offset code message`, for the message of a failure.
    fn written(design: &Design, findings: &[DesignDiagnostic]) -> Vec<String> {
        findings
            .iter()
            .map(|finding| {
                let path = design.files()[finding.file.index()].path().map(|path| path.display().to_string()).unwrap_or_default();
                format!("{path}:{} {} {}", finding.diagnostic.span().start, finding.diagnostic.code, finding.diagnostic)
            })
            .collect()
    }
}

#[test]
fn every_body_of_the_embedded_library_passes_the_check_of_a_crate() {
    let design = Design::builder().source("top.msl", WholeLibrary::top()).build();
    assert!(design.std_crate().find("spice::mosfet").is_some_and(|found| found.as_namespace().is_some_and(|namespace| !namespace.items().is_empty())), "`std::spice` is read");
    if let Err(findings) = Types::check_model(&design) {
        panic!("the standard library breaks its own rules:\n{}", LibraryCheck::written(&design, &findings).join("\n"));
    }
}
