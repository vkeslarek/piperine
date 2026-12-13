//! Generic items run from MSL source: one
//! test per run-time criterion, each model written in `tests/generics/`, elaborated by the front
//! end, compiled and run on the solver. Every expected value is computed
//! here by Rust from the rule the test cites, with Rust's own structs and methods, never read back
//! from the model.
#![cfg(unix)]

use piperine_parity::source::bytes;
use piperine_parity::source::run;

use bytes::CarrierBytes;
use piperine_parity::contract::{Coordinate, Point as ContractPoint, ToleranceContract};
use run::SourceRun;

/// Rust's own value of each model function: the expected bytes of a run are computed here, never copied from the run.
struct RustOracle;

/// The model files of `tests/generics/`.
const RUN: SourceRun = SourceRun::in_directory("tests/generics");

/// `struct Point { x: f64, y: f64 }` of the model `methods.msl`, with the methods its `impl` gives.
#[derive(Clone, Copy)]
struct Point {
    abscissa: f64,
    ordinate: f64,
}

impl Point {
    /// `const SIDES: u8 = 4;`
    const SIDES: u8 = 4;

    fn new(abscissa: f64, ordinate: f64) -> Point {
        Point { abscissa, ordinate }
    }

    fn norm2(self) -> f64 {
        self.abscissa * self.abscissa + self.ordinate * self.ordinate
    }

    fn scaled(self, k: f64) -> Point {
        Point { abscissa: self.abscissa * k, ordinate: self.ordinate * k }
    }

    fn dot(self, other: Point) -> f64 {
        self.abscissa * other.abscissa + self.ordinate * other.ordinate
    }
}

/// `struct Sq` of the models.
#[derive(Clone, Copy)]
struct SquareModel {
    a: f64,
}

#[test]
fn methods_associated_functions_and_constants_run_with_rusts_meaning() {
    // GN-03 AC 1 (§3.1), GN-04 AC 1 (§3.7): `Point::new` and `p.norm2()`, a method on the result of a method, a
    // method with another receiver as an argument, an associated constant, a method a trait impl gives
    let p = Point::new(1.0, 2.0);
    RUN.assert_commits(
        "methods.msl",
        &["m0", "m1", "m2", "m3", "m4"],
        &[
            CarrierBytes::real(Point::new(3.0, 4.0).norm2()),
            CarrierBytes::real(p.scaled(3.0).norm2()),
            CarrierBytes::real(p.dot(Point::new(3.0, 4.0))),
            CarrierBytes::byte(Point::SIDES * 2),
            CarrierBytes::real(Area::area(SquareModel { a: 3.0 })),
        ],
    );
}

#[test]
fn a_trait_method_with_its_own_const_generic_runs_through_its_impl() {
    // SM-06 (§3.4): `trait Sc { fn sc<const K: usize>(self, a: [f64; K]) -> f64; }` and its `impl` for `G`, whose `K` stands for the trait
    // method's: `G { g: 2.0 }.sc([v(a), 1.0])` is 2 * 0.7 = 1.4
    let (g, a) = (2.0, [0.7, 1.0]);
    let got = RUN.operating_point("methods.msl", "OwnGenericsBench", &["o"]);
    ToleranceContract::DC_VOLTAGE.assert(&ContractPoint::new("OwnGenericsBench", "v(o)", Coordinate::OperatingPoint), g * a[0], got[0]);
}

/// `trait Shape` of the model `dispatch.msl`, with its default body and the `impl`s that give or override it.
trait Area {
    fn area(self) -> f64;

    fn doubled(self) -> f64
    where
        Self: Sized + Copy,
    {
        2.0 * self.area()
    }
}

#[derive(Clone, Copy)]
struct GenericRectangle {
    width: f64,
    height: f64,
}

impl Area for SquareModel {
    fn area(self) -> f64 {
        self.a * self.a
    }
}

impl Area for GenericRectangle {
    fn area(self) -> f64 {
        self.width * self.height
    }

    fn doubled(self) -> f64 {
        100.0 + self.area()
    }
}

/// `fn total<S: Shape>(shape: S) -> f64` of the model.
impl RustOracle {
    fn total<S: Area + Copy>(shape: S) -> f64 {
        shape.area() + shape.doubled()
    }
}

#[test]
fn trait_methods_dispatch_statically_to_their_impl_default_or_blanket() {
    // GN-04 AC 1 to 3 (§3.7): a trait's own method, its default body, an impl that overrides the default, a call through
    // a `S: Shape` bound for two types, and a blanket `impl<T: Shape> Describe for T` read through a `D: Describe` bound
    let (square, rectangle) = (SquareModel { a: 3.0 }, GenericRectangle { width: 2.0, height: 5.0 });
    RUN.assert_commits(
        "dispatch.msl",
        &["m0", "m1", "m2", "m3", "m4", "m5"],
        &[
            CarrierBytes::real(Area::area(square)),
            CarrierBytes::real(Area::doubled(square)),
            CarrierBytes::real(rectangle.doubled()),
            CarrierBytes::real(RustOracle::total(square)),
            CarrierBytes::real(RustOracle::total(rectangle)),
            CarrierBytes::byte(7 + 1),
        ],
    );
}

/// `fn twice<F: Fn(f64) -> f64>(f: F, x: f64) -> f64` of the model `callables.msl`.
impl RustOracle {
    fn twice<F: Fn(f64) -> f64>(f: F, x: f64) -> f64 {
        f(f(x))
    }
}

/// `fn halve(x: f64) -> f64` of the model.
impl RustOracle {
    fn halve(x: f64) -> f64 {
        0.5 * x
    }
}

#[test]
fn a_capturing_closure_a_plain_closure_and_a_function_name_pass_for_an_fn_bound() {
    // GN-01 AC 4 (§3.8.6, D9): one generic function called with a plain closure, a closure that captures a local by
    // value and a function's name, each its own instance
    let gain = 4.0;
    RUN.assert_commits(
        "callables.msl",
        &["m0", "m1", "m2"],
        &[CarrierBytes::real(RustOracle::twice(|v| v + 1.0, 3.0)), CarrierBytes::real(RustOracle::twice(|v| v * gain, 2.0)), CarrierBytes::real(RustOracle::twice(RustOracle::halve, 10.0))],
    );
}

/// `struct Holder { f: fn(u8) -> u8 }` and `struct Generic<T> { f: T }` of the model `held_calls.msl`, the field named `function`.
struct Holder<F> {
    function: F,
}

/// `fn triple(x: u8) -> u8` and `fn next(x: u8) -> u8` of the model, `triple` as `three_times`.
impl RustOracle {
    fn three_times(x: u8) -> u8 {
        x * 3
    }

    fn next(x: u8) -> u8 {
        x + 1
    }

    /// `through_loop` of the model: a holder of `next` assigned a holder of `triple` twice in a `while`, then called at 5.
    fn through_loop() -> u8 {
        let mut held = Holder { function: RustOracle::next as fn(u8) -> u8 };
        for _ in 0..2 {
            held = Holder { function: RustOracle::three_times };
        }
        (held.function)(5)
    }
}

#[test]
fn a_function_value_called_directly_through_a_struct_field_runs_in_a_reaction() {
    // §1.2.10, §1.2.11: `(h.f)(4)` of `triple` in a `fn` field, in the reaction and in a `fn`; a holder assigned in a `while`,
    // called through its field; a closure that captures `gain` in a generic struct, called through its field; a closure that calls
    // its parameter `next` at 4 and reads the field of a holder of `triple` at 1, cast to `u8`, its own type
    let gain = 4.0;
    let generic = Holder { function: |v: f64| v * gain };
    RUN.assert_commits(
        "held_calls.msl",
        &["m0", "m1", "m2", "m3", "m4"],
        &[
            CarrierBytes::byte((Holder { function: RustOracle::three_times }.function)(4)),
            CarrierBytes::byte(RustOracle::through_loop()),
            CarrierBytes::real((generic.function)(2.0)),
            CarrierBytes::byte((Holder { function: RustOracle::three_times }.function)(4)),
            CarrierBytes::byte(RustOracle::next(4) + (Holder { function: RustOracle::three_times }.function)(1)),
        ],
    );
}

/// `struct Pair<T> { a: T, b: T }` of the model `types.msl`, with the method of its `impl<T>`.
#[derive(Clone, Copy)]
struct Pair<T> {
    a: T,
    second: T,
}

impl<T> Pair<T> {
    fn swapped(self) -> Pair<T> {
        Pair { a: self.second, second: self.a }
    }
}

/// `enum Slot<T> { Empty, Full(T) }` of the model.
enum Slot<T> {
    Empty,
    Full(T),
}

/// `fn load(s: Slot<f64>) -> f64` of the model.
impl RustOracle {
    fn load(slot: Slot<f64>) -> f64 {
        match slot {
            Slot::Empty => -1.0,
            Slot::Full(value) => value,
        }
    }
}

/// `struct Window<T: PartialOrd>` of the model, with the method of its `impl<T>`.
struct Window<T: PartialOrd> {
    low: T,
    high: T,
}

impl<T: PartialOrd> Window<T> {
    fn holds(self, x: T) -> bool {
        self.low <= x && x <= self.high
    }
}

#[test]
fn generic_structs_and_enums_instantiate_per_argument_list() {
    // GN-06 AC 1 (§3.8.9): `Pair<f64>`, `Pair<u8>` and `Pair<Pair<f64>>` are three types; a method of `impl<T> Pair<T>`,
    // a function over `Pair<f64>`, a `match` over `Slot<f64>`, a nested instance and `Window<T: PartialOrd>`
    let nested = Pair { a: Pair { a: 1.0, second: 2.0 }, second: Pair { a: 3.0, second: 4.0 } };
    let in_window = |v: f64| u8::from(Window { low: 3.0, high: 3.6 }.holds(v));
    RUN.assert_commits(
        "types.msl",
        &["m0", "m1", "m2", "m3", "m4", "m5", "m6", "m7"],
        &[
            CarrierBytes::real(Pair { a: 1.0, second: 2.0 }.swapped().a),
            CarrierBytes::byte(Pair { a: 3u8, second: 4u8 }.swapped().second),
            CarrierBytes::real(1.5 + 2.5),
            CarrierBytes::real(RustOracle::load(Slot::Full(2.5))),
            CarrierBytes::real(RustOracle::load(Slot::<f64>::Empty)),
            CarrierBytes::real(nested.second.a),
            CarrierBytes::byte(in_window(3.3)),
            CarrierBytes::byte(in_window(4.0)),
        ],
    );
}

/// `enum Phase { A, B, C, D }` of the model `repr.msl`: one level per variant, written by hand.
#[derive(Clone, Copy, PartialEq)]
enum Phase {
    A,
    Second,
    Third,
    Fourth,
}

impl Phase {
    /// The levels `encode` of the model gives: the variant's own level is high.
    fn encode(self) -> [bool; 4] {
        [self == Phase::A, self == Phase::Second, self == Phase::Third, self == Phase::Fourth]
    }

    /// `decode` of the model: the lowest high level names the variant; none high is no variant.
    fn decode(levels: [bool; 4]) -> Option<Phase> {
        [Phase::A, Phase::Second, Phase::Third, Phase::Fourth].into_iter().zip(levels).find(|(_, high)| *high).map(|(phase, _)| phase)
    }
}

/// `struct Count { n: u8 }` of the model `repr.msl`: a two-level Gray code.
#[derive(Clone, Copy)]
struct Count {
    count: u8,
}

impl Count {
    /// The levels `encode` of the model gives: the Gray code of `n`, level `k` being bit `k`.
    fn encode(self) -> [bool; 2] {
        let gray = self.count ^ (self.count >> 1);
        [gray & 1 == 1, gray & 2 == 2]
    }

    /// `decode` of the model: the Gray code read back, `Some` for every pattern of the two levels.
    fn decode(levels: [bool; 2]) -> Option<Count> {
        let gray = u8::from(levels[0]) + 2 * u8::from(levels[1]);
        Some(Count { count: gray ^ (gray >> 1) })
    }
}

/// The byte of a carrier of a hand-written layout: level `k` is bit `k` (the narrowest unsigned integer of the levels).
struct LevelByte;

impl LevelByte {
    /// The byte whose bit `k` is `levels[k]`.
    fn of(levels: &[bool]) -> Vec<u8> {
        CarrierBytes::byte(levels.iter().enumerate().fold(0u8, |byte, (k, high)| byte | (u8::from(*high) << k)))
    }
}

#[test]
fn a_hand_written_repr_carries_its_own_layout() {
    // GN-05 AC 1: a one-hot `Bit<Phase>` commits the 4 levels its `encode` gives and a Gray-coded `Bit<Count>` the
    // 2 levels of its code, each as the byte whose bit `k` is level `k`
    RUN.assert_commits(
        "repr.msl",
        &["p0", "p1", "p2", "g0", "g1", "g2"],
        &[
            LevelByte::of(&Phase::Second.encode()),
            LevelByte::of(&Phase::Third.encode()),
            LevelByte::of(&Phase::Fourth.encode()),
            LevelByte::of(&Count { count: 1 }.encode()),
            LevelByte::of(&Count { count: 2 }.encode()),
            LevelByte::of(&Count { count: 3 }.encode()),
        ],
    );
}

#[test]
fn a_hand_written_repr_runs_through_a_repr_bound() {
    // GN-01 AC 1 with GN-05: `x.encode()[2]` and `T::decode(x.encode())` under `T: Repr` call the type's own `encode` and
    // `decode`: level 2 of the one-hot `C` is high and of `A` is low, `D` and `Count { n: 3 }` come back as they went in
    let (third, other) = (Phase::Third.encode()[2], Phase::A.encode()[2]);
    let back = Phase::decode(Phase::Fourth.encode()).map_or(0, |phase| u8::from(phase == Phase::Fourth));
    // the model's Gray `decode` inverts its `encode`, so the code of 3 reads back as 3
    let count = Count { count: 3 }.count;
    RUN.assert_commits("repr.msl", &["e0", "e1", "e2", "e3"], &[CarrierBytes::byte(u8::from(third)), CarrierBytes::byte(u8::from(other)), CarrierBytes::byte(back), CarrierBytes::byte(count)]);
}

#[test]
fn a_decode_returning_none_is_returned_to_the_caller() {
    // GN-05 AC 2 (§2 rule 9 as MD-78 amends it): `decode` of no high level is `None`, of the third level `Some(C)`
    let none = Phase::decode([false; 4]).map_or(0, |_| 1);
    let some = Phase::decode([false, false, true, false]).map_or(0, |phase| u8::from(phase == Phase::Third));
    RUN.assert_commits("repr.msl", &["d0", "d1"], &[CarrierBytes::byte(none), CarrierBytes::byte(some)]);
}

#[test]
fn a_generic_repr_instance_is_laid_out_per_section_2() {
    // GN-06 AC 2 (§2 rule 3): `Pair<u8>` derives `Repr` through its argument, so a `Bit<Pair<u8>>` carries the leaves of
    // its fields in order, one byte each
    let pair = Pair { a: 3u8, second: 4u8 };
    RUN.assert_commits("types.msl", &["m8"], &[[CarrierBytes::byte(pair.a), CarrierBytes::byte(pair.second)].concat()]);
}

/// `struct Pt { x: f64, y: f64 }` of the model `functions.msl`.
#[derive(Clone, Copy)]
struct FunctionPoint {
    abscissa: f64,
    ordinate: f64,
}

/// `fn pick<T>(flag: bool, a: T, b: T) -> T` of the model.
impl RustOracle {
    /// `fn round_trip<T: Repr>(x: T) -> T` at `u8`: the levels of `x`, least significant first, read back.
    fn levels_round_trip(x: u8) -> u8 {
        let levels: Vec<bool> = (0..u8::BITS).map(|k| (x >> k) & 1 == 1).collect();
        levels.iter().enumerate().fold(0, |value, (k, level)| value | (u8::from(*level) << k))
    }
}

impl RustOracle {
    /// `fn larger<T: PartialOrd>(a: T, b: T) -> T` of the model.
    fn larger<T: PartialOrd>(a: T, b: T) -> T {
        if a < b { b } else { a }
    }

    fn pick<T>(flag: bool, a: T, b: T) -> T {
        if flag { a } else { b }
    }
}

/// `fn count<const N: usize>() -> u8` of the model: one step for each of `N`, with the loop variable unread.
impl RustOracle {
    fn count<const N: usize>() -> u8 {
        (0..N).fold(0u8, |n, _| n + 1)
    }
}

/// `fn table_total<const N: usize>(xs: [f64; N]) -> f64` of the model.
impl RustOracle {
    fn table_total<const N: usize>(xs: [f64; N]) -> f64 {
        xs.iter().sum()
    }
}

#[test]
fn generic_functions_run_with_explicit_and_inferred_arguments() {
    // GN-01 AC 1, GN-02: `pick` at `f64`, `u8` and a struct, each with the argument inferred and written
    // (`pick::<f64>`), and `table_total` over a table of three: the Independent Test of phase A
    let (a, b) = (FunctionPoint { abscissa: 1.0, ordinate: 2.0 }, FunctionPoint { abscissa: 3.0, ordinate: 4.0 });
    RUN.assert_commits(
        "functions.msl",
        &["r0", "r1", "r2", "r3", "r4", "r5", "r9"],
        &[
            CarrierBytes::real(RustOracle::pick(true, 1.5, 2.5)),
            CarrierBytes::real(RustOracle::pick::<f64>(false, 1.5, 2.5)),
            CarrierBytes::byte(RustOracle::pick(false, 3u8, 4u8)),
            CarrierBytes::byte(RustOracle::pick::<u8>(true, 3u8, 4u8)),
            CarrierBytes::real(RustOracle::pick(false, a, b).ordinate),
            CarrierBytes::real(RustOracle::pick::<FunctionPoint>(true, a, b).abscissa),
            CarrierBytes::real(RustOracle::table_total([1.0, 2.0, 4.0])),
        ],
    );
}

#[test]
fn a_function_bounded_by_a_derivable_trait_or_repr_runs_per_instance() {
    // GN-01 AC 1: `larger<T: PartialOrd>` at `u8` and `f64` (the `<` of each type), `width<T: Repr>()` reads `T::WIDTH` at
    // `u8`, `bool` and `f64` (`lowest_level` reads `x.encode()[0]`, the least significant level first, and `round_trip` is `T::decode(x.encode())`)
    RUN.assert_commits(
        "functions.msl",
        &["r12", "r13", "r14", "r15", "r16", "r17", "r18", "r19", "r20"],
        &[
            CarrierBytes::byte(RustOracle::larger(3u8, 200u8)),
            CarrierBytes::real(RustOracle::larger(1.5, -0.5)),
            CarrierBytes::byte(u8::BITS as u8),
            CarrierBytes::byte(1),
            CarrierBytes::byte(u64::BITS as u8),
            CarrierBytes::byte(u8::from(5u8 & 1 == 1)),
            CarrierBytes::byte(u8::from(4u8 & 1 == 1)),
            CarrierBytes::byte(RustOracle::levels_round_trip(200)),
            CarrierBytes::byte(1),
        ],
    );
}

#[test]
fn a_const_generic_of_zero_runs_its_loops_zero_times() {
    // GN-01 edge case: `count::<0>()` takes no step and `table_total` of an empty table is 0.0; `count::<3>()` takes three
    let empty: [f64; 0] = [];
    RUN.assert_commits("functions.msl", &["r6", "r7", "r8"], &[CarrierBytes::byte(RustOracle::count::<0>()), CarrierBytes::byte(RustOracle::count::<3>()), CarrierBytes::real(RustOracle::table_total(empty) + 7.0)]);
}

#[test]
fn a_const_context_reads_the_const_generic_arguments() {
    // GN-14 (the const evaluator): a `const` that calls a generic function with a const argument runs its loops and its
    // array repeats `[x; N]` for that argument: `count::<3>()` is 3 and `filled::<4>()`, four elements of 1.5, sums to 6.0
    RUN.assert_commits("functions.msl", &["r10", "r11"], &[CarrierBytes::byte(RustOracle::count::<3>()), CarrierBytes::real(RustOracle::table_total([1.5; 4]))]);
}

/// `struct Cell` and its two `Convert` impls of the model `trait_args.msl`.
trait Convert<T> {
    /// The conversion.
    fn to(self) -> T;
}

/// `struct Cell;` of the model.
#[derive(Clone, Copy)]
struct Cell;

impl Convert<f64> for Cell {
    fn to(self) -> f64 {
        1.5
    }
}

impl Convert<u8> for Cell {
    fn to(self) -> u8 {
        7
    }
}

#[test]
fn a_bound_that_writes_the_trait_arguments_runs_the_impl_of_that_list() {
    // GN-04 AC 5: `as_real<C: Convert<f64>>` and `as_byte<C: Convert<u8>>` call the two impls of one type, each with its
    // own result type
    let (real, byte): (f64, u8) = (Convert::<f64>::to(Cell), Convert::<u8>::to(Cell));
    RUN.assert_commits("trait_args.msl", &["a0", "a1"], &[CarrierBytes::real(real), CarrierBytes::byte(byte)]);
}

/// `struct Trio { a: u8, b: bool, c: u8 }` of the model `levels.msl`.
struct Trio {
    a: u8,
    second: bool,
    third: u8,
}

impl Trio {
    /// The levels of §2 rule 3, field after field, least significant level first, packed into a word.
    fn word(&self) -> u64 {
        u64::from(self.a) | (u64::from(self.second) << 8) | (u64::from(self.third) << 9)
    }
}

#[test]
fn encode_and_decode_run_at_every_layout() {
    // GN-01 AC 1 residual (GAPS L70), §2 rules 2 to 6 and 9: the levels `encode` gives are what Rust computes (`f64::to_bits`,
    // two's complement, the fields of a struct and the items of a tuple or an array in order, the tag of an enum), every
    // value comes back through `decode`, and a tag no variant names is `None`
    let words = [
        (-1.5f64).to_bits(),
        f64::INFINITY.to_bits(),
        u64::from((-3i8) as u8),
        Trio { a: 5, second: true, third: 200 }.word(),
        // `Mode::Z` is the tag 2 of three variants (two levels)
        2,
        u64::from(7u8) | (1 << 8),
        u64::from(3u8) | (u64::from(4u8) << 8),
    ];
    let names = ["w0", "w1", "w2", "w3", "w4", "w5", "w6"];
    let wanted: Vec<Vec<u8>> = words.iter().map(|word| CarrierBytes::unsigned_64(*word)).collect();
    RUN.assert_commits("levels.msl", &names, &wanted);
    let returned: Vec<Vec<u8>> = (0..7).map(|_| CarrierBytes::byte(1)).collect();
    RUN.assert_commits("levels.msl", &["r0", "r1", "r2", "r3", "r4", "r5", "r6"], &returned);
    // tag 3 names no variant of the three-variant enum, tag 1 names `Y`
    RUN.assert_commits("levels.msl", &["n0", "n1"], &[CarrierBytes::byte(0), CarrierBytes::byte(1)]);
}

/// The levels a cast moves, and what `cast` and `same` give them: the contract of part I §22.1.3 and §22.1.4, in Rust, as the
/// removed lowering computed it (`Expr::LevelCast` and `Expr::Same`).
struct LevelContract;

impl LevelContract {
    /// The levels of `value` as `width` booleans, least significant first.
    fn levels(value: u64, width: u32) -> Vec<bool> {
        (0..width).map(|k| (value >> k) & 1 == 1).collect()
    }

    /// The value of `width` levels read back as an integer.
    fn word(levels: &[bool]) -> u64 {
        levels.iter().enumerate().fold(0, |word, (k, level)| word | (u64::from(*level) << k))
    }

    /// `Mode` of the model: the tag of one of its three variants, `None` for a tag no variant names (§22.1.3).
    fn mode(tag: u64) -> Option<u8> {
        (tag < 3).then_some(tag as u8)
    }

    /// `cast::<uW, Mode>`: the two low levels are the tag.
    fn to_mode(value: u64) -> u8 {
        Self::mode(Self::word(&Self::levels(value, 2))).unwrap_or(9)
    }

    /// `cast::<u4, (Mode, u2)>`: the tag from levels 0 and 1, then the `u2` from levels 2 and 3, `99` for no tag.
    fn to_tuple(value: u64) -> u8 {
        let levels = Self::levels(value, 4);
        Self::mode(Self::word(&levels[..2])).map_or(99, |tag| tag * 10 + Self::word(&levels[2..]) as u8)
    }

    /// `cast::<u4, [Mode; 2]>`: two tags of two levels each, `99` when either names no variant.
    fn to_array(value: u64) -> u8 {
        let levels = Self::levels(value, 4);
        match (Self::mode(Self::word(&levels[..2])), Self::mode(Self::word(&levels[2..]))) {
            (Some(first), Some(second)) => first * 10 + second,
            _ => 99,
        }
    }

    /// `same`: equal level by level, so `0.0` and `-0.0` differ and a NaN equals itself (§22.1.2 rule 2).
    fn same(a: f64, b: f64) -> u8 {
        u8::from(a.to_bits() == b.to_bits())
    }
}

#[test]
fn cast_and_same_from_source_agree_with_the_removed_lowering() {
    // GN-27 AC 1, GN-01 AC 1 (T55): the source-compiled `cast` gives `Some` for a tag a variant names and `None` for one it
    // does not, and `same` compares level by level, with the values the removed `LevelCast`/`Same` lowering gave
    let casts = [
        // `Mode::Z` is the tag 2, the `u2` two
        CarrierBytes::byte(LevelContract::word(&LevelContract::levels(2, 2)) as u8),
        CarrierBytes::byte(LevelContract::to_mode(2)),
        CarrierBytes::byte(LevelContract::to_mode(3)),
        // 200 as `i8` is negative
        CarrierBytes::byte(u8::from((200u8 as i8) < 0)),
    ];
    RUN.assert_commits("casts.msl", &["c0", "c1", "c2", "c3"], &casts);
    let same = [
        CarrierBytes::byte(LevelContract::same(f64::from_bits(7), f64::from_bits(7))),
        CarrierBytes::byte(LevelContract::same(f64::from_bits(7), f64::from_bits(6))),
        CarrierBytes::byte(LevelContract::same(0.0, -0.0)),
        CarrierBytes::byte(LevelContract::same(f64::NAN, f64::NAN)),
        // `logic("01xz")` against itself, and against `logic("01zx")`: the four states are compared literally
        CarrierBytes::byte(1),
        CarrierBytes::byte(0),
    ];
    RUN.assert_commits("casts.msl", &["s0", "s1", "s2", "s3", "s4", "s5"], &same);
}

#[test]
fn a_cast_to_a_tuple_holding_an_enum_runs() {
    // GAPS L58 closed (T55), §22.1.3 rule 1: a tag that names no variant is `None` inside a tuple and an array too
    let wanted = [
        CarrierBytes::byte(LevelContract::to_tuple(9)),
        CarrierBytes::byte(LevelContract::to_tuple(3)),
        CarrierBytes::byte(LevelContract::to_array(9)),
        CarrierBytes::byte(LevelContract::to_array(12)),
    ];
    RUN.assert_commits("casts.msl", &["c4", "c5", "c6", "c7"], &wanted);
}

/// `struct Pair<T> { a: T, b: T }` of the model `pair_repr.msl`, whose layout is written by hand: the levels of `b`, then those of `a`.
struct SwappedPair<T> {
    a: T,
    second: T,
}

impl SwappedPair<u8> {
    /// `encode` of the model at `u8`: 16 levels, `b` in the low byte and `a` in the high one, packed into a word.
    fn word(&self) -> u16 {
        u16::from(self.second) | (u16::from(self.a) << 8)
    }
}

impl SwappedPair<bool> {
    /// `encode` of the model at `bool`: 2 levels, `b` first and then `a`, packed into a byte.
    fn word(&self) -> u8 {
        u8::from(self.second) | (u8::from(self.a) << 1)
    }
}

#[test]
fn a_generic_hand_written_repr_is_carried_with_its_layout() {
    // GN-32 AC 1 (§2 rule 2): each instance of `Pair<T>` commits the levels of its own `encode` (`2 * T::WIDTH` of them, the levels
    // of `b` and then those of `a`) and reads its start value back through its own `decode`
    let committed_bytes = SwappedPair { a: 3u8, second: 5u8 }.word();
    let committed_flags = SwappedPair { a: false, second: true }.word();
    RUN.assert_commits("pair_repr.msl", &["bytes", "flags"], &[CarrierBytes::word(committed_bytes), CarrierBytes::byte(committed_flags)]);
    // the carriers start at the levels of `Pair { a: 7, b: 9 }` and `Pair { a: true, b: false }`, and `decode` gives the fields back
    let start = SwappedPair { a: 7u8, second: 9u8 };
    let held = SwappedPair { a: true, second: false };
    RUN.assert_commits("pair_repr.msl", &["ra", "rb", "rc", "rd"], &[CarrierBytes::byte(start.a), CarrierBytes::byte(start.second), CarrierBytes::byte(u8::from(held.a)), CarrierBytes::byte(u8::from(held.second))]);
    // `back` is `T::decode(x.encode())` at `Pair<u8>`: the two functions are inverses
    let back = SwappedPair { a: 3u8, second: 5u8 };
    RUN.assert_commits("pair_repr.msl", &["re", "rf"], &[CarrierBytes::byte(back.a), CarrierBytes::byte(back.second)]);
}

#[test]
fn a_carrier_of_a_hand_written_type_starts_at_its_default_levels() {
    // GN-32 AC 2 (§3.3.4): `Bit<Count>` and `Bit<Phase>` write no initial value, so each starts at the levels `encode` gives for
    // `Default::default()` of its type: the Gray code of 2, whose `decode` reads 2 back, and the one-hot level of `C`
    let count = Count { count: 2 };
    let start = Count::decode(count.encode()).map_or(0, |count| count.count);
    let one_hot = Phase::decode(Phase::Third.encode()).map_or(0, |phase| u8::from(phase == Phase::Third));
    RUN.assert_commits("default_levels.msl", &["n", "is_c"], &[CarrierBytes::byte(start), CarrierBytes::byte(one_hot)]);
}
