//! `HostValue`: a value a host gives a param or a port, of any kind the language has. A batch carries the values of its points
//! as these: `JointParams::value` reads the ones a session opens with, and `Session::set` and `Session::drive` take one later.

use crate::failure::Failure;
use crate::table::TableCell;

/// A value a host gives a param or a port (host document B2.1).
#[derive(Debug, Clone, PartialEq)]
pub enum HostValue {
    /// A real number.
    Real(f64),
    /// An integer, exact.
    Integer(i128),
    /// A flag.
    Bool(bool),
    /// A text the param's type reads: the name of a variant (`Fast`), `None`, `Some(4)`.
    Text(String),
    /// The levels of a `Logic<N>`, one character of `0`, `1`, `x`, `z` each (`10xz`).
    Pattern(String),
}

impl HostValue {
    /// The whole number under which an `f64` holds each one: 2^53.
    pub(crate) const EVERY_INTEGER: f64 = 9_007_199_254_740_992.0;

    /// The number `text` writes, for a key that is read as an `f64`. `None` for a text that is no number; `E0802` for a whole number written
    /// digit by digit that no `f64` is: it would become another one.
    pub fn number(text: &str) -> Option<Result<f64, Failure>> {
        let number = text.parse::<f64>().ok()?;
        if HostValue::holds_digits(text, number) {
            return Some(Ok(number));
        }
        let message = format!("`{text}` is a whole number an `f64` does not hold, and it is read as one: the nearest is {number:.0}. An axis that lists its values holds every digit");
        Some(Err(Failure::Host { code: "E0802", message }))
    }

    /// Whether `number`, read from `text`, is what `text` writes; asked of a text that is digits alone, any other being a real.
    pub(crate) fn holds_digits(text: &str, number: f64) -> bool {
        let digits = text.strip_prefix(['-', '+']).unwrap_or(text);
        if digits.is_empty() || !digits.bytes().all(|digit| digit.is_ascii_digit()) {
            return true;
        }
        let significant = digits.trim_start_matches('0');
        format!("{:.0}", number.abs()) == if significant.is_empty() { "0" } else { significant }
    }

    /// The text a host would write for it: `1000`, `-3`, `true`, `Fast`, `10xz`. A real is the shortest decimal that reads
    /// back as the same value, with an exponent where the plain digits would be long (`1e-12`).
    pub fn shown(&self) -> String {
        match self {
            HostValue::Real(value) => {
                let text = format!("{value:?}");
                text.strip_suffix(".0").map_or_else(|| text.clone(), str::to_string)
            }
            HostValue::Integer(value) => value.to_string(),
            HostValue::Bool(value) => value.to_string(),
            HostValue::Text(text) | HostValue::Pattern(text) => text.clone(),
        }
    }

    /// The value as the refusal of a write shows it: a real bare, any other value in backticks, as the host wrote it.
    pub(crate) fn refused_as(&self) -> String {
        match self {
            HostValue::Real(value) => value.to_string(),
            other => format!("`{}`", other.shown().trim()),
        }
    }

    /// The cell of a table that shows it.
    pub fn cell(&self) -> TableCell {
        match self {
            HostValue::Real(value) => TableCell::Real(*value),
            HostValue::Integer(value) => TableCell::Integer(*value),
            HostValue::Bool(value) => TableCell::Bool(*value),
            HostValue::Text(text) | HostValue::Pattern(text) => TableCell::Text(text.clone()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use piperine_parity::compile_cache::CompileCache;

    use super::HostValue;
    use crate::compiled_design::CompiledDesign;
    use crate::failure::Failure;
    use crate::project::Project;
    use crate::request::RequestOverrides;
    use crate::session::Session;
    use crate::table::TableCell;

    /// Sessions of `tests/fixtures/bounded_params.msl`, whose `t.x` has the `where` `x >= 0.0` and `t.v_release` the `where`
    /// `v_release < v_pick`.
    struct BoundedParams;

    impl BoundedParams {
        /// The session of a point that sets `values`, before its run.
        fn at(values: &[(&str, HostValue)]) -> Result<Session, Failure> {
            let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/bounded_params.msl");
            let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
            let overrides = RequestOverrides { analysis: Some("op".into()), top: Some("Top".into()), ..RequestOverrides::default() };
            let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
            let design = CompiledDesign::build(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
            let values: Vec<(String, HostValue)> = values.iter().map(|(path, value)| (path.to_string(), value.clone())).collect();
            design.session_at(&spec, &values)
        }

        /// The value the session holds for the param at `path`.
        fn held(session: &Session, path: &str) -> TableCell {
            session.metadata().params.into_iter().find(|param| param.path == path).unwrap_or_else(|| panic!("no param {path}")).value
        }
    }

    #[test]
    fn each_kind_has_the_text_a_host_writes() {
        let cases = [
            (HostValue::Real(1000.0), "1000"),
            (HostValue::Real(0.1), "0.1"),
            (HostValue::Real(-2.5e-12), "-2.5e-12"),
            (HostValue::Integer(-3), "-3"),
            (HostValue::Bool(true), "true"),
            (HostValue::Text("Fast".into()), "Fast"),
            (HostValue::Pattern("10xz".into()), "10xz"),
        ];
        for (value, text) in cases {
            assert_eq!(value.shown(), text, "{value:?}");
        }
    }

    #[test]
    fn each_kind_has_its_cell() {
        assert_eq!(HostValue::Real(1000.0).cell(), TableCell::Real(1000.0));
        assert_eq!(HostValue::Integer(-3).cell(), TableCell::Integer(-3));
        assert_eq!(HostValue::Bool(true).cell(), TableCell::Bool(true));
        assert_eq!(HostValue::Text("Fast".into()).cell(), TableCell::Text("Fast".into()));
        assert_eq!(HostValue::Pattern("10xz".into()).cell(), TableCell::Text("10xz".into()));
    }

    #[test]
    fn smo17_a_value_is_written_as_its_kind() {
        // an integer goes through the text, which the type of the param reads
        let session = BoundedParams::at(&[("t.x", HostValue::Real(3.0)), ("t.v_pick", HostValue::Integer(4))]).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!(BoundedParams::held(&session, "Top.t.x"), TableCell::Real(3.0));
        assert_eq!(BoundedParams::held(&session, "Top.t.v_pick"), TableCell::Real(4.0));
        match BoundedParams::at(&[("t.x", HostValue::Real(-1.0))]) {
            Err(Failure::Host { code: "E0802", message }) => assert!(message.contains("`Top.t.x` refuses the value -1"), "{message}"),
            other => panic!("E0802, found {:?}", other.map(|_| "a session")),
        }
    }

    #[test]
    fn a_pattern_a_point_gives_a_number_is_refused_as_a_set_refuses_it() {
        // `1` would read as the number 1: a pattern is a value of `Logic<N>` alone
        match BoundedParams::at(&[("t.x", HostValue::Pattern("1".into()))]) {
            Err(Failure::Host { code: "E0802", message }) => assert!(message.contains("a four-state pattern is a value of `Logic<N>`"), "{message}"),
            other => panic!("E0802, found {:?}", other.map(|_| "a session")),
        }
    }

    #[test]
    fn values_given_together_are_judged_together() {
        // `v_release` is 1.2 under a pick of 2: the pick alone at 1 is refused, and beside a release of 0.5 it is not, in
        // either order
        let (pick, release) = (("t.v_pick", HostValue::Real(1.0)), ("t.v_release", HostValue::Real(0.5)));
        for values in [[pick.clone(), release.clone()], [release, pick.clone()]] {
            let session = BoundedParams::at(&values).unwrap_or_else(|f| panic!("{f}"));
            assert_eq!(BoundedParams::held(&session, "Top.t.v_pick"), TableCell::Real(1.0));
            assert_eq!(BoundedParams::held(&session, "Top.t.v_release"), TableCell::Real(0.5));
        }
        // the `where` that fails is the release's: with no release given, the refusal names the value that made it false
        match BoundedParams::at(&[pick, ("t.x", HostValue::Real(-0.0))]) {
            Err(Failure::Host { code: "E0802", message }) => assert_eq!(message, "`Top.t.v_pick` refuses the value 1: where condition Top.t.v_release is false"),
            other => panic!("E0802, found {:?}", other.map(|_| "a session")),
        }
    }
}
