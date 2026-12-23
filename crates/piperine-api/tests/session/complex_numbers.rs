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
        Self::operating_point_of(SOURCE, names)
    }

    /// The values `op` gives the operating-point variables `names` of `Top.c` of the design `source`, in order, each a real.
    fn operating_point_of(source: &str, names: &[&str]) -> Vec<f64> {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("complex.msl");
        std::fs::write(&file, source).expect("write");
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

/// The matrices whose eigenvalues stand near the cut of the square root, or whose entries stand near the ends of the range
/// of `f64`, read at `x = v(a) = 2`: the run computes each, and no value of it folds.
const HARD: &str = "pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }
analog for Vsource { v(p, n) +> dc; }
fn number(re: f64, im: f64) -> Complex { Complex::new(re, im) }
fn root_of(m: [[Complex; 2]; 2]) -> [[Complex; 2]; 2] {
    match matrix_square_root(m) { Some(found) => found, None => [[number(0.0, 0.0); 2]; 2] }
}
fn inverse_of(m: [[Complex; 2]; 2]) -> [[Complex; 2]; 2] {
    match matrix_inverse(m) { Some(found) => found, None => [[number(0.0, 0.0); 2]; 2] }
}
fn has_inverse(m: [[Complex; 2]; 2]) -> f64 { match matrix_inverse(m) { Some(_) => 1.0, None => 0.0 } }
pub module C(a: Electrical) {
    let h = 0.5 * v(a);
    let small = number(-h, 1.0e-8).sqrt().re;
    let small_too = number(-h, 1.0e-6).sqrt().re;
    let small_im = number(h, 1.0e-10).sqrt().im;
    let split = root_of([[number(-2.0 * v(a), 0.5 * h), number(0.0, 0.0)], [number(0.0, 0.0), number(0.0, -h)]]);
    let split_00_re = split[0][0].re;
    let split_00_im = split[0][0].im;
    let split_11_re = split[1][1].re;
    let split_11_im = split[1][1].im;
    let turned = root_of([[number(-5.0 * v(a), 0.0), number(0.1 * h, 0.0)], [number(-0.1 * h, 0.0), number(-5.0 * v(a), 0.0)]]);
    let turned_00_re = turned[0][0].re;
    let turned_00_im = turned[0][0].im;
    let turned_01_re = turned[0][1].re;
    let turned_01_im = turned[0][1].im;
    let turned_10_re = turned[1][0].re;
    let coupled = root_of([[number(-2.0 * v(a), 0.001), number(h, 0.0)], [number(0.0, 0.0), number(-2.0 * v(a), -0.001)]]);
    let coupled_00_re = coupled[0][0].re;
    let coupled_00_im = coupled[0][0].im;
    let coupled_01_re = coupled[0][1].re;
    let dense = root_of([[number(-3.5 * v(a), 0.25), number(v(a), 0.0)], [number(1.5 * h, 0.0), number(-3.0 * v(a), -0.125)]]);
    let dense_00_re = dense[0][0].re;
    let dense_00_im = dense[0][0].im;
    let dense_01_im = dense[0][1].im;
    let dense_10_re = dense[1][0].re;
    let dense_11_re = dense[1][1].re;
    let tiny = inverse_of([[number(0.5e-200 * v(a), 0.0), number(0.0, 0.0)], [number(0.0, 0.0), number(0.5e-200 * v(a), 0.0)]]);
    let tiny_00 = tiny[0][0].re;
    let tiny_01 = tiny[0][1].re;
    let huge = inverse_of([[number(0.5e200 * v(a), 0.0), number(0.0, 0.0)], [number(0.0, 0.0), number(0.5e200 * v(a), 0.0)]]);
    let huge_11 = huge[1][1].re;
    let spread = inverse_of([[number(0.5e200 * v(a), 0.0), number(0.0, 0.0)], [number(0.0, 0.0), number(0.5e-200 * v(a), 0.0)]]);
    let spread_00 = spread[0][0].re;
    let spread_11 = spread[1][1].re;
    let edge = inverse_of([[number(0.5e308 * v(a), 0.5e308 * v(a)), number(0.0, 0.0)], [number(0.0, 0.0), number(h, 0.0)]]);
    let edge_re = edge[0][0].re;
    let edge_im = edge[0][0].im;
    let beyond = has_inverse([[number(0.5e-310 * v(a), 0.0), number(0.0, 0.0)], [number(0.0, 0.0), number(h, 0.0)]]);
    let by_zero = (number(h, 0.0) / number(0.0, 0.0)).re;
    let by_zero_im = (number(h, 0.0) / number(0.0, 0.0)).im;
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

/// Whether `found` is `expected` within 1e-12 of its magnitude.
struct Close;

impl Close {
    /// Asserts each of `expected`, a name and the value it is wanted at, against the run of `HARD`.
    fn check(expected: &[(&str, f64)]) {
        let names: Vec<&str> = expected.iter().map(|(name, _)| *name).collect();
        let found = ComplexRun::operating_point_of(HARD, &names);
        for ((name, expected), found) in expected.iter().zip(found) {
            assert!((found - expected).abs() <= 1e-12 * expected.abs(), "{name}: {found:e}, wanted {expected:e}");
        }
    }
}

#[test]
fn sm27_the_square_root_of_a_complex_number_keeps_its_small_part() {
    // Expected values from 60-digit decimal arithmetic over the doubles the source writes:
    // sqrt(-1 + 1e-8j) = (5e-09, 1.0), sqrt(-1 + 1e-6j) = (4.999999999999375e-07, 1.000000000000125),
    // sqrt(1 + 1e-10j) = (1.0, 5e-11)
    Close::check(&[("small", 5e-09), ("small_too", 4.999999999999375e-07), ("small_im", 5e-11)]);
}

#[test]
fn sm27_the_square_root_of_a_matrix_has_eigenvalues_of_positive_real_part() {
    // Expected values from 60-digit decimal arithmetic, `(M + r1 r2 I) / (r1 + r2)` with r1 and r2 the principal roots of
    // the two eigenvalues:
    // diag(-4 + 0.5j, -j): (0.12475751309896095, 2.003887331432243) and (0.7071067811865476, -0.7071067811865476)
    // [[-10, 0.1], [-0.1, -10]]: real, [[0.01581119066713448, 3.1623171874039318], [-3.1623171874039318, 0.01581119066713448]]
    Close::check(&[
        ("split_00_re", 0.12475751309896095),
        ("split_00_im", 2.003887331432243),
        ("split_11_re", 0.7071067811865476),
        ("split_11_im", -0.7071067811865476),
    ]);
    Close::check(&[("turned_00_re", 0.01581119066713448), ("turned_01_re", 3.1623171874039318), ("turned_10_re", -3.1623171874039318)]);
    let imaginary = ComplexRun::operating_point_of(HARD, &["turned_00_im", "turned_01_im"]);
    assert!(imaginary.iter().all(|part| part.abs() <= 1e-12), "{imaginary:?}");
    // [[-4 + 0.001j, 1], [0, -4 - 0.001j]], a root on each side of the cut: (0.00024999999804687506, 2.0000000156249995)
    // and (2000.0000156249996, 0.0) above the diagonal
    Close::check(&[("coupled_00_re", 0.00024999999804687506), ("coupled_00_im", 2.0000000156249995), ("coupled_01_re", 2000.0000156249996)]);
    // [[-7 + 0.25j, 2], [1.5, -6 - 0.125j]]
    Close::check(&[
        ("dense_00_re", 0.047837678902290244),
        ("dense_00_im", 2.6238577176236944),
        ("dense_01_im", -0.39608317779494795),
        ("dense_10_re", 0.0013109947861690502),
        ("dense_11_re", -0.025553920410149793),
    ]);
}

#[test]
fn sm27_the_inverse_stays_in_range_where_its_entries_are() {
    // diag(1e-200) and diag(1e200) invert to diag(1e200) and diag(1e-200), a matrix of both to both, and
    // 1 / (1e308 (1 + j)) = (5e-309, -5e-309) (60-digit decimal arithmetic); 1 / 1e-310 is beyond `f64`: no inverse
    Close::check(&[("tiny_00", 1e200), ("huge_11", 1e-200), ("spread_00", 1e-200), ("spread_11", 1e200)]);
    Close::check(&[("edge_re", 5e-309), ("edge_im", -5e-309)]);
    assert_eq!(ComplexRun::operating_point_of(HARD, &["tiny_01", "beyond"]), [0.0, 0.0]);
}

/// Matrices whose eigenvalues stand on the cut of the square root, read at `x = v(a) = 2`: the `Z Y` of lossless lines
/// (`Z = j x L`, `Y = j x C`, so `Z Y = -x^2 L C`), one negative number, and matrices with an eigenvalue 0.
const CUT: &str = "pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }
analog for Vsource { v(p, n) +> dc; }
fn number(re: f64, im: f64) -> Complex { Complex::new(re, im) }
fn reactance<const N: usize>(m: [[f64; N]; N], w: f64) -> [[Complex; N]; N] {
    let result = [[number(0.0, 0.0); N]; N];
    for i in 0..N {
        for j in 0..N {
            result[i][j] = number(0.0, w * m[i][j]);
        }
    }
    result
}
fn line_root<const N: usize>(l: [[f64; N]; N], c: [[f64; N]; N], w: f64) -> [[Complex; N]; N] {
    match matrix_square_root(matrix_product(reactance(l, w), reactance(c, w))) {
        Some(found) => found,
        None => [[number(0.0, 0.0); N]; N],
    }
}
fn has_root(m: [[Complex; 2]; 2]) -> f64 { match matrix_square_root(m) { Some(_) => 1.0, None => 0.0 } }
pub module C(a: Electrical) {
    let h = 0.5 * v(a);
    let two = line_root([[4.5 * h, 5.0 * h], [2.5 * h, 9.5 * h]], [[h, 0.0], [0.0, h]], v(a));
    let two_00 = two[0][0].im;
    let two_01 = two[0][1].im;
    let two_10 = two[1][0].im;
    let two_11 = two[1][1].im;
    let two_real = two[0][0].re.abs() + two[0][1].re.abs() + two[1][0].re.abs() + two[1][1].re.abs();
    let three = line_root([[10.0 * h, 6.0 * h, h], [6.0 * h, 11.0 * h, 6.0 * h], [h, 6.0 * h, 10.0 * h]], [[h, 0.0, 0.0], [0.0, h, 0.0], [0.0, 0.0, h]], v(a));
    let three_00 = three[0][0].im;
    let three_01 = three[0][1].im;
    let three_02 = three[0][2].im;
    let three_11 = three[1][1].im;
    let three_12 = three[1][2].im;
    let three_20 = three[2][0].im;
    let three_22 = three[2][2].im;
    let three_real = three[0][0].re.abs() + three[0][1].re.abs() + three[1][1].re.abs() + three[2][2].re.abs();
    let same = line_root([[2.0 * h, h, 0.0], [h, 2.0 * h, h], [0.0, h, 2.0 * h]], [[0.075 * h, -0.05 * h, 0.025 * h], [-0.05 * h, 0.1 * h, -0.05 * h], [0.025 * h, -0.05 * h, 0.075 * h]], v(a));
    let same_00 = same[0][0].im;
    let same_11 = same[1][1].im;
    let same_22 = same[2][2].im;
    let same_off = same[0][1].abs() + same[0][2].abs() + same[1][0].abs() + same[1][2].abs() + same[2][0].abs() + same[2][1].abs();
    let negative = number(-v(a) * v(a), 0.0);
    let one = match matrix_square_root([[negative]]) { Some(found) => found[0][0], None => number(0.0, 0.0) };
    let one_re = one.re;
    let one_im = one.im;
    let scalar_re = negative.sqrt().re;
    let scalar_im = negative.sqrt().im;
    let below = match matrix_square_root([[number(-v(a) * v(a), -0.0 * h)]]) { Some(found) => found[0][0].im, None => 0.0 };
    let jordan = has_root([[number(0.0, 0.0), number(h, 0.0)], [number(0.0, 0.0), number(0.0, 0.0)]]);
    let nilpotent = has_root([[number(h, 0.0), number(h, 0.0)], [number(-h, 0.0), number(-h, 0.0)]]);
    let semisimple = match matrix_square_root([[number(0.0, 0.0), number(0.0, 0.0)], [number(0.0, 0.0), number(2.0 * v(a), 0.0)]]) {
        Some(found) => found[1][1].re + found[0][0].abs() + found[0][1].abs() + found[1][0].abs(),
        None => 0.0,
    };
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

/// The values of `CUT` against closed forms.
struct OnTheCut;

impl OnTheCut {
    /// Asserts each of `expected`, a name and the value it is wanted at, within 1e-12 of `scale`.
    fn check(scale: f64, expected: &[(&str, f64)]) {
        let names: Vec<&str> = expected.iter().map(|(name, _)| *name).collect();
        let found = ComplexRun::operating_point_of(CUT, &names);
        for ((name, expected), found) in expected.iter().zip(found) {
            assert!((found - expected).abs() <= 1e-12 * scale, "{name}: {found:e}, wanted {expected:e}");
        }
    }
}

#[test]
fn sm27_the_square_root_of_a_lossless_lines_impedance_admittance_product_is_imaginary() {
    // at x = 2 the root of `-x^2 L C` is `j x sqrt(L C)`: two lines with L C = R^2, R = [[2, 1], [0.5, 3]]; three with
    // R = [[3, 1, 0], [1, 3, 1], [0, 1, 3]]; three homogeneous ones, L C = 0.1 I, all three eigenvalues equal
    OnTheCut::check(6.0, &[("two_00", 4.0), ("two_01", 2.0), ("two_10", 1.0), ("two_11", 6.0), ("two_real", 0.0)]);
    OnTheCut::check(6.0, &[("three_00", 6.0), ("three_01", 2.0), ("three_02", 0.0), ("three_11", 6.0), ("three_12", 2.0), ("three_20", 0.0), ("three_22", 6.0), ("three_real", 0.0)]);
    let root = 2.0 * 0.1_f64.sqrt();
    OnTheCut::check(root, &[("same_00", root), ("same_11", root), ("same_22", root), ("same_off", 0.0)]);
}

#[test]
fn sm27_the_square_root_on_the_cut_is_the_scalar_one_and_a_defective_zero_has_none() {
    // a 1x1 of -4 is `Complex.sqrt` of -4, 2j, and so is one whose imaginary part is -0.0; [[0, 1], [0, 0]] and
    // [[1, 1], [-1, -1]] square to 0 and have no square root; diag(0, 4) has diag(0, 2)
    let found = ComplexRun::operating_point_of(CUT, &["one_re", "one_im", "scalar_re", "scalar_im", "below", "jordan", "nilpotent", "semisimple"]);
    assert_eq!(found, [0.0, 2.0, 0.0, 2.0, 2.0, 0.0, 0.0, 2.0]);
}
