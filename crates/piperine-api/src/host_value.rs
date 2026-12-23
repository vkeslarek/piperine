//! `HostValue`: a value a host gives a param or a port, of any kind the language has. A batch carries the values of its points
//! as these, and `Session::set_value` is the one place a session writes one.

use crate::failure::Failure;
use crate::session::Session;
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

impl Session {
    /// Writes `value` to the param `path` before the run: a real as `set_at(path, v, 0.0)` does, any other as `set_text` does.
    pub(crate) fn set_value(&mut self, path: &str, value: &HostValue) -> Result<(), Failure> {
        match value {
            HostValue::Real(real) => self.set_at(path, *real, 0.0),
            other => self.set_text(path, &other.shown()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use piperine_parity::compile_cache::CompileCache;

    use super::HostValue;
    use crate::failure::Failure;
    use crate::project::Project;
    use crate::request::RequestOverrides;
    use crate::session::Session;
    use crate::table::TableCell;

    /// A session of `tests/fixtures/bounded_params.msl`, whose `t.x` has the `where` `x >= 0.0`.
    struct BoundedParams;

    impl BoundedParams {
        /// The session, before its run.
        fn session() -> Session {
            let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/bounded_params.msl");
            let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
            let overrides = RequestOverrides { analysis: Some("op".into()), top: Some("Top".into()), ..RequestOverrides::default() };
            let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
            Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"))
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
        let mut session = BoundedParams::session();
        session.set_value("t.x", &HostValue::Real(3.0)).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!(BoundedParams::held(&session, "Top.t.x"), TableCell::Real(3.0));
        // an integer goes through the text, which the type of the param reads
        session.set_value("t.v_pick", &HostValue::Integer(4)).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!(BoundedParams::held(&session, "Top.t.v_pick"), TableCell::Real(4.0));
        match session.set_value("t.x", &HostValue::Real(-1.0)) {
            Err(Failure::Host { code: "E0802", message }) => assert!(message.contains("Top.t.x"), "{message}"),
            other => panic!("E0802, found {other:?}"),
        }
        assert_eq!(BoundedParams::held(&session, "Top.t.x"), TableCell::Real(3.0), "a refusal changes nothing");
    }
}
