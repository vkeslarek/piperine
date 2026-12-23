//! Scope: the types of the functions over a carrier (Part IV §14 rule 3a, Part II §5.3.12): `ddt`, `delay`, `convolve` and
//! `last_accepted` take the nodes of a branch and never a value, which has no past.

use piperine_language::pom::DesignDiagnostic;
use piperine_language_fixtures::checked::CheckedSource;

/// The sources of a module `Top` with two electrical nodes and one of another nature.
struct HistorySource;

impl HistorySource {
    /// `Top` with the `analog` block `body`, after the items `items`.
    fn design(items: &str, body: &str) -> String {
        format!("{items}\nmodule Top(a: Electrical, b: Electrical, t: Thermal) {{ c: f64 = 1p; signal q: Charge; }}\nanalog for Top {{ charge(q) +> c * v(a, b); {body} }}")
    }

    /// The one diagnostic of `Top` with `body`, with the text it is reported at.
    fn refused(body: &str) -> (DesignDiagnostic, String) {
        let src = HistorySource::design("", body);
        let mut found = CheckedSource::standard_expected_diagnostics(&src);
        assert_eq!(found.len(), 1, "{body}: {:?}", CheckedSource::messages(&found));
        let at = CheckedSource::snippet(&src, &found[0]).to_string();
        (found.remove(0), at)
    }
}

/// The call of each function over a carrier whose carrier is `CARRIER`.
const CALLS: [&str; 4] = ["ddt(CARRIER)", "delay(CARRIER, 1n)", "convolve(CARRIER, |lag| lag, 1.0, |f| (1.0, 0.0))", "last_accepted(CARRIER)"];

#[test]
fn hist01_ac2_f64_expression_place_carrier_e0187() {
    for call in CALLS {
        // a value: the help names the signal that replaces it
        let (found, at) = HistorySource::refused(&format!("let y = {};", call.replace("CARRIER", "c * v(a, b)")));
        assert_eq!((found.diagnostic.code.as_ref(), at.as_str()), ("E0187", "c * v(a, b)"), "{call}");
        let name = call.split('(').next().expect("a name");
        let help = found.diagnostic.help.expect("a help");
        assert_eq!(help, format!("give the value a carrier: `signal q: Tracked; potential(q) +> c * v(a, b);`, then `{name}(q)`"));
        // a probe: the help names the nodes it reads
        let (found, at) = HistorySource::refused(&format!("let y = {};", call.replace("CARRIER", "v(a, b)")));
        assert_eq!((found.diagnostic.code.as_ref(), at.as_str()), ("E0187", "v(a, b)"), "{call}");
        assert_eq!(found.diagnostic.help.expect("a help"), format!("name the branch the probe reads: `{name}(a, b)`"));
        // a value bound to a name has no past either
        let (found, at) = HistorySource::refused(&format!("let x = v(a, b); let y = {};", call.replace("CARRIER", "x")));
        assert_eq!((found.diagnostic.code.as_ref(), at.as_str()), ("E0187", "x"), "{call}");
    }
}

#[test]
fn a_carrier_and_the_branch_of_two_type() {
    let body = "let x: f64 = ddt(q) + ddt(a) + ddt(a, b) + ddt(a, gnd) + ddt(a, None) + ddt(b: b, a: a); let d: f64 = delay(a, 1n, b: b) + delay(q, 1n, 2n); \
                let l: f64? = last_accepted(a, b); let k: f64 = convolve(a, |lag| lag, 1.0, |f| (1.0, 0.0), b: b);";
    assert_eq!(CheckedSource::standard_outcome(&HistorySource::design("", body)), Vec::new());
}

#[test]
fn the_nodes_of_a_branch_are_of_one_nature_and_the_second_is_a_node() {
    let (found, at) = HistorySource::refused("let y = ddt(a, t);");
    assert_eq!((found.diagnostic.code.as_ref(), at.as_str()), ("E0240", "ddt(a, t)"));
    let (found, at) = HistorySource::refused("let y = delay(a, 1n, b: v(b));");
    assert_eq!((found.diagnostic.code.as_ref(), at.as_str()), ("E0180", "v(b)"));
}

#[test]
fn a_tolerance_given_to_ddt_is_refused_by_the_one_argument_rule() {
    // §14.5.2: as the second argument it binds `b`, as a third there is no parameter, and no parameter has the name
    let (found, at) = HistorySource::refused("let y = ddt(q, 1e-9);");
    assert_eq!((found.diagnostic.code.as_ref(), at.as_str()), ("E0180", "1e-9"));
    assert_eq!(HistorySource::refused("let y = ddt(a, b, 1e-9);").0.diagnostic.code, "E0141");
    assert_eq!(HistorySource::refused("let y = ddt(q, abstol: 1e-9);").0.diagnostic.code, "E0140");
}
