//! The bounds of a range index that a const generic parameter or a param of the module gives (§1.5.9, §1.5.25, Appendix B.2.1 row 1):
//! the length of the range where a call, a local and a port read it, two instances of one module with other bounds, a range that ends
//! outside its array for one of them, and a bound the run computes. Every expected value is worked out by hand.
#![cfg(unix)]

use piperine_api::{Failure, Project, RequestOverrides, Session, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// What the designs use: `total`, over an array of any length, and `Pair`, whose port is an array of 2.
const PARTS: &str = "fn total<const M: usize>(x: [u8; M]) -> u8 { let sum = 0u8; for v in x { sum += v; } sum }
module Pair(in p: [Bit<u8>; 2], out q: Bit<u8> = 0) { }
digital for Pair { on init() { q <- total(p); } }
";

/// A design whose operating point the host prints.
struct RangeDesign;

impl RangeDesign {
    /// The values of `print` at the operating point of `Top` of `PARTS` and `text`.
    fn values(text: &str, print: &[&str]) -> Result<Vec<TableCell>, Failure> {
        let directory = tempfile::tempdir().expect("a directory");
        let file = directory.path().join("range_bounds.msl");
        std::fs::write(&file, format!("{PARTS}{text}")).expect("the design is written");
        let project = Project::file(&file)?;
        let print = print.iter().map(|name| name.to_string()).collect();
        let spec = project.request(None, &RequestOverrides { analysis: Some("op".into()), top: Some("Top".into()), print, ..RequestOverrides::default() })?;
        let table = Session::open(&project, &spec, &CompileCache::shared().settings())?.run(&mut Ignore)?;
        Ok(table.rows.iter().map(|row| row[1].clone()).collect())
    }

    /// Asserts that `print` of `text` are the integers `wanted`.
    fn assert_values(text: &str, print: &[&str], wanted: &[i128]) {
        let found = RangeDesign::values(text, print).unwrap_or_else(|failure| panic!("{text}\n{failure}"));
        assert_eq!(found, wanted.iter().map(|value| TableCell::Integer(*value)).collect::<Vec<_>>(), "{text}");
    }

    /// Asserts that `text` is refused with diagnostics of the code `code` and no other.
    fn assert_refused(text: &str, code: &str) {
        match RangeDesign::values(text, &[]) {
            Err(Failure::Diagnostics { found, .. }) => {
                let said: Vec<String> = found.iter().map(|found| format!("{} {}", found.diagnostic.code, found.diagnostic.message)).collect();
                assert!(!said.is_empty() && said.iter().all(|line| line.starts_with(code)), "{text}\nwanted {code}: {said:?}");
            }
            Err(failure) => panic!("{text}\n{code}, found {failure}"),
            Ok(found) => panic!("{text}\n{code}, found {found:?}"),
        }
    }
}

/// A module that adds the elements of `[1, 2, 3, 4]` in the range `range`, over its param `n`, placed with `n` as 2 and as `other`.
struct Slices;

impl Slices {
    fn of(range: &str, other: u8) -> String {
        format!(
            "module Slice(out y: Bit<u8> = 0) {{ n: usize = 2; signal b: [Bit<u8>; 4] = [1, 2, 3, 4]; }}
digital for Slice {{ on init() {{ let part = b[{range}]; y <- total(part); }} }}
module Top() {{ signal first: Bit<u8>; signal second: Bit<u8>; let a = Slice(first); let c = Slice(second) {{ n: {other} }}; }}"
        )
    }
}

#[test]
fn a_param_bounds_a_range_of_each_instance() {
    for (range, first, second) in [
        // [2] and [2, 3]
        ("1..n", 2, 5),
        // [2, 3] and [2, 3, 4]
        ("1..=n", 5, 9),
        // [1, 2] and [1, 2, 3]
        ("..n", 3, 6),
        // [3, 4] and [4]
        ("n..", 7, 4),
        // [2, 3] and [3, 4]
        ("n - 1..n + 1", 5, 7),
    ] {
        RangeDesign::assert_values(&Slices::of(range, 3), &["first", "second"], &[first, second]);
    }
}

#[test]
fn a_const_parameter_bounds_a_range() {
    // `last` of [1, 2, 3] with N = 3 is [2, 3]; `head::<2>` of [1, 2, 3, 4] is [1, 2]; `tail::<3>` of it is [4]
    let functions = "fn last<const N: usize>(b: [u8; N]) -> u8 { total(b[1..N]) }
fn head<const N: usize>(b: [u8; 4]) -> [u8; N] { b[..N] }
fn tail<const N: usize>(b: [u8; 4]) -> u8 { total(b[N..]) }
";
    let top = "module Top() { signal x: Bit<u8> = 0; signal y: Bit<u8> = 0; signal z: Bit<u8> = 0; }
digital for Top { on init() { x <- last([1u8, 2, 3]); y <- total(head::<2>([1u8, 2, 3, 4])); z <- tail::<3>([1u8, 2, 3, 4]); } }";
    RangeDesign::assert_values(&format!("{functions}{top}"), &["x", "y", "z"], &[5, 3, 4]);
}

#[test]
fn a_range_with_a_param_bound_connects_a_port_of_its_length() {
    let top = |n: u8| format!("module Top() {{ n: usize = {n}; signal b: [Bit<u8>; 4] = [1, 2, 3, 4]; signal q: Bit<u8>; let p = Pair(b[1..n], q); }}");
    RangeDesign::assert_values(&top(3), &["q"], &[5]);
    // [2] and [2, 3, 4] are no array of 2
    RangeDesign::assert_refused(&top(2), "E0180");
    RangeDesign::assert_refused(&top(4), "E0180");
}

#[test]
fn a_range_outside_its_array_is_refused_where_it_is_instantiated() {
    for (range, other) in [("1..n", 5), ("n..", 5), ("..n", 5), ("n..1", 0), ("3..n", 3)] {
        RangeDesign::assert_refused(&Slices::of(range, other), "E0104");
    }
    let head = "fn head<const N: usize>(b: [u8; 4]) -> u8 { total(b[1..N]) }\nmodule Top() { signal y: Bit<u8> = 0; }\n";
    for argument in [0, 9] {
        RangeDesign::assert_refused(&format!("{head}digital for Top {{ on init() {{ y <- head::<{argument}>([1u8, 2, 3, 4]); }} }}"), "E0104");
    }
}

#[test]
fn a_bound_the_run_computes_is_refused() {
    let top = "fn two(n: usize) -> u8 { let b = [1u8, 2, 3, 4]; let part = b[1..n]; part[0] }\nmodule Top() { signal y: Bit<u8> = 0; }\ndigital for Top { on init() { y <- two(2); } }";
    RangeDesign::assert_refused(top, "E0188");
}
