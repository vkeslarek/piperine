//! The complex numbers of `std::complex` in a run (Part VII §22.14): the operators and the methods of `Complex` on a
//! value computed at run time (the potential of a node a source holds at 2 V) and on one the elaborator folds (a param of
//! 2), and the four functions of a complex matrix. Every operand is chosen so that the arithmetic is exact in `f64`, and the
//! iterative square root and the Taylor exponential are read against their closed forms within 1e-12.

use std::cell::RefCell;
use std::rc::Rc;

use piperine_api::{ApiProject, RequestOverrides, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// `C` and a source of 2 V on its node. The body of `C` binds, as `f64` lets the host reads, the parts of complex values
/// computed from `x = v(a)` (run time) and from the param `k` (folded): `z = x + j`, `w = 1 - j`.
const SOURCE: &str = "pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }
analog for Vsource { v(p, n) +> dc; }
fn real(x: f64) -> Complex { Complex::new(x, 0.0) }
pub module C(a: Electrical) {
    k: f64 = 2.0;
    let x = v(a);
    let z = Complex::new(x, 1.0);
    let w = Complex::new(1.0, -1.0);
    let sum_re = (z + w).re;
    let difference_im = (z - w).im;
    let product_re = (z * w).re;
    let product_im = (z * w).im;
    let quotient_re = (z / w).re;
    let quotient_im = (z / w).im;
    let negated_re = (-z).re;
    let conjugate_im = z.conj().im;
    let modulus = Complex::new(1.5 * x, 2.0 * x).abs();
    let argument = Complex::new(0.0, x).arg();
    let scaled_im = z.scale(3.0).im;
    let root_re = Complex::new(1.5 * x, 2.0 * x).sqrt().re;
    let root_im = Complex::new(1.5 * x, 2.0 * x).sqrt().im;
    let negative_root_im = Complex::new(-2.0 * x, 0.0).sqrt().im;
    let logarithm_im = Complex::new(-0.5 * x, 0.0).ln().im;
    let logarithm_re = Complex::new(-0.5 * x, 0.0).ln().re;
    let exponential_re = Complex::new(0.0, 0.0).exp().re;
    let polar_re = Complex::from_polar(x, 0.0).re;
    let folded_product_im = (Complex::new(k, 1.0) * w).im;
    let upper = [[real(1.0), real(x)], [real(0.0), real(1.0)]];
    let inverse = match matrix_inverse(upper) {
        Some(found) => found,
        None => upper,
    };
    let inverse_01 = inverse[0][1].re;
    let identity_01 = matrix_product(upper, inverse)[0][1].re;
    let folded_upper = [[real(1.0), real(k)], [real(0.0), real(1.0)]];
    let folded_inverse_01 = match matrix_inverse(folded_upper) {
        Some(found) => found[0][1].re,
        None => 0.0,
    };
    let singular = match matrix_inverse([[real(1.0), real(x)], [real(2.0), real(2.0 * x)]]) {
        Some(_) => 1.0,
        None => 0.0,
    };
    let square = [[real(2.5 * x), real(2.0 * x)], [real(2.0 * x), real(2.5 * x)]];
    let root = match matrix_square_root(square) {
        Some(found) => found,
        None => square,
    };
    let root_00 = root[0][0].re;
    let root_01 = root[0][1].re;
    let rotation = matrix_exponential([[real(0.0), real(-0.5 * x)], [real(0.5 * x), real(0.0)]]);
    let rotation_00 = rotation[0][0].re;
    let rotation_10 = rotation[1][0].re;
}
analog for C {
    i(a) +> 1.0e-3 * v(a);
}
module Top() {
    signal a: Electrical;
    let v1 = Vsource(a, gnd) { dc: 2.0 };
    let c = C(a);
}
";

/// The runs of `SOURCE`.
struct ComplexRun;

impl ComplexRun {
    /// The values `op` gives the operating-point variables `names` of `Top.c`, in order, each a real.
    fn operating_point(names: &[&str]) -> Vec<f64> {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("complex.msl");
        std::fs::write(&file, SOURCE).expect("write");
        let project = ApiProject::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let print = names.iter().map(|name| format!("Top.c.{name}")).collect();
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), print, ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        let table: Table = session.run(Rc::new(RefCell::new(Ignore))).unwrap_or_else(|f| panic!("{f}"));
        table.rows.iter().map(|row| ComplexRun::real(&row[1])).collect()
    }

    /// The real a cell holds.
    fn real(cell: &TableCell) -> f64 {
        match cell {
            TableCell::Real(value) => *value,
            other => panic!("a real, not {other:?}"),
        }
    }
}

#[test]
fn sm27_ac2_operators_and_methods_are_complex_arithmetic() {
    // SM-27 AC 2: with z = 2 + j and w = 1 - j: z + w = 3, z - w = 1 + 2j, z w = 3 - j, z / w = 0.5 + 1.5j, -z = -2 - j,
    // conj z = 2 - j, |3 + 4j| = 5 (from 1.5 x, 2 x), arg(2j) = pi / 2, 3 z = 6 + 3j, sqrt(3 + 4j) = 2 + j, sqrt(-4) = 2j,
    // ln(-1) = j pi, e^0 = 1, from_polar(2, 0) = 2, and (k + j) w = 3 - j with the param k = 2 folded
    let names = [
        "sum_re", "difference_im", "product_re", "product_im", "quotient_re", "quotient_im", "negated_re", "conjugate_im", "modulus", "argument", "scaled_im",
        "root_re", "root_im", "negative_root_im", "logarithm_im", "logarithm_re", "exponential_re", "polar_re", "folded_product_im",
    ];
    let expected = [3.0, 2.0, 3.0, -1.0, 0.5, 1.5, -2.0, -1.0, 5.0, std::f64::consts::FRAC_PI_2, 3.0, 2.0, 1.0, 2.0, std::f64::consts::PI, 0.0, 1.0, 2.0, -1.0];
    let found = ComplexRun::operating_point(&names);
    let pairs: Vec<(&str, f64, f64)> = names.iter().zip(found).zip(expected).map(|((name, found), expected)| (*name, found, expected)).collect();
    for (name, found, expected) in pairs {
        assert_eq!(found, expected, "{name}");
    }
}

#[test]
fn sm27_ac3_matrix_functions_give_their_closed_forms() {
    // SM-27 AC 3: [[1, 2], [0, 1]]^-1 = [[1, -2], [0, 1]], at run time and folded from the param, and its product with the
    // matrix is the identity; a singular matrix has no inverse; the root of [[5, 4], [4, 5]] is [[2, 1], [1, 2]]; the
    // exponential of [[0, -1], [1, 0]] is the rotation by 1 radian
    let names = ["inverse_01", "identity_01", "folded_inverse_01", "singular"];
    assert_eq!(ComplexRun::operating_point(&names), [-2.0, 0.0, -2.0, 0.0]);
    let names = ["root_00", "root_01", "rotation_00", "rotation_10"];
    let expected = [2.0, 1.0, 1.0_f64.cos(), 1.0_f64.sin()];
    let found = ComplexRun::operating_point(&names);
    for ((name, found), expected) in names.iter().zip(found).zip(expected) {
        assert!((found - expected).abs() <= 1e-12, "{name}: {found}, wanted {expected}");
    }
}
