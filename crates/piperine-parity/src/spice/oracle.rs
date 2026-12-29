//! The gate on the version of the oracle: the library is written from one release of ngspice, and a
//! comparison with another release proves nothing about it, so a spice target run against another says so and does not pass.

use std::sync::OnceLock;

use piperine_language::pom::Design;

use crate::ngspice::Ngspice;

/// The release the parity targets of `std::spice` compare with.
pub struct SpiceOracle;

impl SpiceOracle {
    /// The release `std::spice::NGSPICE_VERSION` names (`ngspice-47`), read from the library itself once for the process:
    /// a walk of a matrix asks for it before each case it is given by name.
    pub fn reference_version() -> &'static str {
        static VERSION: OnceLock<String> = OnceLock::new();
        VERSION.get_or_init(SpiceOracle::version_of_the_library)
    }

    /// The value of `std::spice::NGSPICE_VERSION`.
    fn version_of_the_library() -> String {
        let design = Design::builder().source("reference.msl", "use std::spice as library;\n").build();
        let constant = design.std_crate().find("spice::NGSPICE_VERSION").and_then(|found| found.as_const()).expect("std::spice declares NGSPICE_VERSION");
        constant.value().expect("NGSPICE_VERSION has a value").text().trim_matches('"').to_string()
    }

    /// Whether a version line (`** ngspice-44.2 : Circuit level simulation program`) reports the reference release; the
    /// refusal names both.
    pub fn check(reported: &str) -> Result<(), String> {
        let reference = SpiceOracle::reference_version();
        let token = reported.split_whitespace().find(|word| word.starts_with("ngspice-"));
        match token {
            Some(found) if found == reference || found.strip_prefix(reference).is_some_and(|rest| rest.starts_with('.')) => Ok(()),
            Some(found) => Err(format!("the installed ngspice reports `{found}`, and std::spice is written from `{reference}`: install {reference}, or point PIPERINE_NGSPICE at it")),
            None => Err(format!("the installed ngspice reports no version (`{}`), and std::spice is written from `{reference}`", reported.trim())),
        }
    }

    /// The gate over a located oracle: a disabled comparison (`PIPERINE_NGSPICE=skip`) passes it, as it passes every
    /// parity target, and prints its own line.
    pub fn gate(oracle: &Ngspice) -> Result<(), String> {
        match oracle.reported_version() {
            None => Ok(()),
            Some(reported) => SpiceOracle::check(&reported),
        }
    }
}
