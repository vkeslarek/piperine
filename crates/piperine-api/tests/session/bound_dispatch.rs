//! A call through a trait bound from source through `Session`, at the operating point and in a transient: the `impl` that
//! runs is the one whose trait arguments, types and constants, fit those the bound gives the trait (§3.7.6, §3.7.8, §3.8.10),
//! in a param the elaborator folds and in an analog body the IR calls. The same designs read the text of a file through
//! `include_str` wherever the call stands (§20 rule 1), its path a literal or a `const`.

use piperine_api::{Project, RecordField, Failure, RequestOverrides, Session, Table, TableCell};
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::{Ignore, Kept};

/// The designs of the tests: `A<const N: usize, T>` with `impl A<2, u8> for S` giving 2.0 beside a second `impl` the test writes,
/// `g` calling `f` through `X: A<3, u8>` and `h` through `X: A<2, u8>`. The source on `a` drives `g` (a param the elaborator
/// folds) and the one on `b` drives `g + 10 h` (an analog body).
struct BoundDispatchDesign;

impl BoundDispatchDesign {
    /// The design whose second `impl` of `A` for `S` is `second`, with `prelude` written before it.
    fn with(prelude: &str, second: &str) -> String {
        Self::calling(prelude, second, "f")
    }

    /// The design whose second `impl` of `A` for `S` is `second`, with `prelude` written before it, where `g` and `h` call the
    /// method `called` through their bounds: `f`, or the default method `d` of `A`, which returns `self.f() + 100.0`.
    fn calling(prelude: &str, second: &str, called: &str) -> String {
        format!(
            "trait A<const N: usize, T> {{ fn f(self) -> f64; fn d(self) -> f64 {{ self.f() + 100.0 }} }}\n#[derive(Repr)] struct S {{ a: f64 }}\n{prelude}\nimpl A<2, u8> for S {{ fn f(self) -> f64 {{ 2.0 }} }}\n{second}\n\
             fn g<X: A<3, u8>>(x: X) -> f64 {{ x.{called}() }}\nfn h<X: A<2, u8>>(x: X) -> f64 {{ x.{called}() }}\n\
             pub module Vsource(p: Electrical, n: Electrical) {{ dc: f64 = 1.0; }}\nanalog for Vsource {{ v(p, n) +> dc; }}\n\
             pub module Body(p: Electrical, n: Electrical) {{}}\nanalog for Body {{ v(p, n) +> g(S {{ a: 0.0 }}) + 10.0 * h(S {{ a: 0.0 }}); }}\n\
             module Top() {{\n    signal a: Electrical;\n    signal b: Electrical;\n    let v1 = Vsource(a, gnd) {{ dc: g(S {{ a: 0.0 }}) }};\n    let b1 = Body(b, gnd);\n}}\n"
        )
    }

    /// The file every design has beside it, `data.txt`, and its text: what `include_str("data.txt")` reads (§20).
    const INCLUDED: (&'static str, &'static str) = ("data.txt", "on");

    /// `design` written as `dispatch.msl` in a new directory, beside [`Self::INCLUDED`], opened as a project: the directory is
    /// kept while the project is.
    fn project(design: &str) -> (tempfile::TempDir, Project) {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("dispatch.msl");
        std::fs::write(&file, design).expect("write");
        let (name, text) = Self::INCLUDED;
        std::fs::write(directory.path().join(name), text).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        (directory, project)
    }

    /// The table of `analysis` (`op`, or a 1 us transient) of `design`, printing `a` and `b`.
    fn run(design: &str, analysis: &str) -> Table {
        let (_directory, project) = Self::project(design);
        let stop = (analysis == "transient").then_some(1e-6);
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some(analysis.into()), stop, print: vec!["a".into(), "b".into()], ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The design of `impl A<u8> for W<2>` giving 2.0 and `impl A<u8> for W<3>` giving 3.0, `g` and `h` calling `f` through
    /// `X: A<u8>` on a `W<3>` and a `W<2>`: `a` is `g`, `b` is `g + 10 h`.
    fn by_self_type() -> String {
        "trait A<T> { fn f(self) -> f64; }\nstruct W<const M: usize> { a: f64 }\n\
         impl A<u8> for W<2> { fn f(self) -> f64 { 2.0 } }\nimpl A<u8> for W<3> { fn f(self) -> f64 { 3.0 } }\n\
         fn w2() -> W<2> { W { a: 0.0 } }\nfn w3() -> W<3> { W { a: 0.0 } }\n\
         fn g<X: A<u8>>(x: X) -> f64 { x.f() }\nfn h<X: A<u8>>(x: X) -> f64 { x.f() }\n\
         pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\n\
         pub module Body(p: Electrical, n: Electrical) {}\nanalog for Body { v(p, n) +> g(w3()) + 10.0 * h(w2()); }\n\
         module Top() {\n    signal a: Electrical;\n    signal b: Electrical;\n    let v1 = Vsource(a, gnd) { dc: g(w3()) };\n    let b1 = Body(b, gnd);\n}\n"
            .to_string()
    }

    /// The design whose `trait` and `impl`s are `items` and whose `g`, `h` and `k` read `W::GIVEN` through the bounds `bounds`
    /// (`g<W: A<3, u8>>`), called as `g::<S>()`: `a` is `a_sum`, `b` is `b_sum`, sums of those calls.
    fn constants(items: &str, bounds: [&str; 3], (a_sum, b_sum): (&str, &str)) -> String {
        let [g, h, k] = bounds;
        format!(
            "{items}\n#[derive(Repr)] struct S {{ a: f64 }}\nfn g<W: {g}>() -> f64 {{ W::GIVEN }}\nfn h<W: {h}>() -> f64 {{ W::GIVEN }}\nfn k<W: {k}>() -> f64 {{ W::GIVEN }}\n\
             pub module Vsource(p: Electrical, n: Electrical) {{ dc: f64 = 1.0; }}\nanalog for Vsource {{ v(p, n) +> dc; }}\n\
             pub module Body(p: Electrical, n: Electrical) {{}}\nanalog for Body {{ v(p, n) +> {b_sum}; }}\n\
             module Top() {{\n    signal a: Electrical;\n    signal b: Electrical;\n    let v1 = Vsource(a, gnd) {{ dc: {a_sum} }};\n    let b1 = Body(b, gnd);\n}}\n"
        )
    }

    /// The design whose items are `items`, `a` driven by `a_sum` (a param) and `b` by `b_sum` (an analog body).
    fn driving(items: &str, (a_sum, b_sum): (&str, &str)) -> String {
        format!(
            "{items}\npub module Vsource(p: Electrical, n: Electrical) {{ dc: f64 = 1.0; }}\nanalog for Vsource {{ v(p, n) +> dc; }}\n\
             pub module Body(p: Electrical, n: Electrical) {{}}\nanalog for Body {{ v(p, n) +> {b_sum}; }}\n\
             module Top() {{\n    signal a: Electrical;\n    signal b: Electrical;\n    let v1 = Vsource(a, gnd) {{ dc: {a_sum} }};\n    let b1 = Body(b, gnd);\n}}\n"
        )
    }

    /// The failure of `analysis` (`op`, or a 2 us transient) of `design`: at its elaboration or at its run.
    fn failure(design: &str, analysis: &str) -> Failure {
        let (_directory, project) = Self::project(design);
        let stop = (analysis == "transient").then_some(2e-6);
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some(analysis.into()), stop, ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let outcome = Session::open(&project, &spec, &CompileCache::shared().settings()).and_then(|mut session| session.run(&mut Ignore));
        outcome.err().unwrap_or_else(|| panic!("the run of\n{design}\nmust fail"))
    }

    /// The fields of the record `r` a 2 us transient of `design` emits, a design whose `digital for Top` emits it once.
    fn emitted(design: &str) -> Vec<(String, f64)> {
        let (_directory, project) = Self::project(design);
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("transient".into()), stop: Some(2e-6), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        let mut kept = Kept(Vec::new());
        session.run(&mut kept).unwrap_or_else(|f| panic!("{f}"));
        let records = kept.0;
        let [record] = records.as_slice() else { panic!("one record, found {records:?}") };
        record.fields.iter().map(|(name, field)| match field {
            RecordField::Real(value) => (name.clone(), *value),
            other => panic!("a real `{name}`, found {other:?}"),
        }).collect()
    }

    /// Asserts that `expression` is `wanted` in a param (`a`), in an analog body (`b`) and in a digital body (`r`), with `items`
    /// written before the modules and after them.
    fn assert_in_every_position(items: &str, expression: &str, wanted: f64) {
        let digital = format!("module Top() {{}}\ndigital for Top {{ on at(1u) {{ emit(\"r\", g: {expression}); }} }}\n");
        for (before, after) in [(items, ""), ("", items)] {
            Self::assert_values(&format!("{before}\n{}\n{after}", Self::driving("", (expression, expression))), wanted, wanted);
            assert_eq!(Self::emitted(&format!("{before}\n{digital}\n{after}")), [("g".to_string(), wanted)], "`{expression}` in a digital body");
        }
    }

    /// Asserts each `(expression, value)` of `rows` in a param (`p0`, `p1`, ...), in an analog body (`b0`, ...) and in a digital body
    /// (`g0`, ...) of one design, with `items` written before the modules and after them.
    fn assert_rows_in_every_position(items: &str, rows: &[(&str, f64)]) {
        let of_each = |line: &dyn Fn(usize, &str) -> String| rows.iter().enumerate().map(|(row, &(expression, _))| line(row, expression)).collect::<Vec<_>>();
        let nodes = of_each(&|row, _| format!("    signal p{row}: Electrical;\n    signal b{row}: Electrical;\n")).concat();
        let sources = of_each(&|row, expression| format!("    let s{row} = Vsource(p{row}, gnd) {{ dc: {expression} }};\n")).concat();
        let contributions = of_each(&|row, expression| format!("    v(b{row}) +> {expression};\n")).concat();
        let fields = of_each(&|row, expression| format!("g{row}: {expression}")).join(", ");
        let modules = format!(
            "pub module Vsource(p: Electrical, n: Electrical) {{ dc: f64 = 1.0; }}\nanalog for Vsource {{ v(p, n) +> dc; }}\n\
             module Top() {{\n{nodes}{sources}}}\nanalog for Top {{\n{contributions}}}\ndigital for Top {{ on at(1u) {{ emit(\"r\", {fields}); }} }}\n"
        );
        for design in [format!("{items}\n{modules}"), format!("{modules}{items}\n")] {
            let emitted = Self::emitted(&design);
            let found = Self::printed(&design, &(0..rows.len()).flat_map(|row| [format!("p{row}"), format!("b{row}")]).collect::<Vec<_>>());
            for (row, &(expression, wanted)) in rows.iter().enumerate() {
                assert_eq!(emitted[row], (format!("g{row}"), wanted), "`{expression}` in a digital body");
                for (position, value) in [("a param", found[2 * row]), ("an analog body", found[2 * row + 1])] {
                    ToleranceContract::DC_VOLTAGE.assert(&Point::new(expression, position, Coordinate::OperatingPoint), wanted, value);
                }
            }
        }
    }

    /// The operating point of each node of `names` of `design`, in that order.
    fn printed(design: &str, names: &[String]) -> Vec<f64> {
        let (_directory, project) = Self::project(design);
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), print: names.to_vec(), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
        let node = |name: &String| table.rows.iter().find(|row| row[0] == TableCell::Text(format!("Top.{name}"))).map(|row| &row[1]);
        names.iter().map(|name| match node(name) {
            Some(TableCell::Real(value)) => *value,
            other => panic!("a real `{name}`, found {other:?} in {table:?}"),
        }).collect()
    }

    /// Asserts that `analysis` of `design` is refused with `code` alone.
    fn assert_refused(design: &str, analysis: &str, code: &str) {
        let failure = Self::failure(design, analysis);
        let Failure::Diagnostics { found, .. } = &failure else { panic!("the design failed as {failure}") };
        assert!(!found.is_empty() && found.iter().all(|d| d.diagnostic.code == code), "{found:?}");
    }

    /// Asserts that the check refuses `expression` with `code` alone in every position (a param value, an analog body, a digital
    /// body), in both orders of `items` and the modules.
    fn assert_refused_in_every_position(items: &str, expression: &str, code: &str) {
        let digital = format!("module Top() {{}}\ndigital for Top {{ on at(1u) {{ emit(\"r\", g: {expression}); }} }}\n");
        for (before, after) in [(items, ""), ("", items)] {
            for (design, analysis) in [(Self::driving("", (expression, "1.0")), "op"), (Self::driving("", ("1.0", expression)), "op"), (digital.clone(), "transient")] {
                let failure = Self::failure(&format!("{before}\n{design}\n{after}"), analysis);
                let Failure::Diagnostics { found, .. } = &failure else { panic!("`{expression}` failed as {failure}") };
                let codes: Vec<&str> = found.iter().map(|d| d.diagnostic.code.as_ref()).collect();
                assert_eq!(codes, [code], "`{expression}` in {analysis}: {found:?}");
            }
        }
    }

    /// Asserts that `expression` panics in every position, in both orders of `items` and the modules: `E0104` in a param value,
    /// `E0105` in an analog body and in a digital body, the run's message naming `panic`.
    fn assert_panics_in_every_position(items: &str, expression: &str, panic: &str) {
        let digital = format!("module Top() {{}}\ndigital for Top {{ on at(1u) {{ emit(\"r\", g: {expression}); }} }}\n");
        for (before, after) in [(items, ""), ("", items)] {
            for (design, analysis, code) in [
                (Self::driving("", (expression, "1.0")), "op", "E0104"),
                (Self::driving("", ("1.0", expression)), "op", "E0105"),
                (digital.clone(), "transient", "E0105"),
            ] {
                let failure = Self::failure(&format!("{before}\n{design}\n{after}"), analysis);
                let (codes, message) = match &failure {
                    Failure::Diagnostics { found, .. } => (found.iter().map(|d| d.diagnostic.code.to_string()).collect::<Vec<_>>(), found.iter().map(|d| d.diagnostic.message.to_string()).collect::<String>()),
                    Failure::Host { code, message, .. } => (vec![code.to_string()], message.to_string()),
                    other => panic!("`{expression}` failed as {other}"),
                };
                assert_eq!(codes, [code], "`{expression}` in {analysis}: {failure}");
                assert!(message.contains(panic), "the panic is the one written ({panic}): {message}");
            }
        }
    }

    /// The design whose `Body` runs `statement` in its `analog` block before it drives 1 V.
    fn with_statement(items: &str, statement: &str) -> String {
        format!(
            "{items}\npub module Body(p: Electrical, n: Electrical) {{}}\nanalog for Body {{ {statement} v(p, n) +> 1.0; }}\n\
             module Top() {{\n    signal b: Electrical;\n    let b1 = Body(b, gnd);\n}}\n"
        )
    }

    /// Asserts that `analysis` of `design` fails as a run does, `E0105`, its message naming `text`.
    fn assert_run_fails_naming(design: &str, analysis: &str, text: &str) {
        let failure = Self::failure(design, analysis);
        let (codes, message) = match &failure {
            Failure::Diagnostics { found, .. } => (found.iter().map(|d| d.diagnostic.code.to_string()).collect::<Vec<_>>(), found.iter().map(|d| d.diagnostic.message.to_string()).collect::<String>()),
            Failure::Host { code, message, .. } => (vec![code.to_string()], message.to_string()),
            other => panic!("`{design}` failed as {other}"),
        };
        assert_eq!(codes, ["E0105"], "{design}: {failure}");
        assert!(message.contains(text), "the fault names {text}: {message}");
    }

    /// Asserts that `expression` is `wanted` in an analog body (`b`) and in a digital body (`r`), with `items` written before the
    /// modules and after them; `a` is 0 V.
    fn assert_in_the_bodies(items: &str, expression: &str, wanted: f64) {
        let digital = format!("module Top() {{}}\ndigital for Top {{ on at(1u) {{ emit(\"r\", g: {expression}); }} }}\n");
        for (before, after) in [(items, ""), ("", items)] {
            Self::assert_values(&format!("{before}\n{}\n{after}", Self::driving("", ("0.0", expression))), 0.0, wanted);
            assert_eq!(Self::emitted(&format!("{before}\n{digital}\n{after}")), [("g".to_string(), wanted)], "`{expression}` in a digital body");
        }
    }

    /// Asserts that `g` gives 3.0 and `h` 2.0: `a` is 3 V and `b` is 3 + 10 * 2 = 23 V, at the operating point and at the end of
    /// a transient.
    fn assert_three_and_two(design: &str) {
        Self::assert_values(design, 3.0, 23.0);
    }

    /// Asserts that `a` is `a_volts` and `b` is `b_volts`, at the operating point and at the end of a transient.
    fn assert_values(design: &str, a_volts: f64, b_volts: f64) {
        let operating_point = Self::run(design, "op");
        let real = |cell: &TableCell| match cell {
            TableCell::Real(value) => *value,
            other => panic!("a real, found {other:?}"),
        };
        let row = |name: &str| operating_point.rows.iter().find(|row| row[0] == TableCell::Text(name.into())).map(|row| real(&row[1])).unwrap_or_else(|| panic!("no row {name} in {operating_point:?}"));
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("dispatch", "v(a)", Coordinate::OperatingPoint), a_volts, row("Top.a"));
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("dispatch", "v(b)", Coordinate::OperatingPoint), b_volts, row("Top.b"));
        let transient = Self::run(design, "transient");
        let last = transient.rows.last().unwrap_or_else(|| panic!("no row in {transient:?}"));
        let time = real(&last[0]);
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("dispatch", "v(a)", Coordinate::Time(time)), a_volts, real(&last[1]));
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("dispatch", "v(b)", Coordinate::Time(time)), b_volts, real(&last[2]));
    }
}

/// `impl A<2, u8> for S` and `impl A<3, u8> for S` are two instances of `A` (§3.8.10): `g` through `A<3, u8>` runs the second.
#[test]
fn a_call_through_a_bound_runs_the_impl_whose_constant_arguments_fit_it() {
    BoundDispatchDesign::assert_three_and_two(&BoundDispatchDesign::with("", "impl A<3, u8> for S { fn f(self) -> f64 { 3.0 } }"));
}

/// `impl<T> A<3, T> for S` meets `A<3, u8>` with `T = u8`, and `impl A<2, u8>` written first does not: `g` runs the
/// generic `impl` (it ran `impl A<2, u8>` and gave 2.0 before).
#[test]
fn a_call_through_a_bound_runs_the_impl_whose_free_parameter_takes_the_bound_argument() {
    BoundDispatchDesign::assert_three_and_two(&BoundDispatchDesign::with("", "impl<T> A<3, T> for S { fn f(self) -> f64 { 3.0 } }"));
}

/// A `const` item written as a const argument of an `impl` is its value: `impl A<K, u8>` with `K = 3` is `A<3, u8>`.
#[test]
fn a_call_through_a_bound_reads_a_const_item_of_an_impl_header_as_its_value() {
    BoundDispatchDesign::assert_three_and_two(&BoundDispatchDesign::with("const K: usize = 3;", "impl A<K, u8> for S { fn f(self) -> f64 { 3.0 } }"));
}

/// A default method of `A` calling `self.f()` runs for the `impl` the bound chose, with the trait's own parameters that `impl`'s
/// arguments (`Self: A<N, T>` in the body, §3.7.8): through `A<3, u8>` it gives 3 + 100 and through `A<2, u8>` 2 + 100, so `a`
/// is 103 V and `b` is 103 + 10 * 102 = 1123 V.
#[test]
fn a_default_method_runs_the_impl_of_its_bound() {
    BoundDispatchDesign::assert_values(&BoundDispatchDesign::calling("", "impl A<3, u8> for S { fn f(self) -> f64 { 3.0 } }", "d"), 103.0, 1123.0);
}

/// `impl A<u8> for W<2>` and `impl A<u8> for W<3>` give two types the trait (§3.7.6): a call through `X: A<u8>` runs the `impl`
/// whose self type fits the receiver, 3.0 on a `W<3>` and 2.0 on a `W<2>`.
#[test]
fn a_call_through_a_bound_runs_the_impl_whose_self_type_fits_the_receiver() {
    BoundDispatchDesign::assert_three_and_two(&BoundDispatchDesign::by_self_type());
}

/// `W::GIVEN` through `W: A<u8>` reads the `impl A<u8> for S`'s 30.0, not the trait's own 99.0 (§3.7.1), in a param and in an
/// analog body.
#[test]
fn a_trait_constant_through_a_bound_with_a_type_argument_is_the_impls() {
    let items = "trait A<T> { const GIVEN: f64 = 99.0; }\nimpl A<u8> for S { const GIVEN: f64 = 30.0; }";
    BoundDispatchDesign::assert_values(&BoundDispatchDesign::constants(items, ["A<u8>", "A<u8>", "A<u8>"], ("g::<S>()", "g::<S>()")), 30.0, 30.0);
}

/// `W::GIVEN` through `W: A<3, u8>` reads the `impl A<3, u8> for S`'s 30.0, not the trait's own 99.0.
#[test]
fn a_trait_constant_through_a_bound_with_a_constant_argument_is_the_impls() {
    let items = "trait A<const N: usize, T> { const GIVEN: f64 = 99.0; }\nimpl A<3, u8> for S { const GIVEN: f64 = 30.0; }";
    BoundDispatchDesign::assert_values(&BoundDispatchDesign::constants(items, ["A<3, u8>", "A<3, u8>", "A<3, u8>"], ("g::<S>()", "g::<S>()")), 30.0, 30.0);
}

/// Three `impl`s of `A` for `S`: `A<2, u8>` gives 20.0, `A<3, u8>` 30.0 and `A<4, u8>` leaves `GIVEN` out, so it reads the trait's
/// own 99.0. `a` is `g + 1000 k` = 99030 and `b` is `g + 10 h + 1000 k` = 99230.
#[test]
fn a_trait_constant_is_read_from_the_impl_whose_arguments_fit_the_bound() {
    let items = "trait A<const N: usize, T> { const GIVEN: f64 = 99.0; }\nimpl A<2, u8> for S { const GIVEN: f64 = 20.0; }\nimpl A<3, u8> for S { const GIVEN: f64 = 30.0; }\nimpl A<4, u8> for S {}";
    let sums = ("g::<S>() + 1000.0 * k::<S>()", "g::<S>() + 10.0 * h::<S>() + 1000.0 * k::<S>()");
    BoundDispatchDesign::assert_values(&BoundDispatchDesign::constants(items, ["A<3, u8>", "A<2, u8>", "A<4, u8>"], sums), 99030.0, 99230.0);
}

/// `w3().f()` with `impl A<u8> for W<2>` (2.0) and `impl A<u8> for W<3>` (3.0) runs the `impl` written for `W<3>`, the receiver's
/// own arguments, and `w2().f()` the other (§3.7.6, §3.7.8): `a` is 3.0 and `b` is `3 + 10 * 2` = 23.
#[test]
fn a_method_call_runs_the_impl_written_for_the_arguments_of_its_receiver() {
    let items = "trait A<T> { fn f(self) -> f64; }\nstruct W<const M: usize> { a: f64 }\nimpl A<u8> for W<2> { fn f(self) -> f64 { 2.0 } }\nimpl A<u8> for W<3> { fn f(self) -> f64 { 3.0 } }\nfn w2() -> W<2> { W { a: 0.0 } }\nfn w3() -> W<3> { W { a: 0.0 } }";
    BoundDispatchDesign::assert_values(&BoundDispatchDesign::driving(items, ("w3().f()", "w3().f() + 10.0 * w2().f()")), 3.0, 23.0);
}

/// `impl<T: P<u8>> C for T` gives `C` only to a type with `P<u8>`; `X` has `P<u16>` alone, so a call through `Y: C` on an `X` runs
/// `impl C for X` (2.0), as the direct call does: `a` is 2.0 and `b` is `2 + 10 * 2` = 22.
#[test]
fn a_blanket_impl_applies_only_where_the_arguments_of_its_bound_fit() {
    let items = "trait P<T> { fn p(self) -> f64; }\ntrait C { fn f(self) -> f64; }\n#[derive(Repr)] struct X { a: f64 }\nimpl P<u16> for X { fn p(self) -> f64 { 0.0 } }\nimpl<T: P<u8>> C for T { fn f(self) -> f64 { 1.0 } }\nimpl C for X { fn f(self) -> f64 { 2.0 } }\nfn g<Y: C>(y: Y) -> f64 { y.f() }";
    BoundDispatchDesign::assert_values(&BoundDispatchDesign::driving(items, ("g(X { a: 0.0 })", "g(X { a: 0.0 }) + 10.0 * X { a: 0.0 }.f()")), 2.0, 22.0);
}

/// A default body that reads the trait's const parameter `N` reads the argument of the `impl` it runs for: through `X: A<3, u8>`
/// it is 3, through `X: A<2, u8>` it is 2, so `a` is 3.0 and `b` is `3 + 10 * 2` = 23.
#[test]
fn a_default_body_reads_the_trait_parameter_as_the_argument_of_its_impl() {
    let items = "trait A<const N: usize, T> { fn f(self) -> f64; fn d(self) -> usize { N } }\n#[derive(Repr)] struct S { a: f64 }\nimpl A<2, u8> for S { fn f(self) -> f64 { 2.0 } }\nimpl A<3, u8> for S { fn f(self) -> f64 { 3.0 } }\nfn g<X: A<3, u8>>(x: X) -> f64 { x.d() as f64 }\nfn h<X: A<2, u8>>(x: X) -> f64 { x.d() as f64 }";
    BoundDispatchDesign::assert_values(&BoundDispatchDesign::driving(items, ("g(S { a: 0.0 })", "g(S { a: 0.0 }) + 10.0 * h(S { a: 0.0 })")), 3.0, 23.0);
}

/// `Self::GIVEN` reads its own `impl`'s constant (§3.7.2): in a default body, the `impl` the call through `W: A<3, u8>` or
/// `W: A<2, u8>` was dispatched to; in an `impl`'s own function, that `impl`. With 30.0 for the first and 20.0 for the second,
/// `g + 10 h` is 230 whatever the order of the `impl`s, with constant or type arguments.
#[test]
fn a_constant_read_through_self_is_the_one_of_its_own_impl() {
    let (sums, calls) = (("g(S { a: 0.0 }) + 10.0 * h(S { a: 0.0 })", "g(S { a: 0.0 }) + 10.0 * h(S { a: 0.0 })"), "fn g<W: A<3, u8>>(w: W) -> f64 { w.d() }\nfn h<W: A<2, u8>>(w: W) -> f64 { w.d() }");
    let typed_calls = "fn g<W: A<u8>>(w: W) -> f64 { w.d() }\nfn h<W: A<u16>>(w: W) -> f64 { w.d() }";
    let by_default = "trait A<const N: usize, T> { const GIVEN: f64 = 99.0; fn d(self) -> f64 { Self::GIVEN } }\n#[derive(Repr)] struct S { a: f64 }";
    let by_impl = "trait A<const N: usize, T> { const GIVEN: f64 = 99.0; fn d(self) -> f64; }\n#[derive(Repr)] struct S { a: f64 }";
    let typed_default = "trait A<T> { const GIVEN: f64 = 99.0; fn d(self) -> f64 { Self::GIVEN } }\n#[derive(Repr)] struct S { a: f64 }";
    let typed_impl = "trait A<T> { const GIVEN: f64 = 99.0; fn d(self) -> f64; }\n#[derive(Repr)] struct S { a: f64 }";
    for (trait_items, impls, called) in [
        (by_default, "impl A<2, u8> for S { const GIVEN: f64 = 20.0; }\nimpl A<3, u8> for S { const GIVEN: f64 = 30.0; }", calls),
        (by_default, "impl A<3, u8> for S { const GIVEN: f64 = 30.0; }\nimpl A<2, u8> for S { const GIVEN: f64 = 20.0; }", calls),
        (by_impl, "impl A<2, u8> for S { const GIVEN: f64 = 20.0; fn d(self) -> f64 { Self::GIVEN } }\nimpl A<3, u8> for S { const GIVEN: f64 = 30.0; fn d(self) -> f64 { Self::GIVEN } }", calls),
        (typed_default, "impl A<u16> for S { const GIVEN: f64 = 20.0; }\nimpl A<u8> for S { const GIVEN: f64 = 30.0; }", typed_calls),
        (typed_impl, "impl A<u16> for S { const GIVEN: f64 = 20.0; fn d(self) -> f64 { Self::GIVEN } }\nimpl A<u8> for S { const GIVEN: f64 = 30.0; fn d(self) -> f64 { Self::GIVEN } }", typed_calls),
        (typed_impl, "impl A<u16> for S { const GIVEN: f64 = 20.0; fn d(self) -> f64 { 20.0 } }\nimpl A<u8> for S { const GIVEN: f64 = 30.0; fn d(self) -> f64 { Self::GIVEN } }", typed_calls),
    ] {
        BoundDispatchDesign::assert_values(&BoundDispatchDesign::driving(&format!("{trait_items}\n{impls}\n{called}"), sums), 230.0, 230.0);
    }
}

/// `impl<T: P<u8>> A<3, u8> for T` (7.0) does not apply to `X`, which has `P<u16>` alone, so `W::GIVEN` of `X` reads
/// `impl A<3, u8> for X` (30.0) and of `Y`, which has `P<u8>`, the blanket's 7.0: `g::<X>() + 10 g::<Y>()` is 100 in either order
/// of the `impl`s.
#[test]
fn a_trait_constant_through_a_blanket_impl_does_not_depend_on_the_order_of_the_impls() {
    let head = "trait P<T> { fn p(self) -> f64; }\ntrait A<const N: usize, T> { const GIVEN: f64 = 99.0; }\n#[derive(Repr)] struct X { a: f64 }\n#[derive(Repr)] struct Y { a: f64 }\nimpl P<u16> for X { fn p(self) -> f64 { 0.0 } }\nimpl P<u8> for Y { fn p(self) -> f64 { 0.0 } }";
    let (blanket, own) = ("impl<T: P<u8>> A<3, u8> for T { const GIVEN: f64 = 7.0; }", "impl A<3, u8> for X { const GIVEN: f64 = 30.0; }");
    let sum = "g::<X>() + 10.0 * g::<Y>()";
    for impls in [format!("{blanket}\n{own}"), format!("{own}\n{blanket}")] {
        let items = format!("{head}\n{impls}\nfn g<W: A<3, u8>>() -> f64 {{ W::GIVEN }}");
        BoundDispatchDesign::assert_values(&BoundDispatchDesign::driving(&items, (sum, sum)), 100.0, 100.0);
    }
}

/// `W::GIVEN` of `W: B`, with `trait B: A<3, u8>`, reads `A`'s constant by the arguments the clause gives it (§3.7.3): 30.0 of
/// `impl A<3, u8> for S`, not 20.0 of `impl A<2, u8> for S`; with `trait B<const M: usize>: A<{ M + 1 }, u8>`, `W: B<2>` reads 30.0
/// and `W: B<1>` 20.0, so `g + 10 h` is 230.
#[test]
fn a_trait_constant_through_a_supertrait_reads_the_impl_its_clause_names() {
    let head = "trait A<const N: usize, T> { const GIVEN: f64 = 99.0; }\n#[derive(Repr)] struct S { a: f64 }\nimpl A<2, u8> for S { const GIVEN: f64 = 20.0; }\nimpl A<3, u8> for S { const GIVEN: f64 = 30.0; }";
    let plain = format!("{head}\ntrait B: A<3, u8> {{}}\nimpl B for S {{}}\nfn g<W: B>() -> f64 {{ W::GIVEN }}");
    BoundDispatchDesign::assert_values(&BoundDispatchDesign::driving(&plain, ("g::<S>()", "g::<S>()")), 30.0, 30.0);
    let argued = format!("{head}\ntrait B<const M: usize>: A<{{ M + 1 }}, u8> {{}}\nimpl B<2> for S {{}}\nimpl B<1> for S {{}}\nfn g<W: B<2>>() -> f64 {{ W::GIVEN }}\nfn h<W: B<1>>() -> f64 {{ W::GIVEN }}");
    let sum = "g::<S>() + 10.0 * h::<S>()";
    BoundDispatchDesign::assert_values(&BoundDispatchDesign::driving(&argued, (sum, sum)), 230.0, 230.0);
}

/// `Self::GIVEN` in a default body of `trait B<const M: usize>: A<{ M + 1 }, u8>` reads `A`'s constant by the arguments `B`'s
/// clause gives it under the instance (§3.7.3): through `W: B<2>` the `impl A<3, u8>` (30.0), through `W: B<1>` the
/// `impl A<2, u8>` (20.0), so `g + 10 h` is 230 in either order of the `impl`s of `A`.
#[test]
fn a_default_body_reads_a_supertrait_constant_by_the_arguments_of_its_clause() {
    let (twenty, thirty) = ("impl A<2, u8> for S { const GIVEN: f64 = 20.0; }", "impl A<3, u8> for S { const GIVEN: f64 = 30.0; }");
    let sum = "g(S { a: 0.0 }) + 10.0 * h(S { a: 0.0 })";
    for impls in [format!("{twenty}\n{thirty}"), format!("{thirty}\n{twenty}")] {
        let items = format!(
            "trait A<const N: usize, T> {{ const GIVEN: f64 = 99.0; }}\ntrait B<const M: usize>: A<{{ M + 1 }}, u8> {{ fn d(self) -> f64 {{ Self::GIVEN }} }}\n#[derive(Repr)] struct S {{ a: f64 }}\n{impls}\nimpl B<2> for S {{}}\nimpl B<1> for S {{}}\nfn g<W: B<2>>(w: W) -> f64 {{ w.d() }}\nfn h<W: B<1>>(w: W) -> f64 {{ w.d() }}"
        );
        BoundDispatchDesign::assert_values(&BoundDispatchDesign::driving(&items, (sum, sum)), 230.0, 230.0);
    }
}

/// An `impl` that leaves `GIVEN` out reads the trait's default for itself (§3.7.1), never the `GIVEN` of the other `impl` of the
/// trait for the type: `Self::GIVEN` in `impl A<3, u8>` is 99, in `impl A<2, u8>` its own 20, so `g + 10 h` is 299 in either
/// order of the `impl`s.
#[test]
fn a_constant_an_impl_leaves_out_is_the_trait_default_for_that_impl() {
    let own = "impl A<2, u8> for S { const GIVEN: f64 = 20.0; fn d(self) -> f64 { Self::GIVEN } }";
    let left_out = "impl A<3, u8> for S { fn d(self) -> f64 { Self::GIVEN } }";
    let sum = "g(S { a: 0.0 }) + 10.0 * h(S { a: 0.0 })";
    for impls in [format!("{own}\n{left_out}"), format!("{left_out}\n{own}")] {
        let items = format!("trait A<const N: usize, T> {{ const GIVEN: f64 = 99.0; fn d(self) -> f64; }}\n#[derive(Repr)] struct S {{ a: f64 }}\n{impls}\nfn g<W: A<3, u8>>(w: W) -> f64 {{ w.d() }}\nfn h<W: A<2, u8>>(w: W) -> f64 {{ w.d() }}");
        BoundDispatchDesign::assert_values(&BoundDispatchDesign::driving(&items, (sum, sum)), 299.0, 299.0);
    }
}

/// A trait's default `const OTHER = Self::GIVEN + 1.0` is the body of a default function: read through `W: A<3, u8>` it reads
/// the `GIVEN` of `impl A<3, u8>` (30 + 1), through `W: A<2, u8>` that of `impl A<2, u8>` (20 + 1), so `g + 10 h` is 241 in
/// either order of the `impl`s (§3.7.1).
#[test]
fn a_trait_default_constant_reads_self_as_the_impl_it_is_read_for() {
    let (thirty, twenty) = ("impl A<3, u8> for S { const GIVEN: f64 = 30.0; }", "impl A<2, u8> for S { const GIVEN: f64 = 20.0; }");
    let sum = "g::<S>() + 10.0 * h::<S>()";
    for impls in [format!("{thirty}\n{twenty}"), format!("{twenty}\n{thirty}")] {
        let items = format!("trait A<const N: usize, T> {{ const GIVEN: f64 = 99.0; const OTHER: f64 = Self::GIVEN + 1.0; }}\n#[derive(Repr)] struct S {{ a: f64 }}\n{impls}\nfn g<W: A<3, u8>>() -> f64 {{ W::OTHER }}\nfn h<W: A<2, u8>>() -> f64 {{ W::OTHER }}");
        BoundDispatchDesign::assert_values(&BoundDispatchDesign::driving(&items, (sum, sum)), 241.0, 241.0);
    }
}

/// `const OTHER = Self::GIVEN + 1.0` in `trait B<const M: usize>: A<{ M + 1 }, u8>` reads `A`'s `GIVEN` by the clause under the
/// `impl` of `B` it is read for: through `W: B<2>` that of `impl A<3, u8>` (31), through `W: B<1>` that of `impl A<2, u8>` (21),
/// so `g + 10 h` is 241 in either order of the `impl`s of `A` (§3.7.1, §3.7.3).
#[test]
fn a_trait_default_constant_reads_a_supertrait_constant_by_its_clause() {
    let (twenty, thirty) = ("impl A<2, u8> for S { const GIVEN: f64 = 20.0; }", "impl A<3, u8> for S { const GIVEN: f64 = 30.0; }");
    let sum = "g::<S>() + 10.0 * h::<S>()";
    for impls in [format!("{twenty}\n{thirty}"), format!("{thirty}\n{twenty}")] {
        let items = format!("trait A<const N: usize, T> {{ const GIVEN: f64 = 99.0; }}\ntrait B<const M: usize>: A<{{ M + 1 }}, u8> {{ const OTHER: f64 = Self::GIVEN + 1.0; }}\n#[derive(Repr)] struct S {{ a: f64 }}\n{impls}\nimpl B<2> for S {{}}\nimpl B<1> for S {{}}\nfn g<W: B<2>>() -> f64 {{ W::OTHER }}\nfn h<W: B<1>>() -> f64 {{ W::OTHER }}");
        BoundDispatchDesign::assert_values(&BoundDispatchDesign::driving(&items, (sum, sum)), 241.0, 241.0);
    }
}

/// A trait's default `const GIVEN = (N * 10) as f64` is read once per `impl` it is read for (§3.7.1): `impl A<3, u8>` gives 30 and
/// `impl A<2, u8>` 20, so `g + 10 h` is 230 whichever of the two calls is made first.
#[test]
fn a_trait_default_constant_over_its_parameters_has_one_value_per_impl() {
    let items = "trait A<const N: usize, T> { const GIVEN: f64 = (N * 10) as f64; fn d(self) -> f64 { Self::GIVEN } }\n#[derive(Repr)] struct S { a: f64 }\nimpl A<3, u8> for S {}\nimpl A<2, u8> for S {}\nfn g<W: A<3, u8>>(w: W) -> f64 { w.d() }\nfn h<W: A<2, u8>>(w: W) -> f64 { w.d() }";
    for sum in ["g(S { a: 0.0 }) + 10.0 * h(S { a: 0.0 })", "10.0 * h(S { a: 0.0 }) + g(S { a: 0.0 })"] {
        BoundDispatchDesign::assert_values(&BoundDispatchDesign::driving(items, (sum, sum)), 230.0, 230.0);
    }
}

/// `Self::GIVEN` in a function of `impl B<2> for S`, `GIVEN` of the supertrait `A` of `trait B<const M: usize>: A<{ M + 1 }, u8>`,
/// reads the `impl` of `A` the clause names under the `impl`'s arguments (§3.7.2): `A<3, u8>` (30) in `impl B<2>`, `A<2, u8>` (20)
/// in `impl B<1>`, so `g + 10 h` is 230 in either order of the `impl`s of `A`.
#[test]
fn a_supertrait_constant_read_through_self_in_an_impl_follows_its_clause() {
    let (twenty, thirty) = ("impl A<2, u8> for S { const GIVEN: f64 = 20.0; }", "impl A<3, u8> for S { const GIVEN: f64 = 30.0; }");
    let sum = "g(S { a: 0.0 }) + 10.0 * h(S { a: 0.0 })";
    for impls in [format!("{twenty}\n{thirty}"), format!("{thirty}\n{twenty}")] {
        let items = format!("trait A<const N: usize, T> {{ const GIVEN: f64 = 99.0; }}\ntrait B<const M: usize>: A<{{ M + 1 }}, u8> {{ fn d(self) -> f64; }}\n#[derive(Repr)] struct S {{ a: f64 }}\n{impls}\nimpl B<2> for S {{ fn d(self) -> f64 {{ Self::GIVEN }} }}\nimpl B<1> for S {{ fn d(self) -> f64 {{ Self::GIVEN }} }}\nfn g<W: B<2>>(w: W) -> f64 {{ w.d() }}\nfn h<W: B<1>>(w: W) -> f64 {{ w.d() }}");
        BoundDispatchDesign::assert_values(&BoundDispatchDesign::driving(&items, (sum, sum)), 230.0, 230.0);
    }
}

/// The same reads in a `digital` body: `g` and `h` read `Self::GIVEN` through `A<3, u8>` and `A<2, u8>` (30 and 20), and `k` reads
/// the default `OTHER = Self::GIVEN + 1.0` through `A<3, u8>` (31), never the trait's 99 + 1 (§3.7.1).
#[test]
fn a_trait_default_constant_in_a_digital_body_reads_the_impl_of_its_bound() {
    let design = "trait A<const N: usize, T> { const GIVEN: f64 = 99.0; const OTHER: f64 = Self::GIVEN + 1.0; fn d(self) -> f64 { Self::GIVEN } }\n#[derive(Repr)] struct S { a: f64 }\nimpl A<2, u8> for S { const GIVEN: f64 = 20.0; }\nimpl A<3, u8> for S { const GIVEN: f64 = 30.0; }\nfn g<W: A<3, u8>>(w: W) -> f64 { w.d() }\nfn h<W: A<2, u8>>(w: W) -> f64 { w.d() }\nfn k<W: A<3, u8>>() -> f64 { W::OTHER }\nmodule Top() {}\ndigital for Top { on at(1u) { emit(\"r\", g: g(S { a: 0.0 }), h: h(S { a: 0.0 }), k: k::<S>()); } }\n";
    assert_eq!(BoundDispatchDesign::emitted(design), [("g".to_string(), 30.0), ("h".to_string(), 20.0), ("k".to_string(), 31.0)]);
}

/// `Self::GIVEN` in a default body of `trait C<const K: usize>: B<K>`, through `trait B<const M: usize>: A<{ M + 1 }, u8>`, folds
/// each clause in turn (§3.7.3): `M` is read as `K`, and the instance gives `K` the argument of the `impl` of `C`, so through
/// `W: C<2>` it reads `impl A<3, u8>` (30) and through `W: C<1>` `impl A<2, u8>` (20): `g + 10 h` is 230 in either order of the
/// `impl`s of `A`.
#[test]
fn a_constant_read_through_a_chain_of_supertraits_folds_each_link() {
    let (twenty, thirty) = ("impl A<2, u8> for S { const GIVEN: f64 = 20.0; }", "impl A<3, u8> for S { const GIVEN: f64 = 30.0; }");
    let sum = "g(S { a: 0.0 }) + 10.0 * h(S { a: 0.0 })";
    for impls in [format!("{twenty}\n{thirty}"), format!("{thirty}\n{twenty}")] {
        let items = format!("trait A<const N: usize, T> {{ const GIVEN: f64 = 99.0; }}\ntrait B<const M: usize>: A<{{ M + 1 }}, u8> {{}}\ntrait C<const K: usize>: B<K> {{ fn d(self) -> f64 {{ Self::GIVEN }} }}\n#[derive(Repr)] struct S {{ a: f64 }}\n{impls}\nimpl B<2> for S {{}}\nimpl B<1> for S {{}}\nimpl C<2> for S {{}}\nimpl C<1> for S {{}}\nfn g<W: C<2>>(w: W) -> f64 {{ w.d() }}\nfn h<W: C<1>>(w: W) -> f64 {{ w.d() }}");
        BoundDispatchDesign::assert_values(&BoundDispatchDesign::driving(&items, (sum, sum)), 230.0, 230.0);
    }
}

/// `Self::z()` in an `impl` of `A` calls `A`'s function with no `self` as `Self::GIVEN` reads its constant: `impl A<2, u8>` its
/// own `z` (20), `impl A<3, u8>`, which leaves `z` out, the trait's default for that `impl` (99), so `g + 10 h` is 299 in either
/// order of the `impl`s (§3.7.1, §3.7.9).
#[test]
fn a_function_an_impl_leaves_out_is_the_trait_default_for_that_impl() {
    let own = "impl A<2, u8> for S { fn z() -> f64 { 20.0 } fn d(self) -> f64 { Self::z() } }";
    let left_out = "impl A<3, u8> for S { fn d(self) -> f64 { Self::z() } }";
    let sum = "g(S { a: 0.0 }) + 10.0 * h(S { a: 0.0 })";
    for impls in [format!("{own}\n{left_out}"), format!("{left_out}\n{own}")] {
        let items = format!("trait A<const N: usize, T> {{ fn z() -> f64 {{ 99.0 }} fn d(self) -> f64; }}\n#[derive(Repr)] struct S {{ a: f64 }}\n{impls}\nfn g<W: A<3, u8>>(w: W) -> f64 {{ w.d() }}\nfn h<W: A<2, u8>>(w: W) -> f64 {{ w.d() }}");
        BoundDispatchDesign::assert_values(&BoundDispatchDesign::driving(&items, (sum, sum)), 299.0, 299.0);
    }
}

/// `Self::z()` in an `impl` of `B<M>: A<{ M + 1 }, u8>` calls the `z` of the `impl` of `A` its clause gives under the `impl`'s
/// arguments: in `impl B<2>` that of `impl A<3, u8>` (30), in `impl B<1>` that of `impl A<2, u8>` (20), so `g + 10 h` is 230 in
/// either order of the `impl`s of `A` (§3.7.2, §3.7.9).
#[test]
fn a_supertrait_function_called_through_self_in_an_impl_follows_its_clause() {
    let (twenty, thirty) = ("impl A<2, u8> for S { fn z() -> f64 { 20.0 } }", "impl A<3, u8> for S { fn z() -> f64 { 30.0 } }");
    let sum = "g(S { a: 0.0 }) + 10.0 * h(S { a: 0.0 })";
    for impls in [format!("{twenty}\n{thirty}"), format!("{thirty}\n{twenty}")] {
        let items = format!("trait A<const N: usize, T> {{ fn z() -> f64 {{ 99.0 }} }}\ntrait B<const M: usize>: A<{{ M + 1 }}, u8> {{ fn d(self) -> f64; }}\n#[derive(Repr)] struct S {{ a: f64 }}\n{impls}\nimpl B<2> for S {{ fn d(self) -> f64 {{ Self::z() }} }}\nimpl B<1> for S {{ fn d(self) -> f64 {{ Self::z() }} }}\nfn g<W: B<2>>(w: W) -> f64 {{ w.d() }}\nfn h<W: B<1>>(w: W) -> f64 {{ w.d() }}");
        BoundDispatchDesign::assert_values(&BoundDispatchDesign::driving(&items, (sum, sum)), 230.0, 230.0);
    }
}

/// `S::q(1.0)` and `S::q(true)` of `impl A<f64> for S` and `impl A<bool> for S`: the call's argument narrows the two candidates
/// to the one whose parameter takes it, the written `q` (1 + 20) and the trait's default for `impl A<bool>` (7), so
/// `S::q(1.0) + 10 S::q(true)` is 91; through `W: A<f64> + A<bool>` the same (§3.7.8, §3.7.9).
#[test]
fn a_call_through_a_type_is_narrowed_by_its_arguments() {
    let items = "trait A<T> { fn q(x: T) -> f64 { 7.0 } }\n#[derive(Repr)] struct S { a: f64 }\nimpl A<f64> for S { fn q(x: f64) -> f64 { x + 20.0 } }\nimpl A<bool> for S {}\nfn through<W: A<f64> + A<bool>>() -> f64 { W::q(1.0) + 10.0 * W::q(true) }";
    for sum in ["S::q(1.0) + 10.0 * S::q(true)", "through::<S>()"] {
        BoundDispatchDesign::assert_values(&BoundDispatchDesign::driving(items, (sum, sum)), 91.0, 91.0);
    }
}

/// `impl S { fn z }` and `impl A for S { fn z }`: `S::z()` is the inherent `z` (5), rank 1 of the lookup, whichever `impl` is
/// written first; both `z` run in one design, `S::z() + 10 S::w() + 10 g::<S>()` with `w` and `W::z` reaching `A`'s is 405 at
/// the analog body and 205 at the param, which reads no `g` (§3.7.8).
#[test]
fn an_inherent_function_comes_before_a_trait_function_of_its_name_in_either_order() {
    let (inherent, implemented) = ("impl S { fn z() -> f64 { 5.0 } }", "impl A for S { fn z() -> f64 { 20.0 } fn w() -> f64 { Self::z() } }");
    for impls in [format!("{inherent}\n{implemented}"), format!("{implemented}\n{inherent}")] {
        let items = format!("trait A {{ fn z() -> f64 {{ 99.0 }} fn w() -> f64; }}\n#[derive(Repr)] struct S {{ a: f64 }}\n{impls}\nfn g<W: A>() -> f64 {{ W::z() }}");
        BoundDispatchDesign::assert_values(&BoundDispatchDesign::driving(&items, ("S::z()", "S::z()")), 5.0, 5.0);
        BoundDispatchDesign::assert_values(&BoundDispatchDesign::driving(&items, ("S::z() + 10.0 * S::w()", "S::z() + 10.0 * S::w() + 10.0 * g::<S>()")), 205.0, 405.0);
    }
}

/// Two traits that give `S` a `get`, a `K` and a default `dflt` of one name, and two traits of one name in two modules: each
/// runs its own item, in either order of the `impl`s, in a param (`a`) and in an analog body (`b`). `via_one` is
/// `get + K + dflt / 10` of the first trait, 11.6 for `m1::T` and 22.7 for `m2::T`; `a` and `b` are `via_one + 1000 * via_two`.
#[test]
fn two_traits_that_give_one_type_an_item_of_one_name_run_their_own_items_in_either_order() {
    let (first, second) = ("impl m1::T for S { fn get(self) -> f64 { self.a + 1.0 } const K: f64 = 10.0; }", "impl m2::T for S { fn get(self) -> f64 { self.a + 2.0 } const K: f64 = 20.0; }");
    for impls in [format!("{first}\n{second}"), format!("{second}\n{first}")] {
        let items = format!(
            "mod m1 {{ pub trait T {{ fn get(self) -> f64; fn dflt(self) -> f64 {{ 1.0 }} const K: f64; }} }}\n\
             mod m2 {{ pub trait T {{ fn get(self) -> f64; fn dflt(self) -> f64 {{ 2.0 }} const K: f64; }} }}\n\
             #[derive(Repr)] struct S {{ a: f64 }}\n{impls}\n\
             fn one<X: m1::T>(t: X) -> f64 {{ t.get() + X::K + t.dflt() * 0.1 }}\nfn two<X: m2::T>(t: X) -> f64 {{ t.get() + X::K + t.dflt() * 0.1 }}"
        );
        let sum = "one(S { a: 0.5 }) + 1000.0 * two(S { a: 0.5 })";
        BoundDispatchDesign::assert_values(&BoundDispatchDesign::driving(&items, (sum, sum)), 22711.6, 22711.6);
    }
}

/// `impl S { const K }` and `impl A for S { const K }`: `S::K` is the inherent `K` (5) whichever `impl` is written first
/// (§3.7.8).
#[test]
fn an_inherent_constant_comes_before_a_trait_constant_of_its_name_in_either_order() {
    let (inherent, implemented) = ("impl S { const K: f64 = 5.0; }", "impl A for S { const K: f64 = 20.0; }");
    for impls in [format!("{inherent}\n{implemented}"), format!("{implemented}\n{inherent}")] {
        let items = format!("trait A {{ const K: f64 = 99.0; }}\n#[derive(Repr)] struct S {{ a: f64 }}\n{impls}");
        BoundDispatchDesign::assert_values(&BoundDispatchDesign::driving(&items, ("S::K", "S::K")), 5.0, 5.0);
    }
}

/// Inside `impl A for S`, which writes `z` and `K`, `Self::z()` and `Self::K` are the `impl`'s own (20), before the inherent
/// `z` and `K` of `impl S` (5), whichever `impl` is written first (§3.7.2).
#[test]
fn self_in_a_trait_impl_reads_the_impl_own_item_before_an_inherent_one() {
    for (inherent, implemented, declared) in [
        ("impl S { fn z() -> f64 { 5.0 } }", "impl A for S { fn z() -> f64 { 20.0 } fn w() -> f64 { Self::z() } }", "fn z() -> f64; fn w() -> f64;"),
        ("impl S { const K: f64 = 5.0; }", "impl A for S { const K: f64 = 20.0; fn w() -> f64 { Self::K } }", "const K: f64; fn w() -> f64;"),
    ] {
        for impls in [format!("{inherent}\n{implemented}"), format!("{implemented}\n{inherent}")] {
            let items = format!("trait A {{ {declared} }}\n#[derive(Repr)] struct S {{ a: f64 }}\n{impls}");
            BoundDispatchDesign::assert_values(&BoundDispatchDesign::driving(&items, ("S::w()", "S::w()")), 20.0, 20.0);
        }
    }
}

/// `W::<3>::z()` and `W::<3>::K` read the `impl A for W<3>` (3 and 30), `W::<2>::z()` and `W::<2>::K` the one for `W<2>` (2 and 20): the
/// arguments written on the owner of the path choose the `impl` the instance runs, in a param (`a`) and in an analog body (`b`).
/// `a` is 3 + 20 = 23 and `b` is 3 + 20 + 100 * 2 + 1000 * 30 = 30223.
#[test]
fn turbofish_on_an_owner_type_runs_the_impl_of_its_arguments() {
    let items = "trait A { fn z() -> f64; const K: f64; }\n#[derive(Repr)] struct W<const N: usize> { a: f64 }\nimpl A for W<2> { fn z() -> f64 { 2.0 } const K: f64 = 20.0; }\nimpl A for W<3> { fn z() -> f64 { 3.0 } const K: f64 = 30.0; }";
    let swapped = "trait A { fn z() -> f64; const K: f64; }\n#[derive(Repr)] struct W<const N: usize> { a: f64 }\nimpl A for W<3> { fn z() -> f64 { 3.0 } const K: f64 = 30.0; }\nimpl A for W<2> { fn z() -> f64 { 2.0 } const K: f64 = 20.0; }";
    for items in [items, swapped] {
        BoundDispatchDesign::assert_values(&BoundDispatchDesign::driving(items, ("W::<3>::z() + W::<2>::K", "W::<3>::z() + W::<2>::K + 100.0 * W::<2>::z() + 1000.0 * W::<3>::K")), 23.0, 30223.0);
    }
}

/// `G::<f32>::k()` and `G::<f32>::K` of an inherent `impl G<f32>` beside an inherent `impl G<f64>`: the arguments written on the
/// owner choose the `impl` (§3.7.8), never the first written, so `k` and `K` give 32 for `f32` and 64 for `f64` (6432 for
/// `G::<f32>::k() + 100 G::<f64>::k()`), in a param value, an analog body and a reaction, in both orders of the `impl`s and of
/// the items; an owner no inherent `impl` is written for has no such item (`E0161`).
#[test]
fn turbofish_on_the_owner_of_an_inherent_item_runs_the_impl_of_its_arguments() {
    let narrow = "impl G<f32> { fn k() -> f64 { 32.0 } const K: f64 = 32.0; }\n";
    let wide = "impl G<f64> { fn k() -> f64 { 64.0 } const K: f64 = 64.0; }\n";
    for (first, second) in [(narrow, wide), (wide, narrow)] {
        let items = format!("struct G<T> {{ v: T }}\n{first}{second}");
        BoundDispatchDesign::assert_in_every_position(&items, "G::<f32>::k() + G::<f64>::k() * 100.0", 6432.0);
        BoundDispatchDesign::assert_in_every_position(&items, "G::<f32>::K + G::<f64>::K * 100.0", 6432.0);
    }
    let design = BoundDispatchDesign::driving(&format!("struct G<T> {{ v: T }}\n{narrow}"), ("G::<u8>::k()", "1.0"));
    let Failure::Diagnostics { found, .. } = BoundDispatchDesign::failure(&design, "op") else { panic!("`G::<u8>::k()` was not refused") };
    let codes: Vec<&str> = found.iter().map(|d| d.diagnostic.code.as_ref()).collect();
    assert_eq!(codes, ["E0161"], "{found:?}");
}

/// `G::<f64>::k` where no inherent `impl` for `G<f64>` writes `k` but `impl Kk for G<f64>` does: the lookup goes on to rank 2
/// (§3.7.8) and reads the trait's `k` (1), while `G::<f32>::k` reads the inherent one (32), never `E0161`; so
/// `G::<f64>::k() + 100 G::<f32>::k()` is 3201, and the same for `K`, in a param value, an analog body and a reaction, in both
/// orders of the `impl`s and of the items.
#[test]
fn an_owner_with_arguments_and_no_inherent_item_reads_the_trait_implementation() {
    let traits = "trait Kk { fn k() -> f64; const K: f64; }\nimpl Kk for G<f64> { fn k() -> f64 { 1.0 } const K: f64 = 1.0; }\n";
    let narrow = "impl G<f32> { fn k() -> f64 { 32.0 } const K: f64 = 32.0; }\n";
    for (first, second) in [(traits, narrow), (narrow, traits)] {
        let items = format!("struct G<T> {{ v: T }}\n{first}{second}");
        BoundDispatchDesign::assert_in_every_position(&items, "G::<f64>::k() + G::<f32>::k() * 100.0", 3201.0);
        BoundDispatchDesign::assert_in_every_position(&items, "G::<f64>::K + G::<f32>::K * 100.0", 3201.0);
    }
}

/// `Self::k()` and `Self::K` inside `impl G<f64>`, when `impl G<f32>` also writes them: `Self` is `G<f64>`, whose arguments choose
/// the `impl` by the lookup (§3.7.8), never the first written, so `s` gives 32 through `G<f32>` and 64 through `G<f64>` (6432 for
/// `G::<f32>::s() + 100 G::<f64>::s()`), in a param value, an analog body and a reaction, in both orders of the `impl`s and of
/// the items.
#[test]
fn self_in_an_inherent_impl_reads_the_item_of_its_own_arguments() {
    let narrow = "impl G<f32> { fn k() -> f64 { 32.0 } const K: f64 = 32.0; fn s() -> f64 { Self::k() } fn t() -> f64 { Self::K } }\n";
    let wide = "impl G<f64> { fn k() -> f64 { 64.0 } const K: f64 = 64.0; fn s() -> f64 { Self::k() } fn t() -> f64 { Self::K } }\n";
    for (first, second) in [(narrow, wide), (wide, narrow)] {
        let items = format!("struct G<T> {{ v: T }}\n{first}{second}");
        BoundDispatchDesign::assert_in_every_position(&items, "G::<f32>::s() + G::<f64>::s() * 100.0", 6432.0);
        BoundDispatchDesign::assert_in_every_position(&items, "G::<f32>::t() + G::<f64>::t() * 100.0", 6432.0);
    }
}

/// `Self::k()` and `Self::K` inside `impl<T> G<T>`, when only `impl G<f32>` and `impl G<f64>` write them: `Self` is `G<T>`, whose
/// arguments are the instance's, so `G::<f32>::m()` reads the `f32` impl's (32) and `G::<f64>::m()` the `f64` impl's (64), 6432
/// for `G::<f32>::m() + 100 G::<f64>::m()`, never the first impl written for both; `G::<u8>::m()`, whose `Self` no impl writes `k`
/// for, is `E0161` where it is instantiated. In a param value, an analog body and a reaction, both orders of the impls and items.
#[test]
fn self_in_a_generic_implementation_reads_the_item_of_the_instance() {
    let narrow = "impl G<f32> { fn k() -> f64 { 32.0 } const K: f64 = 32.0; }\n";
    let wide = "impl G<f64> { fn k() -> f64 { 64.0 } const K: f64 = 64.0; }\n";
    let generic = "impl<T> G<T> { fn m() -> f64 { Self::k() } fn n() -> f64 { Self::K } }\n";
    for (first, second) in [(narrow, wide), (wide, narrow)] {
        let items = format!("struct G<T> {{ v: T }}\n{first}{second}{generic}");
        BoundDispatchDesign::assert_in_every_position(&items, "G::<f32>::m() + G::<f64>::m() * 100.0", 6432.0);
        BoundDispatchDesign::assert_in_every_position(&items, "G::<f32>::n() + G::<f64>::n() * 100.0", 6432.0);
        BoundDispatchDesign::assert_refused_in_every_position(&items, "G::<u8>::m()", "E0161");
    }
}

/// A `const` whose value holds a function value is a value in every position (§3.9.2): a field beside the function is read
/// (`C.k`, 4), the function a field holds is called (`(C.g)(3.0)`, 6), a closure held by a field too (`(D.g)(2.0)`, 10), the whole
/// value is passed (`run(D, 2.0)`, 11), and an array of `fn`s is indexed and called (`FS[1](3.0)`, 6), 72064 in all, in a param
/// value, an analog body and a reaction, both orders of the items; never `E0188` for a body.
#[test]
fn a_constant_that_holds_a_function_value_is_read_in_every_position() {
    let items = "fn h1(a: f64) -> f64 { a }\nfn h2(a: f64) -> f64 { 2.0 * a }\nstruct S { g: fn(f64) -> f64, k: f64 }\n\
                 const C: S = S { g: h2, k: 4.0 };\nconst D: S = S { g: |a: f64| a * 5.0, k: 1.0 };\nconst FS: [fn(f64) -> f64; 2] = [h1, h2];\n\
                 fn run(s: S, x: f64) -> f64 { (s.g)(x) + s.k }";
    BoundDispatchDesign::assert_in_every_position(items, "C.k + (C.g)(3.0) * 10.0 + (D.g)(2.0) * 100.0 + run(D, 2.0) * 1000.0 + FS[1](3.0) * 10000.0", 72064.0);
}

/// `Self::k()` inside `impl<T> G<T>` for an instance no inherent `impl` writes `k` for reads it through a trait `impl` for the type,
/// rank 2 (§3.7.8): with `impl<T> Kk for G<T>` giving 1, `G::<u8>::m()` is 1 while `G::<f32>` and `G::<f64>` keep their inherent 32 and
/// 64 (64321 in all); with `impl Kk for G<u8>` alone, `G::<u8>::m()` is its 1 (321 beside `G::<f32>`'s 32). In a param value, an
/// analog body and a reaction, both orders of the `impl`s and of the items; never `E0161`.
#[test]
fn self_in_a_generic_implementation_falls_to_a_trait_for_an_instance_no_inherent_item_covers() {
    let trait_item = "trait Kk { fn k() -> f64; }\n";
    let narrow = "impl G<f32> { fn k() -> f64 { 32.0 } }\n";
    let wide = "impl G<f64> { fn k() -> f64 { 64.0 } }\n";
    let generic = "impl<T> G<T> { fn m() -> f64 { Self::k() } }\n";
    for (first, second) in [(narrow, wide), (wide, narrow)] {
        let items = format!("struct G<T> {{ v: T }}\n{trait_item}impl<T> Kk for G<T> {{ fn k() -> f64 {{ 1.0 }} }}\n{first}{second}{generic}");
        BoundDispatchDesign::assert_in_every_position(&items, "G::<u8>::m() + G::<f32>::m() * 10.0 + G::<f64>::m() * 1000.0", 64321.0);
    }
    for (first, second) in [("impl Kk for G<u8> { fn k() -> f64 { 1.0 } }\n", narrow), (narrow, "impl Kk for G<u8> { fn k() -> f64 { 1.0 } }\n")] {
        let items = format!("struct G<T> {{ v: T }}\n{trait_item}{first}{second}{generic}");
        BoundDispatchDesign::assert_in_every_position(&items, "G::<u8>::m() + G::<f32>::m() * 10.0", 321.0);
    }
}

/// `Self::k(..)` inside `impl<T> G<T>` is typed by the first inherent `impl` that writes `k`, so every other one must share its
/// signature: `impl G<f64> { fn k() }` beside `impl G<f32> { fn k(x: f64) }` is `E0141` for `Self::k(32.0)`, and a `k` that returns
/// `u8` beside one that returns `f64` is `E0180` (§3.2.4, §3.7.8), in a param value, an analog body and a reaction, both orders of
/// the `impl`s and of the items; never the silent 64 of the argument dropped, nor an internal error.
#[test]
fn self_in_a_generic_implementation_refuses_items_of_another_signature() {
    let taking = "impl G<f32> { fn k(x: f64) -> f64 { x } }\n";
    let bare = "impl G<f64> { fn k() -> f64 { 64.0 } }\n";
    for (first, second) in [(taking, bare), (bare, taking)] {
        let call = if first == taking { "Self::k(32.0)" } else { "Self::k()" };
        let items = format!("struct G<T> {{ v: T }}\n{first}{second}impl<T> G<T> {{ fn m() -> f64 {{ {call} }} }}\n");
        BoundDispatchDesign::assert_refused_in_every_position(&items, "G::<f64>::m()", "E0141");
    }
    let real = "impl G<f32> { fn k() -> f64 { 32.5 } }\n";
    let integer = "impl G<f64> { fn k() -> u8 { 64u8 } }\n";
    for (first, second) in [(real, integer), (integer, real)] {
        let items = format!("struct G<T> {{ v: T }}\n{first}{second}impl<T> G<T> {{ fn m() -> f64 {{ Self::k() as f64 }} }}\n");
        BoundDispatchDesign::assert_refused_in_every_position(&items, "G::<f32>::m() + G::<f64>::m() * 100.0", "E0180");
    }
}

/// `Self::k()` in `impl<T> G<T>`, with `impl G<f32>` and `impl G<f64>` writing `k() -> f64` and `impl Nm for G<f32>` writing a
/// `k` of another arity: rank 1 serves both instances, so the trait item is never reached and its signature is no candidate's
/// (§3.7.8); 32 + 64 * 10 = 672 in a param value, an analog body and a reaction, both orders of the `impl`s and of the items.
#[test]
fn self_in_a_generic_implementation_leaves_out_a_trait_item_rank_one_covers() {
    let unreachable = "trait Nm { fn k(x: u8) -> u8; }\nimpl Nm for G<f32> { fn k(x: u8) -> u8 { x } }\n";
    let inherent = "impl G<f32> { fn k() -> f64 { 32.0 } }\nimpl G<f64> { fn k() -> f64 { 64.0 } }\n";
    for (first, second) in [(unreachable, inherent), (inherent, unreachable)] {
        let items = format!("struct G<T> {{ v: T }}\n{first}{second}impl<T> G<T> {{ fn m() -> f64 {{ Self::k() }} }}\n");
        BoundDispatchDesign::assert_in_every_position(&items, "G::<f32>::m() + G::<f64>::m() * 10.0", 672.0);
    }
}

/// `G::k()` and `G::K` with no arguments written on `G`, when `impl G<f32>` and `impl G<f64>` both write them: nothing chooses one
/// (§3.7.8), so the read is `E0181` in a param value, an analog body and a reaction, in both orders of the `impl`s and of the
/// items, never the first `impl` written; with one `impl` that writes `k`, `G::k()` reads it (32).
#[test]
fn an_owner_with_no_arguments_and_two_inherent_items_is_e0181() {
    let narrow = "impl G<f32> { fn k() -> f64 { 32.0 } const K: f64 = 32.0; }\n";
    let wide = "impl G<f64> { fn k() -> f64 { 64.0 } const K: f64 = 64.0; }\n";
    for (first, second) in [(narrow, wide), (wide, narrow)] {
        let items = format!("struct G<T> {{ v: T }}\n{first}{second}");
        BoundDispatchDesign::assert_refused_in_every_position(&items, "G::k()", "E0181");
        BoundDispatchDesign::assert_refused_in_every_position(&items, "G::K", "E0181");
    }
    BoundDispatchDesign::assert_in_every_position(&format!("struct G<T> {{ v: T }}\n{narrow}"), "G::k()", 32.0);
}

/// `T::from(x)` through `T: From<f64>` and `T::ZERO` through `T: Zero` run the impl of the instance's type: `Q`'s `from` doubles (2.5 gives 5),
/// `Zero` of an `f64` is 0 and `Q`'s own `ONE` is 7, in a param (`a`) and in an analog body (`b`).
#[test]
fn a_built_in_trait_item_through_a_bound_runs_the_impl_of_the_instance() {
    let items = "#[derive(Repr)] struct Q { x: f64 }\nimpl From<f64> for Q { fn from(v: f64) -> Q { Q { x: v * 2.0 } } }\nfn conv<T: From<f64>>(x: f64) -> T { T::from(x) }\nfn zed<T: Zero>() -> T { T::ZERO }\n\
                 trait One { const ONE: Self; }\nimpl One for Q { const ONE: Q = Q { x: 7.0 }; }\nfn one<T: One>() -> T { T::ONE }";
    let (a_sum, b_sum) = ("conv::<Q>(2.5).x + zed::<f64>() + one::<Q>().x", "conv::<Q>(2.5).x + 10.0 * (zed::<f64>() + 1.0) + 100.0 * one::<Q>().x");
    BoundDispatchDesign::assert_values(&BoundDispatchDesign::driving(items, (a_sum, b_sum)), 12.0, 715.0);
}

/// `S::q(2.0)` of `impl<T> A<T> for S` and a trait default `fn q(x: T) -> f64`: the call's argument gives `T` (an `f64`), so the call
/// checks and runs the default for that impl (7 + the argument), in a param (`a`) and in an analog body (`b`); an argument of another type
/// gives the default for that `T`, and a second `impl` for another `Self` is read apart.
#[test]
fn a_trait_default_through_a_generic_impl_reads_its_parameter_from_the_argument() {
    let items = "trait A<T> { fn q(x: T) -> f64 { 7.0 } }\n#[derive(Repr)] struct S { a: f64 }\nimpl<T> A<T> for S {}";
    BoundDispatchDesign::assert_values(&BoundDispatchDesign::driving(items, ("S::q(2.0)", "S::q(2.0) + 10.0 * S::q(true)")), 7.0, 77.0);
}

/// `#[derive(Default)] struct S(Q); impl Default for S { .. }`: the derive is an `impl` of `Default` beside the written one, `E0187` at the
/// written `impl` in a param value and in an analog body, in both declaration orders, never the written impl's value (9).
#[test]
fn a_derive_beside_a_written_impl_is_refused_in_a_value_and_a_body() {
    let defined = "#[derive(Repr)] struct Q { x: f64 }\nimpl Default for Q { fn default() -> Q { Q { x: 4.0 } } }\n";
    let (derive, written) = ("#[derive(Repr, Default)] struct S(Q);\n", "impl Default for S { fn default() -> S { S(Q { x: 9.0 }) } }\n");
    for (first, second) in [(derive, written), (written, derive)] {
        for (a_sum, b_sum) in [("S::default().0.x", "1.0"), ("1.0", "S::default().0.x")] {
            let design = BoundDispatchDesign::driving(&format!("{defined}{first}{second}"), (a_sum, b_sum));
            let directory = tempfile::tempdir().expect("tmp");
            let file = directory.path().join("dispatch.msl");
            std::fs::write(&file, &design).expect("write");
            let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
            let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), print: vec!["a".into(), "b".into()], ..RequestOverrides::default() };
            let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
            let Err(Failure::Diagnostics { found, .. }) = Session::open(&project, &spec, &CompileCache::shared().settings()) else { panic!("`{a_sum}` / `{b_sum}` with `{first}{second}` was not refused") };
            let message = found.iter().map(|d| format!("{} {}", d.diagnostic.code, d.diagnostic.message)).collect::<Vec<_>>().join("; ");
            assert!(message.contains("E0187"), "{message}");
        }
    }
}

/// `Default` through an owner type runs: `G::default()` where a `G<D2>` is expected and `G::<Q>::default()` give `Q`'s 3, and `Default::default()`
/// where `()` is expected runs, in a param (`a`) and in an analog body (`b`): `a` is 3 + 3 + 5 = 11, `b` is 3 + 10 * 3 + 100 * 5 = 533.
#[test]
fn default_through_an_owner_type_runs() {
    let items = "#[derive(Repr)] struct Q { x: f64 }\nimpl Default for Q { fn default() -> Q { Q { x: 3.0 } } }\n#[derive(Repr, Default)] struct D2 { a: Q }\n#[derive(Repr, Default)] struct G<T> { v: T }\n\
                 fn through_position() -> f64 { let h: G<D2> = G::default(); h.v.a.x }\nfn through_owner() -> f64 { G::<Q>::default().v.x }\nfn through_unit() -> f64 { let u: () = Default::default(); 5.0 }";
    let (a_sum, b_sum) = ("through_position() + through_owner() + through_unit()", "through_owner() + 10.0 * through_position() + 100.0 * through_unit()");
    BoundDispatchDesign::assert_values(&BoundDispatchDesign::driving(items, (a_sum, b_sum)), 11.0, 533.0);
}

/// An operator on a type parameter is the call of its bound, which the instance runs: for a struct the `impl`'s `neg`, for a number type the
/// built-in operator (`larger(3u8, 200)` is 200, `neg(2.0)` is -2), in a param (`a`) and in an analog body (`b`).
#[test]
fn an_operator_through_a_bound_runs_the_impl_of_a_struct_and_the_built_in_of_a_number() {
    let items = "fn larger<T: PartialOrd>(a: T, b: T) -> T { if a > b { a } else { b } }\nfn negate<T: Neg>(a: T) -> T { -a }\n#[derive(Repr)] struct Q { x: f64 }\nimpl Neg for Q { fn neg(self) -> Q { Q { x: 0.0 - self.x } } }";
    let (a_sum, b_sum) = ("larger(3u8, 200) as f64 + larger(2.5, 1.5)", "larger(3u8, 200) as f64 + larger(2.5, 1.5) + negate(Q { x: 4.0 }).x + negate(2.0)");
    BoundDispatchDesign::assert_values(&BoundDispatchDesign::driving(items, (a_sum, b_sum)), 202.5, 196.5);
}

/// An operator through a bound runs the impl the instance picks, whatever the type is: the derived `PartialOrd` and `PartialEq` of a
/// struct and of an enum, a written `impl`, a number type (`extern "intrinsic"`) and the built-in `As` of an enum, in a param, an
/// analog body and a digital body, the items written before and after the modules.
#[test]
fn an_operator_through_a_bound_runs_the_impl_the_instance_picks_in_every_position() {
    let derived = "#[derive(Repr, PartialEq, PartialOrd)] struct S { x: f64, y: u8 }\n#[derive(Repr, PartialEq, PartialOrd)] enum E { A, B, C }\n\
                   fn less<T: PartialOrd>(a: T, b: T) -> bool { a < b }\nfn at_least<T: PartialOrd>(a: T, b: T) -> bool { a >= b }\n\
                   fn same<T: PartialEq>(a: T, b: T) -> bool { a == b }\nfn differ<T: PartialEq>(a: T, b: T) -> bool { a != b }";
    let decide = |condition: &str, weight: &str| format!("(if {condition} {{ {weight} }} else {{ 0.0 }})");
    let struct_order = [decide("less(S { x: 1.0, y: 2 }, S { x: 1.0, y: 3 })", "1.0"), decide("at_least(S { x: 1.0, y: 2 }, S { x: 1.0, y: 3 })", "10.0")].join(" + ");
    BoundDispatchDesign::assert_in_every_position(derived, &struct_order, 1.0);
    let enum_order = [decide("less(E::A, E::C)", "1.0"), decide("less(E::C, E::B)", "10.0")].join(" + ");
    BoundDispatchDesign::assert_in_every_position(derived, &enum_order, 1.0);
    let equality = [decide("same(S { x: 1.0, y: 2 }, S { x: 1.0, y: 2 })", "1.0"), decide("differ(S { x: 1.0, y: 2 }, S { x: 2.0, y: 2 })", "10.0"), decide("differ(E::B, E::B)", "100.0")].join(" + ");
    BoundDispatchDesign::assert_in_every_position(derived, &equality, 11.0);
    let written = "struct V { x: f64 }\nimpl PartialEq for V { fn eq(self, other: V) -> bool { self.x + 1.0 == other.x } fn ne(self, other: V) -> bool { self.x + 1.0 != other.x } }\n\
                   impl Add for V { fn add(self, rhs: V) -> V { V { x: self.x * 10.0 + rhs.x } } }\n\
                   fn same<T: PartialEq>(a: T, b: T) -> bool { a == b }\nfn plus<T: Add<T, T>>(a: T, b: T) -> T { a + b }";
    let by_impl = format!("{} + plus(V {{ x: 2.0 }}, V {{ x: 3.0 }}).x", decide("same(V { x: 1.0 }, V { x: 2.0 })", "1.0"));
    BoundDispatchDesign::assert_in_every_position(written, &by_impl, 24.0);
    let numbers = "fn less<T: PartialOrd>(a: T, b: T) -> bool { a < b }\nfn same<T: PartialEq>(a: T, b: T) -> bool { a == b }\nfn plus<T: Add<T, T>>(a: T, b: T) -> T { a + b }";
    let by_builtin = [decide("less(3u8, 4u8)", "1.0"), decide("same(2.5, 2.5)", "10.0"), "(plus(20u8, 30u8) as f64)".to_string(), decide("less(-3i16, 2i16)", "100.0")].join(" + ");
    BoundDispatchDesign::assert_in_every_position(numbers, &by_builtin, 161.0);
}

/// `x as T` is the `As` impl the instance picks: the enum without fields to an integer (its discriminant), and `x as f64` through a bound
/// `T: As<f64>`, in a param, an analog body and a digital body, the items written before and after the modules.
#[test]
fn a_cast_runs_the_as_impl_the_instance_picks_in_every_position() {
    let discriminant = "enum E { A, B, C }\nfn code(e: E) -> f64 { (e as u8) as f64 }";
    BoundDispatchDesign::assert_in_every_position(discriminant, "code(E::A) + code(E::C) * 10.0", 20.0);
    let enum_bound = "#[derive(Repr)] enum E { A, B, C }\nfn narrow<T: As<u8>>(x: T) -> u8 { x as u8 }\nfn signed<T: As<i16>>(x: T) -> i16 { x as i16 }";
    BoundDispatchDesign::assert_in_every_position(enum_bound, "(narrow(E::C) as f64) + (narrow(E::A) as f64) * 10.0 + (signed(E::B) as f64) * 100.0", 102.0);
    let through_bound = "fn wide<T: As<f64>>(a: T) -> f64 { a as f64 }";
    BoundDispatchDesign::assert_in_every_position(through_bound, "wide(7u8) + wide(2.5) * 10.0 + wide(-3i16) * 100.0", -268.0);
}

/// A derived `==` compares part by part, each part through its own impl (H.8 rule 2): a struct, a generic struct, an enum payload, a
/// tuple, a nested struct, an array and an `Option` whose part writes an `impl PartialEq` that looks at `x` only (so `tag` differs and the
/// values are equal), directly and through a `T: PartialEq` bound, `!=` the negation, in a param, an analog body and a digital body.
#[test]
fn a_derived_equality_compares_each_part_through_its_own_impl_in_every_position() {
    let part = "#[derive(Repr)] struct V { x: f64, tag: u8 }\nimpl PartialEq for V { fn eq(self, o: V) -> bool { self.x == o.x } fn ne(self, o: V) -> bool { self.x != o.x } }\nfn same<T: PartialEq>(a: T, b: T) -> bool { a == b }";
    let decide = |condition: &str, weight: &str| format!("(if {condition} {{ {weight} }} else {{ 0.0 }})");
    let (one, nine, other) = ("V { x: 1.0, tag: 1 }", "V { x: 1.0, tag: 9 }", "V { x: 2.0, tag: 1 }");
    let record = format!("{part}\n#[derive(Repr, PartialEq)] struct W {{ v: V, k: u8 }}");
    let direct = [decide(&format!("(W {{ v: {one}, k: 3 }}) == (W {{ v: {nine}, k: 3 }})"), "1.0"), decide(&format!("same(W {{ v: {one}, k: 3 }}, W {{ v: {nine}, k: 3 }})"), "10.0"), decide(&format!("(W {{ v: {one}, k: 3 }}) != (W {{ v: {other}, k: 3 }})"), "100.0"), decide(&format!("same(W {{ v: {one}, k: 3 }}, W {{ v: {one}, k: 4 }})"), "1000.0")].join(" + ");
    BoundDispatchDesign::assert_in_every_position(&record, &direct, 111.0);
    let generic = format!("{part}\n#[derive(Repr, PartialEq)] struct G<U> {{ v: U }}");
    let by_generic = [decide(&format!("same(G {{ v: {one} }}, G {{ v: {nine} }})"), "10.0"), decide("same(G { v: 2u8 }, G { v: 2u8 })", "1.0"), decide("same(G { v: 2u8 }, G { v: 3u8 })", "100.0")].join(" + ");
    BoundDispatchDesign::assert_in_every_position(&generic, &by_generic, 11.0);
    let variants = format!("{part}\n#[derive(Repr, PartialEq)] enum E {{ A, B(V), C(V, u8) }}");
    let by_variant = [decide(&format!("same(E::B({one}), E::B({nine}))"), "10.0"), decide("same(E::A, E::A)", "1.0"), decide(&format!("same(E::B({one}), E::A)"), "100.0"), decide(&format!("(E::C({one}, 1)) == (E::C({nine}, 2))"), "1000.0"), decide(&format!("(E::B({one})) != (E::B({nine}))"), "10000.0")].join(" + ");
    BoundDispatchDesign::assert_in_every_position(&variants, &by_variant, 11.0);
    let nested = format!("{part}\n#[derive(Repr, PartialEq)] struct T2 {{ t: (V, u8) }}\n#[derive(Repr, PartialEq)] struct Outer {{ w: T2, n: u8 }}\n#[derive(Repr, PartialEq)] struct Row {{ a: [V; 2] }}");
    let by_nesting = [decide(&format!("same(Outer {{ w: T2 {{ t: ({one}, 2) }}, n: 1 }}, Outer {{ w: T2 {{ t: ({nine}, 2) }}, n: 1 }})"), "1.0"), decide(&format!("same(Outer {{ w: T2 {{ t: ({one}, 2) }}, n: 1 }}, Outer {{ w: T2 {{ t: ({nine}, 3) }}, n: 1 }})"), "100.0"), decide(&format!("same(Row {{ a: [{one}, {one}] }}, Row {{ a: [{nine}, {one}] }})"), "10.0"), decide(&format!("same(Row {{ a: [{one}, {one}] }}, Row {{ a: [{nine}, {other}] }})"), "1000.0")].join(" + ");
    BoundDispatchDesign::assert_in_every_position(&nested, &by_nesting, 11.0);
    let optional = format!("{part}\n#[derive(Repr, PartialEq)] struct W {{ o: V? }}\nfn some(x: f64, t: u8) -> W {{ W {{ o: Some(V {{ x: x, tag: t }}) }} }}\nfn none() -> W {{ W {{ o: None }} }}");
    let by_option = [decide("some(1.0, 1) == some(1.0, 9)", "1.0"), decide("some(1.0, 1) == some(2.0, 1)", "10.0"), decide("some(1.0, 1) == none()", "100.0"), decide("none() == some(1.0, 1)", "1000.0"), decide("none() == none()", "10000.0"), decide("same(some(1.0, 1), some(1.0, 9))", "100000.0"), decide("some(1.0, 1) != some(2.0, 1)", "1000000.0")].join(" + ");
    BoundDispatchDesign::assert_in_every_position(&optional, &by_option, 1_110_001.0);
}

/// A derived `PartialOrd` over `f32` and `f64` fields, mixed with an integer field, orders field by field, the first difference
/// deciding, through the four comparison operators of a `T: PartialOrd` bound, and a derived `==` over an `f32` field reads
/// `0.0 == -0.0`, in a param, an analog body and a digital body.
#[test]
fn a_derived_order_over_float_fields_decides_at_the_first_difference_in_every_position() {
    let items = "#[derive(PartialEq, PartialOrd)] struct H { v: f32 }\n#[derive(PartialEq, PartialOrd)] struct D { v: f64 }\n#[derive(PartialEq, PartialOrd)] struct M { a: u8, v: f32, w: f64 }\n\
                 fn less<T: PartialOrd>(a: T, b: T) -> bool { a < b }\nfn le<T: PartialOrd>(a: T, b: T) -> bool { a <= b }\nfn gt<T: PartialOrd>(a: T, b: T) -> bool { a > b }\nfn ge<T: PartialOrd>(a: T, b: T) -> bool { a >= b }\nfn same<T: PartialEq>(a: T, b: T) -> bool { a == b }";
    let decide = |condition: &str, weight: &str| format!("(if {condition} {{ {weight} }} else {{ 0.0 }})");
    let m = |a: u8, v: &str, w: &str| format!("M {{ a: {a}, v: {v}, w: {w} }}");
    let ordered = [
        decide("less(H { v: 0.1 }, H { v: 0.2 })", "1.0"), decide("less(H { v: 0.2f32 }, H { v: 0.1f32 })", "1000000.0"), decide("less(D { v: 0.1 }, D { v: 0.2 })", "10.0"),
        decide("le(H { v: 0.5 }, H { v: 0.5 })", "100.0"), decide("gt(H { v: 0.7 }, H { v: 0.5 })", "1000.0"), decide("ge(H { v: 0.3 }, H { v: 0.7 })", "2000000.0"),
        decide(&format!("less({}, {})", m(1, "0.9", "0.1"), m(2, "0.1", "0.0")), "10000.0"), decide(&format!("gt({}, {})", m(1, "0.5", "0.9"), m(1, "0.5", "0.1")), "100000.0"),
        decide(&format!("ge({}, {})", m(1, "0.5", "0.1"), m(1, "0.5", "0.1")), "20000000.0"), decide("same(H { v: 0.0 }, H { v: -0.0 })", "200000000.0"),
    ].join(" + ");
    BoundDispatchDesign::assert_in_every_position(items, &ordered, 220_111_111.0);
}

/// A written `impl PartialOrd` satisfies `T: PartialOrd` as a derive does, and its order is what `less` runs (H.8 rule 6): with
/// `PartialEq` derived (`H`) and written (`K`), on a struct and on `G<f32>` with a suffixed and an open literal; every written
/// order is reversed, so the derived order would give the other arm. In a param, an analog body and a digital body, the items
/// written before and after the modules.
#[test]
fn a_written_partial_ord_satisfies_its_bound() {
    let reversed = |ty: &str| format!("impl PartialOrd for {ty} {{ fn lt(self, o: {ty}) -> bool {{ self.v > o.v }} fn le(self, o: {ty}) -> bool {{ self.v >= o.v }} fn gt(self, o: {ty}) -> bool {{ self.v < o.v }} fn ge(self, o: {ty}) -> bool {{ self.v <= o.v }} }}");
    let equal = |ty: &str| format!("impl PartialEq for {ty} {{ fn eq(self, o: {ty}) -> bool {{ self.v == o.v }} fn ne(self, o: {ty}) -> bool {{ self.v != o.v }} }}");
    let items = format!(
        "#[derive(PartialEq)] struct H {{ v: f64 }}\n{}\nstruct K {{ v: f64 }}\n{}\n{}\nstruct G<T> {{ v: T }}\n{}\n{}\nfn less<T: PartialOrd>(a: T, b: T) -> bool {{ a < b }}",
        reversed("H"), equal("K"), reversed("K"), equal("G<f32>"), reversed("G<f32>")
    );
    let expression = "(if less(H { v: 0.1 }, H { v: 0.2 }) { 1.0 } else { 2.0 }) + (if less(K { v: 0.1 }, K { v: 0.2 }) { 10.0 } else { 20.0 }) + (if less(G { v: 2.0f32 }, G { v: 3.0f32 }) { 100.0 } else { 200.0 }) + (if less(G { v: 2.0 }, G { v: 3.0 }) { 1000.0 } else { 2000.0 })";
    BoundDispatchDesign::assert_in_every_position(&items, expression, 2222.0);
}

/// An impl written for the tuple type `(f64, f64)` is matched as one for any other type (§3.7.8, §3.8.7): its method on a tuple
/// receiver, the bound `T: Sum2` a tuple meets through it, and an operator whose right operand is that tuple (an operator's trait
/// is the library's, so its impl for a tuple of the library's types is written for a type of the project, §3.7.7). In a param
/// value, an analog body and a digital body, the items written before and after the modules.
#[test]
fn an_impl_on_a_tuple_type_runs() {
    let items = "trait Sum2 { fn sum2(self) -> f64; }\nimpl Sum2 for (f64, f64) { fn sum2(self) -> f64 { self.0 + 10.0 * self.1 } }\n\
                 fn total<T: Sum2>(t: T) -> f64 { t.sum2() }\nstruct K { k: f64 }\n\
                 impl Mul<(f64, f64), f64> for K { fn mul(self, o: (f64, f64)) -> f64 { self.k * o.sum2() } }";
    BoundDispatchDesign::assert_in_every_position(items, "(1.5, 2.0).sum2() + 100.0 * total((3.0, 4.0)) + 1000.0 * (K { k: 2.0 } * (1.0, 0.5))", 21.5 + 4300.0 + 12000.0);
}

/// A bound on a trait of H.8 keeps the arguments written on it, which pick the impl as for any trait (§3.8.7): `T: PartialEq<f64>`
/// meets `M`'s `impl PartialEq<f64>`, `T: PartialEq<T, u8>` meets `impl PartialEq<M, u8>` whose `==` gives a `u8`, and
/// `T: LogicalOr<T, T>` meets `bool`'s, each through the operator and through the method. In a param value, an analog body and a
/// digital body, the items written before and after the modules.
#[test]
fn a_library_bound_with_arguments_picks_its_impl() {
    let items = "struct M { v: f64 }\n\
                 impl PartialEq<f64> for M { fn eq(self, o: f64) -> bool { self.v == o } fn ne(self, o: f64) -> bool { self.v != o } }\n\
                 impl PartialEq<M, u8> for M { fn eq(self, o: M) -> u8 { if self.v == o.v { 7 } else { 3 } } fn ne(self, o: M) -> u8 { 0 } }\n\
                 fn is<T: PartialEq<f64>>(a: T, b: f64) -> f64 { (if a == b { 1.0 } else { 0.0 }) + (if a.eq(b + 1.0) { 10.0 } else { 0.0 }) }\n\
                 fn count<T: PartialEq<T, u8>>(a: T, b: T, c: T) -> f64 { ((a == b) as f64) * 100.0 + (a.eq(c) as f64) * 1000.0 }\n\
                 fn either<T: LogicalOr<T, T>>(a: T, b: T) -> T { a || b }\n\
                 fn either_called<T: LogicalOr<T, T>>(a: T, b: T) -> T { a.logical_or(|| b) }";
    let expression = "is(M { v: 2.0 }, 2.0) + count(M { v: 1.0 }, M { v: 1.0 }, M { v: 5.0 }) + (if either(false, true) { 10000.0 } else { 0.0 }) + (if either_called(false, false) { 0.0 } else { 100000.0 })";
    BoundDispatchDesign::assert_in_every_position(items, expression, 1.0 + 700.0 + 3000.0 + 10000.0 + 100000.0);
}

/// Every comparison reads a value by its type (IEEE 754 for a float, §1.5): `contains` over `[f32]` and `[f64]` finds `-0.0` beside
/// `0.0` and never a NaN, a float literal pattern `0.0` matches `-0.0` for `f32` and `f64`, and `contains` and `is_empty` of an `f32`
/// range order their bounds as numbers (`0.0 <= -0.0`, `-0.0 < 0.0` false), in a param, an analog body and a digital body.
#[test]
fn every_comparison_reads_a_value_by_its_type() {
    let decide = |condition: &str, weight: &str| format!("(if {condition} {{ {weight} }} else {{ 0.0 }})");
    let found = [
        decide("[0.0f32, 1.0f32].contains(-0.0f32)", "1.0"), decide("[f32::NAN, 1.0f32].contains(f32::NAN)", "10.0"),
        decide("[0.0, 1.0].contains(-0.0)", "100.0"), decide("[f64::NAN, 1.0].contains(f64::NAN)", "1000.0"),
    ].join(" + ");
    BoundDispatchDesign::assert_in_every_position("", &found, 101.0);
    let patterns = "fn narrow(x: f32) -> f64 { match x { 0.0 => 1.0, _ => 0.0 } }\nfn wide(x: f64) -> f64 { match x { 0.0 => 10.0, _ => 0.0 } }";
    BoundDispatchDesign::assert_in_every_position(patterns, "narrow(-0.0f32) + wide(-0.0) + narrow(1.0f32) + wide(f64::NAN)", 11.0);
    let ranges = [
        decide("(0.0f32..1.0f32).contains(-0.0f32)", "1.0"), decide("(0.0f32..=1.0f32).contains(1.0f32)", "10.0"), decide("(0.0f32..1.0f32).contains(f32::NAN)", "100.0"),
        decide("(-0.0f32..0.0f32).is_empty()", "1000.0"), decide("(-0.0f32..=0.0f32).is_empty()", "10000.0"), decide("(1.0f32..0.5f32).is_empty()", "100000.0"),
        decide("(0.5f32..1.0f32).is_empty()", "1000000.0"),
    ].join(" + ");
    BoundDispatchDesign::assert_in_every_position("", &ranges, 101_011.0);
}

/// `contains` is the element's `==` applied element by element (H.5 rule 3), so it runs the element's impl: a written `impl PartialEq`
/// that reads `x` only finds `V { x: 2.0, tag: 9 }` among elements whose tag differs, a derived one compares every field, and a derive
/// over a part with a written impl compares that part through it, directly and through a `T: PartialEq` bound, in a param, an analog body
/// and a digital body, the items written before and after the modules.
#[test]
fn contains_compares_through_the_element_impl() {
    let items = "#[derive(Repr)] struct V { x: f64, tag: u8 }\nimpl PartialEq for V { fn eq(self, o: V) -> bool { self.x == o.x } fn ne(self, o: V) -> bool { self.x != o.x } }\n\
                 #[derive(Repr, PartialEq)] struct D { x: f64, tag: u8 }\n#[derive(Repr, PartialEq)] struct W { v: V }\nfn has<T: PartialEq>(xs: [T; 2], x: T) -> bool { xs.contains(x) }";
    let decide = |condition: &str, weight: &str| format!("(if {condition} {{ {weight} }} else {{ 0.0 }})");
    let found = [
        decide("[V { x: 1.0, tag: 1 }, V { x: 2.0, tag: 1 }].contains(V { x: 2.0, tag: 9 })", "1.0"), decide("[D { x: 1.0, tag: 1 }].contains(D { x: 1.0, tag: 9 })", "10.0"),
        decide("[D { x: 1.0, tag: 1 }].contains(D { x: 1.0, tag: 1 })", "100.0"), decide("[W { v: V { x: 1.0, tag: 1 } }].contains(W { v: V { x: 1.0, tag: 9 } })", "1000.0"),
        decide("has([V { x: 1.0, tag: 1 }, V { x: 2.0, tag: 1 }], V { x: 3.0, tag: 1 })", "10000.0"), decide("has([W { v: V { x: 1.0, tag: 1 } }, W { v: V { x: 3.0, tag: 1 } }], W { v: V { x: 3.0, tag: 2 } })", "100000.0"),
        decide("has([D { x: 1.0, tag: 1 }, D { x: 2.0, tag: 1 }], D { x: 2.0, tag: 2 })", "1000000.0"),
    ].join(" + ");
    BoundDispatchDesign::assert_in_every_position(items, &found, 101_101.0);
}

/// An `Option` reaches a function through `T: PartialEq` and through a bare `T`, compared by the payload's written `impl PartialEq`
/// (`V` compares `x` only); a `str` reaches one through `T: PartialOrd` and `T: PartialEq`, compared by code point (H.8 rules 2
/// and 3); and a written `impl Neg<f64>` and `impl Not` run where `-` and `!` are written, in a param value, an analog body and a
/// digital body; the `str` forms in an analog body and a digital body.
#[test]
fn an_option_and_a_str_through_a_bound_and_a_unary_impl_run() {
    let items = "#[derive(Repr)] struct V { x: f64, tag: u8 }\nimpl PartialEq for V { fn eq(self, o: V) -> bool { self.x == o.x } fn ne(self, o: V) -> bool { self.x != o.x } }\n\
                 fn same<T: PartialEq>(a: T, b: T) -> bool { a == b }\nfn less<T: PartialOrd>(a: T, b: T) -> bool { a < b }\nfn keep<T>(a: T) -> T { a }\n\
                 struct G<T> { v: T }\nimpl Neg<f64> for G<f32> { fn neg(self) -> f64 { -(self.v as f64) } }\nimpl Neg<f64> for G<f64> { fn neg(self) -> f64 { -self.v } }\n\
                 #[derive(Repr, PartialEq)] struct Flag { lit: bool }\nimpl Not for Flag { fn not(self) -> Flag { Flag { lit: !self.lit } } }";
    let decide = |condition: &str, weight: &str| format!("(if {condition} {{ {weight} }} else {{ 0.0 }})");
    let options = [
        decide("same(Some(1u8), Some(1u8))", "1.0"), decide("less(None, Some(2u8))", "10.0"), decide("same(Some(1u8), None)", "100.0"),
        decide("same(Some(V { x: 1.0, tag: 1 }), Some(V { x: 1.0, tag: 2 }))", "1000.0"), decide("(Some(V { x: 1.0, tag: 1 }) == None)", "100000.0"),
        "match keep(Some(2.5)) { Some(v) => v * 10000.0, None => -1.0 }".to_string(),
    ].join(" + ");
    BoundDispatchDesign::assert_in_every_position(items, &options, 26_011.0);
    // -(0.1f32 as f64) - 0.1 * 1000 + 1000, each operator the impl of its operand
    BoundDispatchDesign::assert_in_every_position(items, &format!("-(G {{ v: 0.1f32 }}) + -(G {{ v: 0.1f64 }}) * 1000.0 + {}", decide("(!Flag { lit: false }).lit", "1000.0")), 899.899_999_998_509_9);
    let texts = [decide("less(\"ab\", \"b\")", "1.0"), decide("less(\"b\", \"ab\")", "10.0"), decide("same(\"a\", \"a\")", "100.0"), decide("same(\"a\", \"b\")", "1000.0")].join(" + ");
    BoundDispatchDesign::assert_in_the_bodies(items, &texts, 101.0);
}

/// `<` orders an `Option` through `T: PartialOrd` as its derive does (`None` below every `Some`, two `Some`s by their payloads) and
/// a derived struct with an `Option` field field by field, in a param value, an analog body and a digital body.
#[test]
fn an_option_orders_through_a_bound_and_as_a_field() {
    let items = "fn less<T: PartialOrd>(a: T, b: T) -> bool { a < b }\n#[derive(Repr, PartialEq, PartialOrd)] struct K { v: f64?, w: u8 }";
    let decide = |condition: &str, weight: &str| format!("(if {condition} {{ {weight} }} else {{ 0.0 }})");
    let ordered = [
        decide("less(Some(1.5), Some(2.5))", "1.0"), decide("less(None, Some(-1.0))", "10.0"), decide("less(Some(-1.0), None)", "100.0"),
        decide("less(K { v: Some(1.0), w: 9 }, K { v: Some(1.0), w: 10 })", "1000.0"), decide("less(K { v: None, w: 9 }, K { v: Some(-5.0), w: 0 })", "10000.0"),
        decide("(K { v: Some(2.0), w: 0 } > K { v: Some(1.0), w: 5 })", "100000.0"),
    ].join(" + ");
    BoundDispatchDesign::assert_in_every_position(items, &ordered, 111_011.0);
}

/// `()` has every derivable trait (H.8 rule 7): `==` over two units through `T: PartialEq` is `true` and `!=` is `false`, in a
/// param value, an analog body and a digital body.
#[test]
fn the_unit_through_a_bound_runs() {
    let items = "fn same<T: PartialEq>(a: T, b: T) -> bool { a == b }\nfn differ<T: PartialEq>(a: T, b: T) -> bool { a != b }";
    BoundDispatchDesign::assert_in_every_position(items, "(if same((), ()) { 1.0 } else { 0.0 }) + (if differ((), ()) { 10.0 } else { 0.0 })", 1.0);
}

/// A derived `PartialEq` over a part whose type writes its own `impl PartialEq` and has no `Repr` holds (H.8 rule 6) and compares
/// that part through the written impl (rule 2: `P` compares `x` only), directly and through `T: PartialEq`, in a param value, an
/// analog body and a digital body.
#[test]
fn a_derive_over_a_part_with_a_written_impl_and_no_repr_runs() {
    let items = "struct P { x: f64, note: u8 }\nimpl PartialEq for P { fn eq(self, o: P) -> bool { self.x == o.x } fn ne(self, o: P) -> bool { self.x != o.x } }\n\
                 #[derive(PartialEq)] struct Q { p: P, n: u8 }\nfn same<T: PartialEq>(a: T, b: T) -> bool { a == b }\nfn differ<T: PartialEq>(a: T, b: T) -> bool { a != b }";
    let decide = |condition: &str, weight: &str| format!("(if {condition} {{ {weight} }} else {{ 0.0 }})");
    let compared = [
        decide("(Q { p: P { x: 1.0, note: 1 }, n: 1 } == Q { p: P { x: 1.0, note: 2 }, n: 1 })", "1.0"),
        decide("(Q { p: P { x: 1.0, note: 1 }, n: 1 } != Q { p: P { x: 2.0, note: 1 }, n: 1 })", "10.0"),
        decide("same(Q { p: P { x: 1.0, note: 1 }, n: 1 }, Q { p: P { x: 1.0, note: 9 }, n: 1 })", "100.0"),
        decide("differ(Q { p: P { x: 1.0, note: 1 }, n: 1 }, Q { p: P { x: 1.0, note: 1 }, n: 2 })", "1000.0"),
        decide("same(Q { p: P { x: 1.0, note: 1 }, n: 1 }, Q { p: P { x: 3.0, note: 1 }, n: 1 })", "10000.0"),
    ].join(" + ");
    BoundDispatchDesign::assert_in_every_position(items, &compared, 1111.0);
}

/// A trait function the evaluator reaches by a path runs the impl the type's choice gives, a derive's included: `W::decode` of
/// `encode`'s levels gives `w` back, compared with `==`, in a param value, an analog body and a digital body (§2 rules 8 and 9).
#[test]
fn a_trait_function_runs_its_impl_in_a_param_value() {
    let items = "#[derive(Repr, PartialEq)] struct W { a: u8, b: bool }\nfn round(w: W) -> bool { W::decode(w.encode()).unwrap() == w }";
    let expression = "(if round(W { a: 3, b: true }) { 1.0 } else { 0.0 }) + (if (W::decode(W { a: 200, b: false }.encode()).unwrap() == W { a: 200, b: false }) { 10.0 } else { 0.0 })";
    BoundDispatchDesign::assert_in_every_position(items, expression, 11.0);
}

/// An argument that holds a function value (`Y { g: |a| a, k: .. }`) has no constant, but its other parts still run: a panic of
/// one (`10u8 / z()` with `z` giving 0) fails the design in every position (§1 rule 11): `E0104` in a param value, `E0105` in an
/// analog body and in a digital body, in both orders of the items, never the value of the call (3).
#[test]
fn a_panic_beside_a_function_value_in_an_argument_fails_in_every_position() {
    let items = "struct Y<T> { g: T, k: u8 }\nimpl<T> Y<T> { fn put(self, x: f64) -> f64 { x } }\nfn z() -> u8 { 0 }";
    BoundDispatchDesign::assert_panics_in_every_position(items, "(Y { g: |a: f64| a, k: 10u8 / z() }).put(3.0)", "division by zero");
}

/// An index out of range into an array of closures, in an argument that holds a function value (`Y { g: [c, c][z() + 5], .. }`),
/// is a panic of that argument's run (§1.5.25): `E0104` in a param value, `E0105` in an analog body and in a digital body, in
/// both orders of the items, never a name with no value (`E0321`) nor the value of the call.
#[test]
fn an_index_out_of_range_into_function_values_in_an_argument_fails_in_every_position() {
    let items = "struct Y<T> { g: T, k: u8 }\nimpl<T> Y<T> { fn put(self, x: f64) -> f64 { x } }\nfn z() -> usize { 0 }\n\
                 fn f() -> f64 { let c = |a: f64| a; (Y { g: [c, c][z() + 5], k: 1u8 }).put(3.0) }";
    BoundDispatchDesign::assert_panics_in_every_position(items, "f()", "out of range");
}

/// An argument that holds a function value runs each of its parts once (§1 rule 11): the block that counts in `c` runs once per
/// call whether it is a field beside the closure, the block around the whole argument or a part of a tuple before the closure,
/// so `r + 100 c` is 103, and four calls in a `for` count 4, never 8, in a param value, an analog body and a digital body, in
/// both orders of the items.
#[test]
fn a_function_holding_argument_runs_each_of_its_parts_once() {
    let items = "struct Y<T> { g: T, k: u8 }\nimpl<T> Y<T> { fn put(self, x: f64) -> f64 { x } }\nfn bare<T>(y: Y<T>, x: f64) -> f64 { x }\nfn pair<T>(t: (u8, T), x: f64) -> f64 { x }\n\
                 fn field() -> f64 { let c = 0.0; let r = (Y { k: { c = c + 1.0; 1u8 }, g: |a: f64| a }).put(3.0); r + c * 100.0 }\n\
                 fn whole() -> f64 { let c = 0.0; let r = bare({ c = c + 1.0; Y { k: 1u8, g: |a: f64| a } }, 3.0); r + c * 100.0 }\n\
                 fn first() -> f64 { let c = 0.0; let r = pair(({ c = c + 1.0; 1u8 }, |a: f64| a), 3.0); r + c * 100.0 }\n\
                 fn looped() -> f64 { let c = 0.0; for i in 0..4 { let r = (Y { k: { c = c + 1.0; 1u8 }, g: |a: f64| a }).put(3.0); } c }";
    BoundDispatchDesign::assert_in_every_position(items, "field() + whole() * 1000.0", 103_103.0);
    BoundDispatchDesign::assert_in_every_position(items, "first()", 103.0);
    BoundDispatchDesign::assert_in_every_position(items, "looped()", 4.0);
}

/// A function value assigned inside an argument that holds a closure is the one a later call runs (§1.5.12): `g = h2` in a field
/// of the argument, `q = h2` in a block of it, and `q = h2` in a function the argument calls, so each call gives `h2(1) = 2` and
/// `r + 100 c` is 203, in a param value, an analog body and a digital body, in both orders of the items, never `h1`'s 103.
#[test]
fn a_function_value_assigned_in_an_argument_is_the_one_called() {
    let items = "struct Y<T> { g: T, k: u8 }\nfn put<T>(y: Y<T>, x: f64) -> f64 { x }\nfn h1(a: f64) -> f64 { a }\nfn h2(a: f64) -> f64 { a * 2.0 }\n\
                 fn sel() -> f64 { let q = h1; q = h2; q(1.0) }\n\
                 fn stored() -> f64 { let g = h1; let r = put(Y { k: { g = h2; 1u8 }, g: |a: f64| a }, 3.0); r + g(1.0) * 100.0 }\n\
                 fn local() -> f64 { let c = 0.0; let r = put(Y { k: { let q = h1; q = h2; c = q(1.0); 1u8 }, g: |a: f64| a }, 3.0); r + c * 100.0 }\n\
                 fn called() -> f64 { let c = 0.0; let r = put(Y { g: |a: f64| a, k: { c = sel(); 1u8 } }, 3.0); r + c * 100.0 }";
    BoundDispatchDesign::assert_in_every_position(items, "stored() + local() * 1000.0", 203_203.0);
    BoundDispatchDesign::assert_in_every_position(items, "called()", 203.0);
}

/// A function value read from a part, chosen by an `if`, or passed on, runs in a param value as it does in a body (§3 rule 3):
/// a closure read from a struct field and called (`(s.f)(2.0)`, 10, so 1003), a `fn` chosen by `if` (`h2`, 203), a `fn` read from
/// a tuple (`(t.0)(t.1)`, 8, so 803), an argument that holds a closure passed on to another function (3), and a generic
/// parameter that holds a closure put in a tuple (103), in a param value, an analog body and a digital body, both item orders.
#[test]
fn a_function_value_read_from_a_part_or_passed_on_runs_in_every_position() {
    let items = "struct Y<T> { g: T, k: u8 }\nstruct S<F> { f: F }\nfn put<T>(y: Y<T>, x: f64) -> f64 { x }\nfn put2<T>(y: Y<T>, x: f64) -> f64 { put(y, x) }\n\
                 fn h1(a: f64) -> f64 { a }\nfn h2(a: f64) -> f64 { a * 2.0 }\nfn pass<U>(u: U, x: f64) -> f64 { x }\n\
                 fn twice<T>(t: T) -> f64 { let c = 0.0; let r = pass((t, { c = c + 1.0; 1u8 }), 3.0); r + c * 100.0 }\n\
                 fn field() -> f64 { let c = 0.0; let r = put(Y { g: |a: f64| a, k: { let s = S { f: |a: f64| a * 5.0 }; c = (s.f)(2.0); 1u8 } }, 3.0); r + c * 100.0 }\n\
                 fn chosen() -> f64 { let c = 0.0; let r = put(Y { k: { let q = if c < 1.0 { h2 } else { h1 }; c = q(1.0); 1u8 }, g: |a: f64| a }, 3.0); r + c * 100.0 }\n\
                 fn paired() -> f64 { let c = 0.0; let r = put(Y { k: { let t = (h2, 4.0); c = (t.0)(t.1); 1u8 }, g: |a: f64| a }, 3.0); r + c * 100.0 }";
    BoundDispatchDesign::assert_in_every_position(items, "field() + chosen() * 10000.0", 2_031_003.0);
    BoundDispatchDesign::assert_in_every_position(items, "paired() + put2(Y { g: |a: f64| a, k: 1u8 }, 3.0) * 1000.0", 3803.0);
    BoundDispatchDesign::assert_in_every_position(items, "twice(|a: f64| a)", 103.0);
}

/// `Top` declares the resolved `n`, which only its child `Flag` drives (with `true`); `Top` reads it. The `impl Resolve` is chosen
/// by the drive's type (§5.2.15): `Resolve<bool, u8>`, which gives 1, never `Resolve<i8, u8>` (2) whichever is written first, so the
/// reaction of `Top` emits 1 in both orders of the `impl`s and of the items.
#[test]
fn a_net_read_where_it_is_declared_resolves_by_its_drivers_type() {
    let flag = "impl Resolve<bool, u8> for Counted { fn resolve<const N: usize>(d: [bool; N]) -> u8 { 1 } }\n";
    let signed = "impl Resolve<i8, u8> for Counted { fn resolve<const N: usize>(d: [i8; N]) -> u8 { 2 } }\n";
    let modules = "module Flag(c: Counted) { c = true; }\nmodule Top() { signal n: Counted; let f = Flag(n); }\ndigital for Top { on at(1u) { emit(\"r\", g: n as f64); } }\n";
    for (first, second) in [(flag, signed), (signed, flag)] {
        let items = format!("nature Counted; impl Discrete<u8> for Counted {{}}\n{first}{second}");
        for design in [format!("{items}{modules}"), format!("{modules}{items}")] {
            assert_eq!(BoundDispatchDesign::emitted(&design), [("g".to_string(), 1.0)], "{design}");
        }
    }
}

/// An empty array literal waits for its type, as `None` does, and takes it from the other operand of `==` (§1.4.4): `[] == a` and
/// `a == []` with `a: [T; 0]` through `T: PartialEq` both hold, so the row is 1, in a param value, an analog body and a digital
/// body, in both orders of the items; never `E0181` "an empty array has no element type".
#[test]
fn an_empty_array_takes_its_type_from_the_other_operand() {
    let items = "fn left<T: PartialEq>(a: [T; 0]) -> bool { [] == a }\nfn right<T: PartialEq>(a: [T; 0]) -> bool { a == [] }\n\
                 fn both() -> f64 { let e: [f64; 0] = []; if left(e) && right(e) { 1.0 } else { 2.0 } }";
    BoundDispatchDesign::assert_in_every_position(items, "both()", 1.0);
}

/// A method with `self` that `impl G<f32>` (32) and `impl G<f64>` (64) both write, called by a path through its owner, runs the
/// `impl` the owner's arguments choose by the lookup of §3.7.8, never the first written: `G::<f32>::k(G { v: 1.0f32 }) + 100
/// G::<f64>::k(G { v: 1.0 })` is 6432; with no arguments written the receiver's type chooses, as by the dot, so `G::k(G { v:
/// 1.0f32 }) + 100 G::k(G { v: 1.0f64 })` is 6432 too. In a param value, an analog body and a digital body, both orders of the
/// `impl`s and of the items.
#[test]
fn a_method_called_by_path_through_an_owner_with_arguments_runs_its_impl() {
    let single = "impl G<f32> { fn k(self) -> f64 { 32.0 } }\n";
    let double = "impl G<f64> { fn k(self) -> f64 { 64.0 } }\n";
    for (first, second) in [(single, double), (double, single)] {
        let items = format!("struct G<T> {{ v: T }}\n{first}{second}");
        BoundDispatchDesign::assert_in_every_position(&items, "G::<f32>::k(G { v: 1.0f32 }) + 100.0 * G::<f64>::k(G { v: 1.0 })", 6432.0);
        BoundDispatchDesign::assert_in_every_position(&items, "G::k(G { v: 1.0f32 }) + 100.0 * G::k(G { v: 1.0f64 })", 6432.0);
    }
}

/// A function type has no `PartialEq` (§1.2.10, H.10): `h1 == h2`, a tuple holding one on each side and a struct holding one on
/// each side are each `E0180` alone, from the check, in a param value, an analog body and a digital body, in both orders of the
/// items, never `P0001`.
#[test]
fn comparing_two_function_values_is_e0180() {
    let items = "struct S<F> { g: F }\nfn h1(a: f64) -> f64 { a }\nfn h2(a: f64) -> f64 { a * 2.0 }";
    for comparison in ["h1 == h2", "(h1, 1.0) == (h2, 1.0)", "S { g: h1 } == S { g: h1 }"] {
        let expression = format!("if ({comparison}) {{ 1.0 }} else {{ 2.0 }}");
        BoundDispatchDesign::assert_refused_in_every_position(items, &expression, "E0180");
    }
}

/// A value of a type parameter bounded by `Fn` is called as the bound says, whether it is a field (§3.8.1, §1.5.14): `(w.g)(x)`
/// with `w: W<F>` and `F: Fn(f64) -> f64` is 6 for `W { g: |a| a * 3.0 }` and 2, in a param value, an analog body and a digital
/// body, in both orders of the items.
#[test]
fn a_field_bounded_by_fn_is_called() {
    let items = "struct W<F> { g: F }\nfn ap<F: Fn(f64) -> f64>(w: W<F>, x: f64) -> f64 { (w.g)(x) }";
    BoundDispatchDesign::assert_in_every_position(items, "ap(W { g: |a: f64| a * 3.0 }, 2.0)", 6.0);
}

/// A negative shift amount panics in every position (§1.5.20): `E0104` in a param value, `E0105` in an analog body
/// and in a digital body, in both orders of the items, each message naming the shift as the run's does.
#[test]
fn a_negative_shift_panics_in_every_position() {
    let items = "fn ng(x: i8) -> i8 { -x }";
    BoundDispatchDesign::assert_panics_in_every_position(items, "(1u8 << ng(1)) as f64", "a shift by a negative amount: `<<` by Int<8> -1");
}

/// A row of H.5 to H.7 that takes a function takes any value of a function type (§22.10): a local that holds one, a field read,
/// an `if` that chooses one, a tuple part. Each gives what the closure written in place gives: `map` over `[1, 2]` with `h2`
/// (`a * 2`) is `[2, 4]`, with `s.f` (`a + 10`) `[11, 12]`, with `h1` (`a + 1`) chosen by the `if` `[2, 3]`, and the `fold` with
/// `t.0` (`acc + a * a`) is 5: `6 + 23 * 10 + 5 * 100 + 5 * 1000` is 5736, in a param value, an analog body and a reaction, both
/// orders of the items.
#[test]
fn a_sequence_row_takes_any_function_value() {
    let items = "fn h1(a: f64) -> f64 { a + 1.0 }\nfn h2(a: f64) -> f64 { a * 2.0 }\nstruct S { f: fn(f64) -> f64 }\n\
                 fn rows(c: bool) -> f64 {\n    let q = h2;\n    let s = S { f: |a: f64| a + 10.0 };\n    let t = (|acc: f64, a: f64| acc + a * a, 1.0);\n    let xs = [1.0, 2.0];\n\
                 \x20   xs.iter().map(q).sum() + xs.iter().map(s.f).sum() * 10.0 + xs.iter().map(if c { h1 } else { h2 }).sum() * 100.0 + xs.iter().fold(0.0, (t.0)) * 1000.0\n}";
    BoundDispatchDesign::assert_in_every_position(items, "rows(true)", 5736.0);
}

/// A `const` that holds a function value is called as the function it holds (§3.9, §1.2.10): `G(3.0) + K(2.0) * 10.0` with
/// `const G: fn(f64) -> f64 = h2` (`a * 2`) and `const K: fn(f64) -> f64 = |a: f64| a * 5.0` is 106, in a param value, an analog
/// body and a reaction, both orders of the items.
#[test]
fn a_constant_of_a_function_type_is_called() {
    let items = "fn h2(a: f64) -> f64 { a * 2.0 }\nconst G: fn(f64) -> f64 = h2;\nconst K: fn(f64) -> f64 = |a: f64| a * 5.0;";
    BoundDispatchDesign::assert_in_every_position(items, "G(3.0) + K(2.0) * 10.0", 106.0);
}

/// `include_str(PATH)` with `const PATH: str = "data.txt"` reads the file beside the source (§20 rule 1): its path is any
/// expression of stage `const` the evaluator reads as a text, here a `const`, and a `const` whose `include_str` path is a `const`
/// reads it too. The file holds `on`, so a comparison with `"on"` gives 3 and one with `"of"` gives 1, in a param value, an analog
/// body and a digital body, in both orders of the items.
#[test]
fn a_const_path_is_read_by_include_str() {
    let path = "const PATH: str = \"data.txt\";";
    BoundDispatchDesign::assert_in_every_position(path, "if include_str(PATH) == \"on\" { 3.0 } else { 1.0 }", 3.0);
    BoundDispatchDesign::assert_in_every_position(path, "if include_str(PATH) == \"of\" { 3.0 } else { 1.0 }", 1.0);
    BoundDispatchDesign::assert_in_every_position(&format!("{path}\nconst TEXT: str = include_str(PATH);"), "if TEXT == \"on\" { 3.0 } else { 1.0 }", 3.0);
}

/// `include_str("data.txt")` outside a `const` reads the file beside the source wherever the call stands (§20 rule 1): in a
/// param default, through a module-body `let`, in an analog body and in a digital body. The file holds `on`, so a comparison
/// with `"on"` gives 3 and one with `"of"` gives 1.
#[test]
fn a_literal_include_str_reads_the_file_anywhere() {
    let reading = |text: &str| format!("if include_str(\"data.txt\") == \"{text}\" {{ 3.0 }} else {{ 1.0 }}");
    BoundDispatchDesign::assert_in_the_bodies("", &reading("on"), 3.0);
    BoundDispatchDesign::assert_in_the_bodies("", &reading("of"), 1.0);
    let defaults = format!(
        "pub module Matched(p: Electrical, n: Electrical) {{ dc: f64 = {}; }}\nanalog for Matched {{ v(p, n) +> dc; }}\n\
         pub module Unmatched(p: Electrical, n: Electrical) {{ dc: f64 = {}; }}\nanalog for Unmatched {{ v(p, n) +> dc; }}\n\
         module Top() {{\n    signal a: Electrical;\n    signal b: Electrical;\n    let v1 = Matched(a, gnd);\n    let v2 = Unmatched(b, gnd);\n}}\n",
        reading("on"),
        reading("of")
    );
    BoundDispatchDesign::assert_values(&defaults, 3.0, 1.0);
    let body_let = "pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\n\
         module Top() {\n    signal a: Electrical;\n    signal b: Electrical;\n    let t = include_str(\"data.txt\");\n\
         let v1 = Vsource(a, gnd) { dc: if t == \"on\" { 3.0 } else { 1.0 } };\n    let v2 = Vsource(b, gnd) { dc: if t == \"of\" { 3.0 } else { 1.0 } };\n}\n";
    BoundDispatchDesign::assert_values(body_let, 3.0, 1.0);
}

/// A `str` is evaluated as any value is (§1.2.9): the result of a call of a function that returns one, an `if` that chooses one, a
/// `const` initialized by such a call and an `include_str` path a call returns are read as texts. `parse_hex` of `"0a"` is 10 and
/// of `"01"` is 1, and the file holds `on`, in a param value, an analog body and a digital body, in both orders of the items.
#[test]
fn a_str_returned_by_a_function_is_read() {
    let items = "fn later(x: f64) -> str { if x > 0.0 { \"0a\" } else { \"01\" } }\nfn word() -> str { later(1.0) }\n\
                 fn path() -> str { \"data.txt\" }\nconst WORD: str = word();\n\
                 fn hex(s: str) -> f64 { let a: [u8; 1] = parse_hex(s); a[0] as f64 }";
    for (expression, wanted) in [
        ("hex(later(1.0))", 10.0),
        ("hex(later(-1.0))", 1.0),
        ("{ let a: [u8; 1] = parse_hex(later(1.0)); a[0] as f64 }", 10.0),
        ("{ let a: [u8; 1] = parse_hex(WORD); a[0] as f64 }", 10.0),
        ("{ let w = word(); let a: [u8; 1] = parse_hex(w); a[0] as f64 }", 10.0),
        ("if word() == \"0a\" { 3.0 } else { 1.0 }", 3.0),
        ("if WORD == \"01\" { 3.0 } else { 1.0 }", 1.0),
        ("if include_str(path()) == \"on\" { 3.0 } else { 1.0 }", 3.0),
    ] {
        BoundDispatchDesign::assert_in_every_position(items, expression, wanted);
    }
}

/// A `str` local bound to a literal and assigned afterwards holds the last text written to it.
#[test]
fn a_str_local_that_is_assigned_holds_the_last_text() {
    let expression = "{ let s = \"z\"; if 2.0 > 1.0 { s = \"y\"; } if s == \"y\" { 3.0 } else { 1.0 } }";
    BoundDispatchDesign::assert_in_every_position("", expression, 3.0);
}

/// A closure takes and gives a `str` as it does any value.
#[test]
fn a_closure_takes_and_gives_a_str() {
    let expression = "{ let f = |s: str| s; if f(\"a\") == \"a\" { 3.0 } else { 1.0 } }";
    BoundDispatchDesign::assert_in_every_position("", expression, 3.0);
}

/// `parse_table` and `parse_hex` take a text of stage `const`, so a call stands wherever an expression does and is the array it
/// reads (§22.6.4 rule 1): the row `1 2` gives 1 + 10 * 2 = 21 and the words `0a 0b` give 10 + 100 * 11 = 1110, in a param value,
/// an analog body and a digital body, in both orders of the items.
#[test]
fn a_parsed_array_is_read_wherever_its_call_stands() {
    BoundDispatchDesign::assert_in_every_position("", "{ let t: [(f64, f64); 1] = parse_table(\"1 2\\n\"); t[0].0 + 10.0 * t[0].1 }", 21.0);
    BoundDispatchDesign::assert_in_every_position("", "{ let h: [u8; 2] = parse_hex(\"0a 0b\"); h[0] as f64 + 100.0 * h[1] as f64 }", 1110.0);
}

/// C107: a chain of 2 000 environments passes the call depth of Appendix C.2: `E0104` in a param value and
/// `E0105` in an analog body and in a digital body, the message naming the depth.
#[test]
fn a_call_chain_through_environments_past_the_call_depth_panics() {
    let items = "fn chain(n: u16) -> u16 { let g = |x: u16| x; let i = 0u16; while i < n { g = |x: u16| g(x) + 1u16; i += 1u16; } g(0u16) }";
    BoundDispatchDesign::assert_panics_in_every_position(items, "chain(2000u16) as f64", "deeper than");
}

/// A function value a variant holds in a `let` of a module-body block builds nothing until it is called: the block that only
/// holds it is 1, and the one that calls it gives what the function gives, 7.
#[test]
fn a_function_value_held_by_a_variant_in_a_module_body_let_elaborates() {
    let design = "fn early() -> f64 { 7.0 }\n\
        pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 0.0; }\nanalog for Vsource { v(p, n) +> dc; }\n\
        module Top() {\n    signal a: Electrical;\n    signal b: Electrical;\n\
        let held = { let o = Some(early); 1.0 };\n\
        let called = { let o = Some(early); if let Some(g) = o { g() } else { 0.0 } };\n\
        let v1 = Vsource(a, gnd) { dc: held };\n    let v2 = Vsource(b, gnd) { dc: called };\n}\n";
    BoundDispatchDesign::assert_values(design, 1.0, 7.0);
}

/// The functions of the tests of a record written through a bound or a closure: `S` writes its argument times 2 through the trait
/// `Noted` and in the method `fall`, `down` recurs through the bound alone, `echo`, `passed` and `copied` write in a closure.
const WRITERS: &str = "trait Noted { fn noted(self, x: f64) -> f64; }\n#[derive(Repr)] struct S { a: f64 }\n\
    impl Noted for S { fn noted(self, x: f64) -> f64 { note(x * self.a) } }\n\
    impl S { fn fall(self, n: f64) -> f64 { let held = note(n * self.a); if n == 0.0 { held } else { self.fall(n - 1.0) + 1.0 } } }\n\
    fn down<T: Noted>(t: T, n: f64) -> f64 { let held = t.noted(n); if n == 0.0 { held } else { down(t, n - 1.0) + 1.0 } }\n\
    fn tell<T: Noted>(t: T, x: f64) { t.noted(x); }\nfn times<const N: usize>(x: f64) { emit(\"note\", x: x * N as f64); }\n\
    fn apply<F: Fn(f64) -> f64>(f: F, x: f64) -> f64 { f(x) }\n\
    fn echo(n: f64) -> f64 { let write = |x: f64| note(x) * 2.0; let given = write(n); if n == 0.0 { given } else { given + echo(n - 1.0) } }\n\
    fn passed(n: f64) -> f64 { let given = apply(|x: f64| note(x) * 2.0, n); if n == 0.0 { given } else { given + passed(n - 1.0) } }\n\
    fn copied(n: f64) -> f64 { let k = 1.0; let write = |x: f64| note(x * k); k = 100.0; let given = write(n); if n == 0.0 { given } else { given + copied(n - 1.0) } }";

/// The designs of a recursion through two functions that emits: `a` and `b` call each other, `note` writes the stream `note`, and an
/// `analog` body or a reaction calls `b(2.0)`.
struct EmittingRecursion;

impl EmittingRecursion {
    /// The source of `functions` (`a` and `b`), written before the modules or after them, with `call` contributed to `o`; `depth` is a
    /// param of the body, 2.
    fn design(functions: &str, call: &str, functions_first: bool) -> String {
        let modules = format!("pub module Body(o: Electrical) {{ depth: f64 = 2.0; }}\nanalog for Body {{ v(o) +> {call}; }}\nmodule Top() {{\n    signal o: Electrical;\n    let body = Body(o);\n}}\n");
        Self::with_modules(functions, &modules, functions_first)
    }

    /// The source of `functions` with a reaction of `Top` that runs `statements` once, at 1 us.
    fn reaction(functions: &str, statements: &str, functions_first: bool) -> String {
        Self::with_modules(functions, &format!("module Top() {{}}\ndigital for Top {{ on at(1u) {{ {statements} }} }}\n"), functions_first)
    }

    /// `note`, which writes the stream `note`, and `functions`, before `modules` or after them.
    fn with_modules(functions: &str, modules: &str, functions_first: bool) -> String {
        let items = format!("fn note(x: f64) -> f64 {{ emit(\"note\", x: x); x }}\n{functions}\n");
        if functions_first { format!("{items}{modules}") } else { format!("{modules}{items}") }
    }

    /// Asserts that `found` is `written`, the records of one evaluation in the order written, once for each evaluation: in
    /// `analog` every record of every evaluation is delivered (§19 rule 3).
    fn assert_every_evaluation_records(found: &[f64], written: &[f64], call: &str) {
        assert!(!found.is_empty() && found.chunks(written.len()).all(|evaluation| evaluation == written), "{call}: {found:?}");
    }

    /// The `x` of each record of the stream `note` that `analysis` of `source` (2 us of a transient) delivers, which names that stream.
    fn traced(source: &str, analysis: &str) -> Vec<f64> {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("recursion.msl");
        std::fs::write(&file, source).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some(analysis.into()), stop: (analysis == "transient").then_some(2e-6), streams: vec!["note".into()], ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        let mut kept = Kept::default();
        session.run(&mut kept).unwrap_or_else(|f| panic!("{f}"));
        let records = kept.0.clone();
        records
            .iter()
            .map(|record| match record.fields.as_slice() {
                [(name, RecordField::Real(x))] if name == "x" => *x,
                other => panic!("a record of `note` with the real field `x`, found {other:?}"),
            })
            .collect()
    }
}

#[test]
fn a_recursion_that_emits_is_a_residual_function() {
    // §3 rule 12 (T659): `emit` is no structure, so a recursion that emits is a residual function whatever decides its depth, a
    // constant, a param or a value of the run. `emit` in `analog` runs at every evaluation (§19 rule 3, §11 rule 20), so it records
    // exactly as often as `note(1.0)` written directly, each record 1, and once in a reaction. Under a `ddx` its value is the one the
    // recursion gives, d(b(2) * v)/dv = 1. One with no base case stops at the depth limit of the run, never by an abort of the process
    let ended = "fn a(n: f64) -> f64 { if n == 0.0 { note(1.0) } else { b(n - 1.0) } }\nfn b(n: f64) -> f64 { a(n) }";
    let endless = "fn a(n: f64) -> f64 { note(b(n - 1.0)) }\nfn b(n: f64) -> f64 { a(n) }";
    for functions_first in [true, false] {
        let analog = |call: &str| EmittingRecursion::traced(&EmittingRecursion::design(ended, call, functions_first), "op");
        let direct = analog("note(1.0)");
        assert!(!direct.is_empty() && direct.iter().all(|x| *x == 1.0), "{direct:?}");
        for call in ["b(2.0)", "b(depth)", "b(v(o) * 0.0 + 2.0)"] {
            assert_eq!(analog(call), direct, "`{call}`");
        }
        let differentiated = analog("note(ddx(b(2.0) * v(o), v(o)))");
        assert!(!differentiated.is_empty() && differentiated.iter().all(|x| *x == 1.0), "{differentiated:?}");
        let reaction = EmittingRecursion::reaction(ended, "let held = b(2.0);", functions_first);
        assert_eq!(EmittingRecursion::traced(&reaction, "transient"), [1.0]);

        BoundDispatchDesign::assert_run_fails_naming(&EmittingRecursion::design(endless, "b(2.0)", functions_first), "op", "deeper than");
        BoundDispatchDesign::assert_run_fails_naming(&EmittingRecursion::reaction(endless, "let held = b(2.0);", functions_first), "transient", "deeper than");
    }
}

/// A recursion delivers its records in the order it writes them (§19): `count(3)` writes 3, 2, 1 and 0 on its way down and gives 3, so
/// a reaction that then writes 10 + 3 records 13 after them. In `analog` each evaluation delivers all four, as a loop does (§19 rule 3).
#[test]
fn a_recursion_delivers_its_records_in_the_order_written() {
    let count = "fn count(n: f64) -> f64 { note(n); if n == 0.0 { 0.0 } else { count(n - 1.0) + 1.0 } }";
    for functions_first in [true, false] {
        let reaction = EmittingRecursion::reaction(count, "let held = count(3.0); emit(\"note\", x: 10.0 + held);", functions_first);
        assert_eq!(EmittingRecursion::traced(&reaction, "transient"), [3.0, 2.0, 1.0, 0.0, 13.0]);
        let analog = |call: &str| EmittingRecursion::traced(&EmittingRecursion::design(count, call, functions_first), "op");
        EmittingRecursion::assert_every_evaluation_records(&analog("count(3.0)"), &[3.0, 2.0, 1.0, 0.0], "count(3.0)");
    }
}

/// A call through a bound or of a method writes the records of the function the instance runs (§3.7.8, §19 rule 10), in a recursion
/// too: `down(S { a: 2.0 }, 2.0)` and `fall(2.0)` write 4, 2 and 0 and give 0 + 1 + 1 = 2, so a reaction that then writes 10 + 2
/// records 12 after them. `tell` of 3 writes 6 and `times::<3>` of 2 writes 6, each a statement. In `analog` the
/// recursion delivers every record of every evaluation (§19 rule 3).
#[test]
fn a_record_written_through_a_bound_or_a_method_is_delivered() {
    for functions_first in [true, false] {
        let traced = |statements: &str| EmittingRecursion::traced(&EmittingRecursion::reaction(WRITERS, statements, functions_first), "transient");
        for call in ["down(S { a: 2.0 }, 2.0)", "(S { a: 2.0 }).fall(2.0)"] {
            assert_eq!(traced(&format!("let held = {call}; emit(\"note\", x: 10.0 + held);")), [4.0, 2.0, 0.0, 12.0], "{call}");
        }
        for statement in ["tell(S { a: 2.0 }, 3.0);", "times::<3>(2.0);", "(S { a: 2.0 }).noted(3.0);"] {
            assert_eq!(traced(statement), [6.0], "{statement}");
        }
        let analog = |call: &str| EmittingRecursion::traced(&EmittingRecursion::design(WRITERS, call, functions_first), "op");
        for call in ["down(S { a: 2.0 }, 2.0)", "(S { a: 2.0 }).fall(2.0)"] {
            EmittingRecursion::assert_every_evaluation_records(&analog(call), &[4.0, 2.0, 0.0], call);
        }
    }
}

/// `emit` in a closure of a recursion that emits is legal (§3 rule 12, §1.5.14): `echo(2)` and `passed(2)` write 2, 1 and 0 and give
/// 2 * (2 + 1 + 0) = 6; `copied(2)` writes the same through a closure that captured `k` before it was assigned, 1, and gives 3. In
/// `analog` a closure or a function given to a function writes one trace where it is called, as `note(1.0)` written directly does; one
/// chosen by an `if` is a value of the run, and the one chosen writes its trace (§14.2.1).
#[test]
fn a_closure_of_a_recursion_or_of_an_analog_block_writes_its_records() {
    for functions_first in [true, false] {
        for (call, value) in [("echo(2.0)", 6.0), ("passed(2.0)", 6.0), ("copied(2.0)", 3.0)] {
            let reaction = EmittingRecursion::reaction(WRITERS, &format!("let held = {call}; emit(\"note\", x: 10.0 + held);"), functions_first);
            assert_eq!(EmittingRecursion::traced(&reaction, "transient"), [2.0, 1.0, 0.0, 10.0 + value], "{call}");
        }
        let analog = |call: &str| EmittingRecursion::traced(&EmittingRecursion::design(WRITERS, call, functions_first), "op");
        for call in ["echo(2.0)", "copied(2.0)"] {
            EmittingRecursion::assert_every_evaluation_records(&analog(call), &[2.0, 1.0, 0.0], call);
        }
        for call in ["({ let write = |x: f64| note(x); write(1.0) })", "apply(|x: f64| note(x), 1.0)", "apply(note, 1.0)", "({ let write = note; write(1.0) })"] {
            assert_eq!(analog(call), analog("note(1.0)"), "{call}");
        }
        for call in [
            "({ let write = if depth > 1.0 { |x: f64| note(x) } else { |x: f64| x }; write(1.0) })",
            "({ let write = if depth > 1.0 { note } else { |x: f64| note(x * 9.0) }; write(1.0) })",
            "({ let held = (note, 1.0); held.0(held.1) })",
        ] {
            assert_eq!(analog(call), analog("note(1.0)"), "{call}");
        }
    }
}

/// `analog` writes no reserved stream, however the function that writes it is called (§19 rules 4 and 14): `finish` through a method and
/// through a bound is `E0603`, as through a function called by its name.
#[test]
fn a_reserved_stream_written_from_analog_through_a_bound_is_e0603() {
    let items = "trait Ends { fn end(self) -> f64; }\n#[derive(Repr)] struct S { a: f64 }\nimpl Ends for S { fn end(self) -> f64 { finish(); self.a } }\n\
        fn ended<T: Ends>(t: T) -> f64 { t.end() }\nfn stop() -> f64 { finish(); 1.0 }";
    for functions_first in [true, false] {
        for call in ["stop()", "(S { a: 1.0 }).end()", "ended(S { a: 1.0 })"] {
            BoundDispatchDesign::assert_refused(&EmittingRecursion::design(items, call, functions_first), "op", "E0603");
        }
    }
}

/// A generic function that takes a `str` is inlined at its call (§1.2.9), its arguments read under the arguments of the instance the
/// call stands in and its body under its own: `g` is `[f64; 2]` there, `N` of `pick` as `N` of `first`, and `"b"` picks the second, 5.
#[test]
fn an_argument_of_an_inlined_generic_call_is_read_where_the_call_stands() {
    let items = "fn pick<const N: usize>(m: [f64; N], name: str) -> f64 { if name == \"a\" { m[0] } else { m[N - 1] } }\n\
        fn first<const N: usize>(g: [f64; N]) -> f64 { pick(g, \"b\") }";
    BoundDispatchDesign::assert_in_every_position(items, "first([3.0, 5.0])", 5.0);
}

/// A path through an owner reaches the trait `impl` as the dot does (§3.7.8 rank 2): no inherent `impl` writes `k` for
/// `G<u8>`, so `G::k(g)` and `G::<u8>::k(g)` run the trait's, 8, beside two inherent `impl`s that write `k`.
#[test]
fn a_trait_impl_is_reached_by_a_path_through_an_owner() {
    let inherent = "struct G<T> { v: T }\nimpl G<f32> { fn k(self) -> f64 { 32.0 } }\nimpl G<f64> { fn k(self) -> f64 { 64.0 } }";
    let by_trait = "trait Kt { fn k(self) -> f64; }\nimpl Kt for G<u8> { fn k(self) -> f64 { 8.0 } }";
    for items in [format!("{inherent}\n{by_trait}"), format!("{by_trait}\n{inherent}")] {
        for expression in ["G::k(G { v: 1u8 })", "G::<u8>::k(G { v: 1u8 })"] {
            BoundDispatchDesign::assert_in_every_position(&items, expression, 8.0);
        }
    }
}

/// `Self` in an `impl` is the type it is written for (§3.7.9), so `Self::k(self)` is that `impl`'s `k`: 32 through
/// `impl G<f32>` and 64 through `impl G<f64>`, 6432, whichever is written first. A literal with no suffix is one both
/// `impl`s accept, so it is `E0181` (§1.4.2).
#[test]
fn self_with_self_in_a_concrete_impl_calls_its_own_method() {
    let narrow = "impl G<f32> { fn k(self) -> f64 { 32.0 } fn m(self) -> f64 { Self::k(self) } }";
    let wide = "impl G<f64> { fn k(self) -> f64 { 64.0 } fn m(self) -> f64 { Self::k(self) } }";
    for items in [format!("struct G<T> {{ v: T }}\n{narrow}\n{wide}"), format!("struct G<T> {{ v: T }}\n{wide}\n{narrow}")] {
        BoundDispatchDesign::assert_in_every_position(&items, "(G { v: 1.0f32 }).m() + (G { v: 1.0f64 }).m() * 100.0", 6432.0);
        BoundDispatchDesign::assert_refused_in_every_position(&items, "(G { v: 1.0 }).m()", "E0181");
    }
}

/// An `Option` of a value with a written `PartialEq` compares through it in every position (H.8 rule 2): the written `eq` of
/// `V` answers `true` for unequal fields, so `contains` finds `Some(V)`; `Some(3u100)` is in the array that holds it and is not
/// equal to `Some(4u100)` (2, not 0: a source of 0 V would merge its node with ground).
#[test]
fn an_option_of_a_written_equality_compares_in_every_position() {
    let items = "#[derive(Repr)] struct V { a: f64 }\nimpl PartialEq for V { fn eq(self, other: V) -> bool { true } fn ne(self, other: V) -> bool { false } }";
    for (expression, wanted) in [
        ("if [Some(V { a: 1.0 }), None].contains(Some(V { a: 2.0 })) { 1.0 } else { 0.0 }", 1.0),
        ("if [Some(3u100)].contains(Some(3u100)) { 1.0 } else { 0.0 }", 1.0),
        ("if Some(3u100) == Some(4u100) { 1.0 } else { 2.0 }", 2.0),
    ] {
        BoundDispatchDesign::assert_in_every_position(items, expression, wanted);
    }
}

/// A recursion reached through a function value gives its value wherever it is called (§3 rule 12): `rf(5)` passes
/// itself to `fact`, 120, and `down(3)` passes itself to `app`, 7.
#[test]
fn a_recursion_through_a_function_value_in_analog_is_refused_by_code() {
    let items = "fn rf(n: f64) -> f64 { fact(rf, n) }\nfn fact(f: fn(f64) -> f64, n: f64) -> f64 { if n <= 1.0 { 1.0 } else { n * f(n - 1.0) } }\n\
                 fn app(f: fn(f64) -> f64, n: f64) -> f64 { f(n) }\nfn down(n: f64) -> f64 { if n <= 0.0 { 7.0 } else { app(down, n - 1.0) } }";
    let reversed = items.lines().rev().collect::<Vec<_>>().join("\n");
    for items in [items, reversed.as_str()] {
        BoundDispatchDesign::assert_in_every_position(items, "rf(5.0)", 120.0);
        BoundDispatchDesign::assert_in_every_position(items, "down(3.0)", 7.0);
    }
}

/// §1 rule 11: `panic` fails the path that runs with its text, `E0104` in a param value and `E0105` in an analog body
/// and in a digital body from a called function, in a statement of an `analog` block that nothing else reads (the condition
/// probes the node, so the run evaluates it) and in a reaction; a path the condition does not select runs on.
#[test]
fn a_panic_fails_the_run_from_every_body() {
    let items = "fn boom(x: f64) -> f64 { if x > 0.0 { panic(\"boom\") } else { x } }";
    BoundDispatchDesign::assert_panics_in_every_position(items, "boom(1.0)", "boom");
    BoundDispatchDesign::assert_in_every_position(items, "boom(-1.0)", -1.0);
    BoundDispatchDesign::assert_run_fails_naming(&BoundDispatchDesign::with_statement("", "if v(p, n) > -1.0 { panic(\"unread statement\"); }"), "op", "unread statement");
    let called = "fn check(x: f64) { if x > -1.0 { panic(\"checked\"); } }";
    BoundDispatchDesign::assert_run_fails_naming(&BoundDispatchDesign::with_statement(called, "check(v(p, n));"), "op", "checked");
    let reaction = "module Top() {}\ndigital for Top { on at(1u) { panic(\"in a reaction\"); } }\n";
    BoundDispatchDesign::assert_run_fails_naming(reaction, "transient", "in a reaction");
}

/// COMPAT-01 (CD-70): a literal index past the end of a commit target is legal: the commit panics when it runs, and a path
/// that does not run it goes on.
#[test]
fn a_literal_index_past_the_end_of_a_commit_target_panics_only_if_reached() {
    let design = |guard: &str| format!("module Top() {{ signal go: Bit = {guard}; signal xs: [Bit<u8>; 4] = [0; 4]; }}\ndigital for Top {{ on at(1u) {{ if go {{ xs[7] <- 7; }} xs[1] <- 5; }} on at(1500n) {{ emit(\"r\", g: xs[1] as f64); }} }}\n");
    BoundDispatchDesign::assert_run_fails_naming(&design("true"), "transient", "the element 7 is out of range for an array of 4 carriers");
    assert_eq!(BoundDispatchDesign::emitted(&design("false")), [("g".to_string(), 5.0)]);
}

/// §1 rule 11: a statement of an `analog` block that can fault runs whether or not a contribution reads it: an
/// `unwrap` of `None`, an index out of range, an integer division by zero, a shift by a negative amount and a call of a
/// function that divides. `v(p, n) * 0.0` keeps every operand a value of the run that is 0.
#[test]
fn a_fault_no_contribution_reads_fails_the_run() {
    let items = "fn quotient(d: i32) -> i32 { 7 / d }";
    for (statement, text) in [
        ("let o = if v(p, n) > 5.0 { Some(1.0) } else { None }; o.unwrap();", "called `Option::unwrap()` on a `None` value"),
        ("let xs = [1.0, 2.0]; xs[(v(p, n) * 0.0 + 5.0) as i32];", "the index 5 is out of range for a length of 2"),
        ("let d = (v(p, n) * 0.0) as i32; 7 / d;", "integer division by zero"),
        ("let d = (v(p, n) * 0.0) as i32; let unread = 7 % d;", "integer remainder by zero"),
        ("1u8 << (v(p, n) * 0.0 - 1.0) as i8;", "a shift by a negative amount"),
        ("quotient((v(p, n) * 0.0) as i32);", "integer division by zero"),
    ] {
        BoundDispatchDesign::assert_run_fails_naming(&BoundDispatchDesign::with_statement(items, statement), "op", text);
    }
}

/// §1.2.9: a `str` a method chooses by a `match` over a value of the run is the text of a `panic`, of an `expect`, of
/// a comparison and of an order, in an analog body, a called function and a reaction, never refused. `which(x)` is `Low`
/// for `x < 0` and `High` otherwise, so `v(p, n)` (0 V at the first iterate, then 1 V) picks the arm in the run.
#[test]
fn a_str_a_method_returns_is_the_text_of_the_fault_and_of_the_record() {
    let items = "enum Band { Low, High }\nimpl Band { fn name(self) -> str { match self { Band::Low => \"below\", Band::High => \"above\" } } }\n\
                 fn which(x: f64) -> Band { if x < 0.0 { Band::Low } else { Band::High } }\n\
                 fn fails(x: f64) -> f64 { if x > -1.0 { panic(which(x).name()) } else { x } }\n\
                 fn read(x: f64) -> f64 { (if which(x).name() == \"above\" { 1.0 } else { 2.0 }) + (if which(x).name() < \"b\" { 10.0 } else { 20.0 }) }";
    for (call, text) in [("fails(1.0)", "above"), ("fails(-0.5)", "below")] {
        BoundDispatchDesign::assert_run_fails_naming(&format!("{items}\n{}", BoundDispatchDesign::driving("", ("1.0", call))), "op", text);
        let reaction = format!("{items}\nmodule Top() {{}}\ndigital for Top {{ on at(1u) {{ emit(\"r\", g: {call}); }} }}\n");
        BoundDispatchDesign::assert_run_fails_naming(&reaction, "transient", text);
    }
    BoundDispatchDesign::assert_in_every_position(items, "read(1.0)", 11.0);
    BoundDispatchDesign::assert_in_every_position(items, "read(-1.0)", 22.0);
    BoundDispatchDesign::assert_run_fails_naming(&BoundDispatchDesign::with_statement(items, "panic(which(v(p, n)).name());"), "op", "above");
}

/// §1 rule 11: `panic` in every position a value stands in, as any generic function: with its turbofish, as an
/// operand on either side, the value of a typed `let`, an argument and a `match` whose arms all panic.
#[test]
fn a_panic_in_a_value_position_takes_its_type_and_fails_the_run() {
    let items = "fn same(x: f64) -> f64 { x }\n\
                 fn turbofish(x: f64) -> f64 { if x > -5.0 { panic::<f64>(\"turbofish\") } else { x } }\n\
                 fn operand(x: f64) -> f64 { if x > -5.0 { 1.0 + panic(\"right operand\") } else { x } }\n\
                 fn first(x: f64) -> f64 { if x > -5.0 { panic(\"left operand\") + 1.0 } else { x } }\n\
                 fn bound(x: f64) -> f64 { if x > -5.0 { let y: f64 = panic(\"typed let\"); y } else { x } }\n\
                 fn given(x: f64) -> f64 { if x > -5.0 { same(panic(\"argument\")) } else { x } }\n\
                 fn arms(x: f64) -> f64 { let o = if x > -5.0 { Some(x) } else { None }; match o { Some(_) => panic(\"first arm\"), None => panic(\"second arm\") } }";
    for (call, text) in [("turbofish(1.0)", "turbofish"), ("operand(1.0)", "right operand"), ("first(1.0)", "left operand"), ("bound(1.0)", "typed let"), ("given(1.0)", "argument"), ("arms(1.0)", "first arm"), ("arms(-9.0)", "second arm")] {
        BoundDispatchDesign::assert_run_fails_naming(&format!("{items}\n{}", BoundDispatchDesign::driving("", ("1.0", call))), "op", text);
    }
}

/// An `analog` body whose one statement panics, with no contribution, still runs it.
#[test]
fn a_panic_whose_condition_holds_at_zero_alone_does_not_fail_the_run() {
    // the contribution is affine, so its value may be taken from a run at 0 V; the guard is judged at the solution alone
    let design = "module Body(p: Electrical, n: Electrical) {}\nanalog for Body { if v(p, n) < 0.5 && now() > 1e-8 { panic(\"low\"); } i(p, n) +> v(p, n); }\n\
                  module Top() {\n    signal b: Electrical;\n    signal a: Electrical;\n    let b1 = Body(b, gnd);\n}\nanalog for Top { v(b, gnd) +> 1.0; v(a, gnd) +> 1.0; }\n";
    BoundDispatchDesign::run(design, "transient");
}

#[test]
fn a_panic_in_an_analog_body_with_no_contribution_fails_the_run() {
    let design = "module Body(p: Electrical, n: Electrical) {}\nanalog for Body { if v(p, n) > -1.0 { panic(\"nothing contributed\"); } }\n\
                  module Top() {\n    signal b: Electrical;\n    let b1 = Body(b, gnd);\n    let r = Body2(b, gnd);\n}\nmodule Body2(p: Electrical, n: Electrical) {}\nanalog for Body2 { v(p, n) +> 1.0; }\n";
    BoundDispatchDesign::assert_run_fails_naming(design, "op", "nothing contributed");
}

#[test]
fn an_analog_body_faults_by_the_voltage_its_pins_hold() {
    // the contribution is linear in v(a), 1 V at the answer: the guard is judged there, not at 0 V
    let design = "module Guarded(p: Electrical) {}\nanalog for Guarded { if v(p, gnd) > 0.5 { panic(\"above the limit\"); } i(p, gnd) +> v(p, gnd) / 1k; }\n\
                  pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\n\
                  module Top() {\n    signal a: Electrical;\n    let v1 = Vsource(a, gnd);\n    let g = Guarded(a);\n}\n";
    BoundDispatchDesign::assert_run_fails_naming(design, "op", "above the limit");
}

/// A generic function is a value where the function type expected of it, or the first call of the `let` holding it, gives its
/// arguments (§1.4.4, §3.8.6): assigned to a `let` declared with no value, passed to a parameter `fn(T) -> T` of a generic
/// function and to the `Fn` bound of a method of `std`, 4, 3 and 3 in every position, and held by a module-body `let`, 2.
#[test]
fn a_generic_function_is_a_value_wherever_something_gives_its_arguments() {
    let items = "fn idf<T>(x: T) -> T { x }\nfn twice<T>(f: fn(T) -> T, x: T) -> T { f(f(x)) }";
    for (expression, wanted) in [
        ("{ let g; g = idf; g(4.0) }", 4.0),
        ("twice(idf, 3.0)", 3.0),
        ("Some(3.0).map(idf).unwrap_or(0.0)", 3.0),
    ] {
        BoundDispatchDesign::assert_in_every_position(items, expression, wanted);
    }
    let held = format!("{items}\nmodule Top() {{ let g = idf; let y = g(2.0); }}\ndigital for Top {{ on at(1u) {{ emit(\"r\", g: y); }} }}\n");
    assert_eq!(BoundDispatchDesign::emitted(&held), [("g".to_string(), 2.0)]);
}

/// A function that takes a range or an iterator runs it in every position (H.9): `0..4` sums to 6, `2..5` has 3 elements,
/// and the elements of an array, reversed or not, sum to 6.
#[test]
fn a_function_takes_a_range_or_an_iterator_in_every_position() {
    let items = "fn total(r: Range<u32>) -> u32 { r.sum() }\nfn size(r: Range<u32>) -> usize { let n = 0usize; for i in r { n += 1; } n }\n\
                 fn add(i: Iterator<f64>) -> f64 { i.sum() }";
    for (expression, wanted) in [
        ("total(0u32..4u32) as f64", 6.0),
        ("size(2u32..5u32) as f64", 3.0),
        ("add([1.0, 2.0, 3.0].iter())", 6.0),
        ("add([1.0, 2.0, 3.0].iter().rev())", 6.0),
    ] {
        BoundDispatchDesign::assert_in_every_position(items, expression, wanted);
    }
}

/// A function value a generic `fn` takes as its `Fn` parameter and gives to an iterator adaptor (H.7) runs once per element, in
/// every position and both orders of the items: of 0 to 4, 3 and 4 are above 2 and the sum is 10. The result its bound writes
/// gives the open parameter of the function that takes it (`U` of `map`, §3.8.7).
#[test]
fn a_forwarded_fn_parameter_reaches_an_adaptor_at_run_time() {
    let items = "fn c<F: Fn(u8) -> bool>(n: u8, f: F) -> usize { (0..n).into_iter().filter(f).count() }\n\
                 fn held<F: Fn(u8) -> bool>(n: u8, f: F) -> usize { let g = f; [0u8, 1, 2, 3, 4].into_iter().filter(g).count() }\n\
                 fn passed<F: Fn(u8) -> bool>(n: u8, f: F) -> usize { c(n, f) }\n\
                 fn anyof<F: Fn(u8) -> bool>(n: u8, f: F) -> bool { (0..n).into_iter().map(|x: u8| x).into_iter().any(f) }\n\
                 fn mapped<F: Fn(u8) -> f64>(n: u8, f: F) -> f64 { (0..n).map(f).sum() }\n\
                 fn applied<U, G: Fn(u8) -> U>(x: u8, g: G) -> U { g(x) }\n\
                 fn twice<F: Fn(u8) -> f64>(x: u8, f: F) -> f64 { let g = f; let y = applied(x, g); y }";
    for (expression, wanted) in [
        ("c(5, |x: u8| x > 2) as f64", 2.0),
        ("held(5, |x: u8| x > 2) as f64", 2.0),
        ("passed(5, |x: u8| x > 2) as f64", 2.0),
        ("if anyof(5, |x: u8| x > 3) { 1.0 } else { 0.0 }", 1.0),
        ("mapped(5, |x: u8| x as f64)", 10.0),
        ("twice(3, |x: u8| x as f64 * 2.0)", 6.0),
    ] {
        BoundDispatchDesign::assert_in_every_position(items, expression, wanted);
    }
}

/// A `str` pattern and the name of a unit struct as a pattern (§1.6.3, §1.6.6) match in every position.
#[test]
fn a_str_and_a_unit_struct_pattern_match_in_every_position() {
    let items = "struct U;\nfn pick(s: str) -> f64 { match s { \"off\" => 1.0, \"on\" => 2.0, _ => 3.0 } }\nfn one(u: U) -> f64 { match u { U => 4.0 } }";
    for (expression, wanted) in [("pick(\"on\")", 2.0), ("pick(\"idle\")", 3.0), ("one(U)", 4.0)] {
        BoundDispatchDesign::assert_in_every_position(items, expression, wanted);
    }
}

/// An arm that fails runs only where the run reaches it: `1 / 0` under `s` false is never computed and the value
/// is the 2 of the other arm; under `s` true the run fails with the panic of the zero divisor (§1 rule 11).
#[test]
fn a_division_by_zero_in_an_arm_fails_the_run_only_where_the_arm_is_taken() {
    let design = r#"module Top() { signal s: Bit = CHOICE; }
digital for Top { on at(1u) { let r = if s { 1u8 / 0u8 } else { 2u8 }; emit("r", g: r as f64); } }
"#;
    assert_eq!(BoundDispatchDesign::emitted(&design.replace("CHOICE", "false")), [("g".to_string(), 2.0)]);
    BoundDispatchDesign::assert_run_fails_naming(&design.replace("CHOICE", "true"), "transient", "division by zero");
}

/// A chain of module-body `let`s that divide by a param of 0 fails the run where the arm that reads it is taken (§1 rule 11).
#[test]
fn a_chain_of_body_lets_that_divide_by_zero_fails_the_run_that_reads_it() {
    let design = r#"module Top() { signal a: Electrical; signal o: Electrical; d: u32 = 0; let n0 = d; let n1 = (n0 + n0) / d; let n2 = (n1 + n1) / d; }
analog for Top { v(a) +> 1.0; if v(a) > 0.5 { i(o, gnd) +> (n2 as f64) * v(a); } i(o, gnd) +> v(o); }
"#;
    BoundDispatchDesign::assert_run_fails_naming(design, "op", "division by zero");
}

/// A closure chosen at run time and read through a second name, assigned again and called. `pick(true, 7)`: `k` is
/// 8, `g(7)` 15, then `g` is `x - 1`, so `g(8)` is 7, and `h(1)` is 9: 31. `pick(false, 2)`: `g` is `x * 2` throughout: 4 + 6 + 2.
#[test]
fn a_closure_chosen_and_assigned_again_runs_the_leaf_it_holds() {
    let items = r#"fn pick(c: bool, a: u8) -> u8 {
    let k = a + 1;
    let g = if c { |x: u8| x + k } else { |x: u8| x * 2 };
    let h = g;
    let first = g(a);
    if a > 3 { g = |x: u8| { if x > 100 { return 0; } x - 1 }; }
    first + g(a + 1) + h(1)
}"#;
    BoundDispatchDesign::assert_rows_in_every_position(items, &[("pick(true, 7) as f64", 31.0), ("pick(false, 2) as f64", 12.0)]);
}

/// Closures chosen at run time given to one generic function, with `a` 7: `15 + 9 + 6` = 30 with the first of
/// each pair, `14 + 2 + 10` = 26 with the second.
#[test]
fn a_function_specialised_over_chosen_closures_runs_the_one_it_is_given() {
    let items = r#"fn apply<F: Fn(u8) -> u8>(f: F, x: u8) -> u8 { f(x) }
fn pick(c: bool, a: u8) -> u8 {
    let k = a + 1;
    let g = if c { |x: u8| x + k } else { |x: u8| x * 2 };
    let h = if c { |x: u8| x - 1 } else { |x: u8| x + 3 };
    apply(g, a) + apply(g, 1) + apply(h, a)
}"#;
    BoundDispatchDesign::assert_rows_in_every_position(items, &[("pick(true, 7) as f64", 30.0), ("pick(false, 7) as f64", 26.0)]);
}

/// A closure assigned under an `if`, in a `while` over the counter it captures by value (§1.4.7), wrapped in itself, or chosen by a
/// `bool`: `5 * 2` and `5 + 1`; `10 + 2`, the last counter, and 10 with no pass; `10 + 0 + .. + 6` = 31;
/// `4 + 3` and `4 * 3`.
#[test]
fn a_closure_assigned_under_a_condition_or_in_a_loop_runs_as_the_last_assigned() {
    let items = r#"fn f(c: u8, x: u8) -> u8 { let g = |y: u8| y + 1; if c > 1 { g = |y: u8| y * 2; } g(x) }
fn w(n: u8) -> u8 { let g = |y: u8| y; let i = 0u8; while i < n { g = |y: u8| y + i; i += 1; } g(10) }
fn wrap(n: u8) -> u8 { let g = |x: u8| x; let i = 0u8; while i < n { g = |x: u8| g(x) + i; i += 1; } g(10) }
fn p(c: bool, x: u8) -> u8 { let g = if c { |y: u8| y + 3 } else { |y: u8| y * 3 }; g(x) }"#;
    BoundDispatchDesign::assert_rows_in_every_position(items, &[
        ("f(2, 5) as f64", 10.0),
        ("f(0, 5) as f64", 6.0),
        ("w(3) as f64", 12.0),
        ("w(0) as f64", 10.0),
        ("wrap(7) as f64", 31.0),
        ("p(true, 4) as f64", 7.0),
        ("p(false, 4) as f64", 12.0),
    ]);
}

/// A group of a closure and a function item given to a function, held in a tuple and returned, with `a` 7: the
/// closures give `15 + 9 + 8` = 32, `double` gives `14 + 2 + 14` = 30.
#[test]
fn a_group_of_a_closure_and_a_function_item_runs_through_arguments_tuples_and_returns() {
    let items = r#"fn double(x: u8) -> u8 { x * 2 }
fn apply<F: Fn(u8) -> u8>(f: F, x: u8) -> u8 { f(x) }
fn choose(c: bool) -> fn(u8) -> u8 { if c { |x: u8| x + 1 } else { double } }
fn pick(c: bool, a: u8) -> u8 {
    let k = a + 1;
    let g = if c { |x: u8| x + k } else { double };
    let t = (g, 1u8);
    let h = t.0;
    let r = choose(c);
    apply(g, a) + h(1) + r(a)
}"#;
    BoundDispatchDesign::assert_rows_in_every_position(items, &[("pick(true, 7) as f64", 32.0), ("pick(false, 7) as f64", 30.0)]);
}

/// A recursion that passes one closure down doubles 1 three times, 8, and one that wraps its closure at each level adds 1 to `f(0)`
/// three times, 3.
#[test]
fn a_recursion_over_a_closure_gives_its_value_in_every_position() {
    let items = r#"fn apply<F: Fn(u8) -> u8>(f: F, k: u8, x: u8) -> u8 { if k == 0 { x } else { apply(f, k - 1, f(x)) } }
fn grow<F: Fn(u8) -> u8>(f: F, k: u8) -> u8 { if k == 0 { f(0) } else { grow(|x: u8| f(x) + 1, k - 1) } }"#;
    BoundDispatchDesign::assert_rows_in_every_position(items, &[("apply(|x: u8| x * 2, 3, 1) as f64", 8.0), ("grow(|x: u8| x, 3) as f64", 3.0)]);
}

/// Every pattern of Appendix B.3 takes the arm and binds the part §1.6 says: literals, ranges, `|`, `@`, a name, a text, a unit
/// struct, a struct with and without `..`, a tuple struct, and a sequence whose `..` leaves the two ends (1 + 4).
#[test]
fn every_pattern_binds_the_part_it_names_in_every_position() {
    let items = r#"struct U;
struct P { a: u8, b: u8 }
struct W(u8, u8);
fn number(n: u8) -> u8 { match n { 3 => 1u8, 4..=5 => 2, 6 | 7 => 3, y @ 8..=9 => y, z => z } }
fn part(p: P) -> u8 { match p { P { a: 1, b } => b, P { .. } => 0 } }"#;
    BoundDispatchDesign::assert_rows_in_every_position(items, &[
        ("number(3) as f64", 1.0),
        ("number(5) as f64", 2.0),
        ("number(7) as f64", 3.0),
        ("number(9) as f64", 9.0),
        ("number(20) as f64", 20.0),
        ("(match \"on\" { \"on\" => 1u8, _ => 0 }) as f64", 1.0),
        ("(match U { U => 1u8 }) as f64", 1.0),
        ("part(P { a: 1, b: 5 }) as f64", 5.0),
        // read one above its 0: a node whose contribution is the constant 0 is merged with ground, and has no row
        ("(part(P { a: 2, b: 5 }) + 1) as f64", 1.0),
        ("(match W(6, 2) { W(first, _) => first }) as f64", 6.0),
        ("(match [1u8, 2, 3, 4] { [first, .., last] => first + last }) as f64", 5.0),
    ]);
}

/// The function `map`, `and_then` and `then` take is any value of its type (§22.11): a closure a `let` holds, 1 + 1; a function
/// item, 8 / 2 and 7; a parameter, 3 * 2.
#[test]
fn a_function_value_that_is_no_literal_runs_in_map_and_then_and_then() {
    let items = r#"fn twice(x: u8) -> u8 { x * 2 }
fn halved(x: u8) -> u8? { if x > 1 { Some(x / 2) } else { None } }
fn seven() -> u8 { 7 }
fn mapped(f: fn(u8) -> u8) -> u8 { Some(3u8).map(f).unwrap_or(0) }"#;
    BoundDispatchDesign::assert_rows_in_every_position(items, &[
        ("({ let f = |x: u8| x + 1; Some(1u8).map(f).unwrap_or(0) }) as f64", 2.0),
        ("Some(8u8).and_then(halved).unwrap_or(0) as f64", 4.0),
        ("true.then(seven).unwrap_or(0) as f64", 7.0),
        ("mapped(twice) as f64", 6.0),
    ]);
}

/// A function pointer given to a function, held by a typed `let` and assigned to a deferred one (§1.2.10): `2^2`, `2 + 1`, `2^2`;
/// `chosen` calls `sq` on 2 above 1, and the identity below.
#[test]
fn a_function_pointer_calls_the_function_it_was_given() {
    let items = r#"fn sq(y: f64) -> f64 { y * y }
fn apply(f: fn(f64) -> f64, x: f64) -> f64 { f(x) }
fn chosen(k: f64) -> f64 { let g: fn(f64) -> f64; if k > 1.0 { g = sq; } else { g = |x: f64| x; } g(2.0) }
fn typed() -> f64 { let g: fn(f64) -> f64 = sq; g(2.0) }"#;
    BoundDispatchDesign::assert_rows_in_every_position(items, &[
        ("apply(sq, 2.0)", 4.0),
        ("apply(|x: f64| x + 1.0, 2.0)", 3.0),
        ("typed()", 4.0),
        ("chosen(2.0)", 4.0),
        ("chosen(0.5)", 2.0),
    ]);
}

/// Functions of one name in two modules each run their own body: `f` gives 1 and 2, the closure of `held` 1 + 1 and 1 + 2, 8 in
/// all; `density` doubles for `one` and triples for `two`, 5 in all.
#[test]
fn functions_of_one_name_in_two_modules_run_their_own_bodies() {
    let items = r#"fn apply<G: Fn(f64) -> f64>(g: G, x: f64) -> f64 { g(x) }
mod a { pub fn f(x: f64) -> f64 { x } pub fn held(x: f64) -> f64 { super::apply(|y: f64| y + 1.0, x) } }
mod b { pub fn f(x: f64) -> f64 { x * 2.0 } pub fn held(x: f64) -> f64 { super::apply(|y: f64| y + 2.0, x) } }
mod diode { fn density(x: f64) -> f64 { x * 2.0 } pub fn one(x: f64) -> f64 { density(x) } }
mod jfet { fn density(x: f64) -> f64 { x * 3.0 } pub fn two(x: f64) -> f64 { density(x) } }"#;
    BoundDispatchDesign::assert_rows_in_every_position(items, &[
        ("apply(a::f, 1.0) + apply(b::f, 1.0) + a::held(1.0) + b::held(1.0)", 8.0),
        ("diode::one(1.0) + jfet::two(1.0)", 5.0),
    ]);
}

/// A generic type in a generic type holds the values it was given (§3.8.2, §3.8.3): `read` gives the first element through three
/// types, `widen` the third of the `Inner<3>` that `Wider<2>` holds. `Tail<3>` holds four values: `a[N]` with the function's `N` 2 is the
/// third, 3, and the last of the field's length, 4, is the fourth.
#[test]
fn a_generic_type_in_a_generic_type_holds_its_values_in_every_position() {
    let items = r#"struct Inner<const N: usize> { pub a: [f64; N] }
struct Outer<const N: usize> { pub inner: Inner<N> }
enum Case<const N: usize> { Held(Outer<N>), Empty }
struct Wider<const N: usize> { pub held: Inner<{ N + 1 }> }
struct Tail<const N: usize> { pub a: [f64; N + 1] }
fn make<const N: usize>(x: [f64; N]) -> Outer<N> { Outer { inner: Inner { a: x } } }
fn read<const N: usize>(x: [f64; N]) -> f64 { let c = Case::Held(make(x)); match c { Case::Held(o) => o.inner.a[0], Case::Empty => 0.0 } }
fn widen() -> f64 { let w: Wider<2> = Wider { held: Inner { a: [1.0, 2.0, 3.0] } }; w.held.a[2] }
fn last<const N: usize>(t: Tail<{ N + 1 }>) -> f64 { let a: [f64; N + 2] = t.a; a[N] }
fn opened<const N: usize>(t: Tail<{ N + 1 }>) -> f64 { match t { Tail { a } => { let b: [f64; N + 2] = a; b[N] } } }
fn end_of<const K: usize>(x: [f64; K]) -> f64 { x[K - 1] }
fn passed<const N: usize>(t: Tail<{ N + 1 }>) -> f64 { end_of(t.a) }
fn made<const N: usize>(x: [f64; N + 2]) -> f64 { let t = Tail::<{ N + 1 }> { a: x }; t.a[N] }"#;
    BoundDispatchDesign::assert_rows_in_every_position(items, &[
        ("read([1.0, 2.0])", 1.0),
        ("widen()", 3.0),
        ("last::<2>(Tail::<3> { a: [1.0, 2.0, 3.0, 4.0] })", 3.0),
        ("opened::<2>(Tail::<3> { a: [1.0, 2.0, 3.0, 4.0] })", 3.0),
        ("passed::<2>(Tail::<3> { a: [1.0, 2.0, 3.0, 4.0] })", 4.0),
        ("made::<2>([1.0, 2.0, 3.0, 4.0])", 3.0),
    ]);
}

/// The arm of a `match` over an integer of any width is the one whose range holds the value (§1.8.6), at each side of each
/// boundary.
#[test]
fn a_match_over_an_integer_of_any_width_takes_the_arm_that_holds_the_value() {
    let items = r#"fn byte(x: u8) -> u8 { match x { 0..=127 => 1, 128..=255 => 2 } }
fn signed(x: i8) -> u8 { match x { ..=-1 => 1, 0 => 2, 1.. => 3 } }
fn wide(x: UInt<100>) -> u8 { match x { 0..=5 => 1, 6.. => 2 } }
fn wide_signed(x: Int<100>) -> u8 { match x { ..=-1 => 1, 0.. => 2 } }"#;
    BoundDispatchDesign::assert_rows_in_every_position(items, &[
        ("byte(127) as f64", 1.0),
        ("byte(128) as f64", 2.0),
        ("signed(-1) as f64", 1.0),
        ("signed(0) as f64", 2.0),
        ("signed(1) as f64", 3.0),
        ("wide(5) as f64", 1.0),
        ("wide(6) as f64", 2.0),
        ("wide_signed(-1) as f64", 1.0),
        ("wide_signed(0) as f64", 2.0),
    ]);
}

/// A discriminant above a byte, and the one after it, are cast whole (§1.3.7, §1.4.5): `B` is `2^40 + 1`. The comparison is
/// written in the design, since a voltage of that size would not tell it from `2^40`.
#[test]
fn a_discriminant_above_a_byte_is_cast_whole_in_every_position() {
    let items = "#[derive(Repr)] #[repr(u64)] enum Op { A = 1 << 40, B }";
    BoundDispatchDesign::assert_rows_in_every_position(items, &[
        ("if Op::B as u64 == 1099511627777 { 1.0 } else { 2.0 }", 1.0),
        ("if Op::A as u64 == 1099511627776 { 1.0 } else { 2.0 }", 1.0),
    ]);
}
