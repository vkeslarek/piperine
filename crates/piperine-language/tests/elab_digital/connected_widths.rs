//! Scope: a carrier connected to a port whose carried type has a width, a length or a const argument over a param (§6.1.3, §8.1.10):
//! the two are compared by value where the params have theirs, and two that differ are two discrete natures, `E0251`.

use piperine_language_fixtures::elaboration::SourceElaboration;

/// Designs that connect a carrier of a type of one size to a port of a type of another.
struct ConnectedWidths;

/// A family of carried types: the type of a size and a value of it, `SIZE` standing for the size.
struct Carried {
    /// The type.
    written: &'static str,
    /// An initial value of it.
    initial: &'static str,
    /// Two sizes it has.
    sizes: [&'static str; 2],
}

impl Carried {
    /// The type of the size `size`.
    fn of(&self, size: &str) -> String {
        self.written.replace("SIZE", size)
    }

    /// The signal `p` of the type of the size `size`, with its initial value.
    fn signal(&self, size: &str) -> String {
        format!("signal p: Bit<{}> = {};", self.of(size), self.initial.replace("SIZE", size))
    }
}

/// Every family: a width of each number, a const argument of a `struct` and a length inside the value.
const FAMILIES: [Carried; 5] = [
    Carried { written: "UInt<SIZE>", initial: "0", sizes: ["2", "3"] },
    Carried { written: "Int<SIZE>", initial: "0", sizes: ["2", "3"] },
    Carried { written: "Float<SIZE>", initial: "0.0", sizes: ["32", "64"] },
    Carried { written: "W<SIZE>", initial: "W { a: [true; SIZE] }", sizes: ["2", "3"] },
    Carried { written: "[bool; SIZE]", initial: "[true; SIZE]", sizes: ["2", "3"] },
];

impl ConnectedWidths {
    /// The codes the `Top` of `items` with the body `body` is refused with, none for one that is elaborated.
    fn codes(items: &str, body: &str) -> Vec<String> {
        let source = format!("#[derive(Repr)] struct W<const N: usize> {{ a: [bool; N] }}\n{items}\nmodule Top() {{ {body} }}\n");
        let checked = SourceElaboration::codes(SourceElaboration::design(&source).diagnostics());
        if !checked.is_empty() {
            return checked;
        }
        SourceElaboration::run(&source, "Top").map_or_else(|found| SourceElaboration::codes(&found), |_| Vec::new())
    }

    /// Asserts that the design `design` makes of the two sizes, that of the port and that of the carrier, is accepted where they are equal
    /// and refused with `code` where they differ.
    fn compared(first: &str, second: &str, code: &str, design: &dyn Fn(&str, &str) -> (String, String)) {
        let (items, body) = design(first, first);
        assert_eq!(Self::codes(&items, &body), Vec::<String>::new(), "{items} {body}");
        let (items, body) = design(first, second);
        assert_eq!(Self::codes(&items, &body), [code], "{items} {body}");
    }
}

#[test]
fn a_width_over_a_param_is_compared_by_value_at_a_connection() {
    for family in &FAMILIES {
        let [first, second] = family.sizes;
        for result in ["", " -> u8"] {
            let tail = if result.is_empty() { "" } else { "1" };
            // the param of the placer in the carrier, and in the generic argument of the port
            ConnectedWidths::compared(first, second, "E0251", &|port, held| {
                (format!("module M(in x: Bit<{}>){result} {{ {tail} }}", family.of(port)), format!("n: usize = {held}; {} let m = M(p);", family.signal("{ n }")))
            });
            ConnectedWidths::compared(first, second, "E0251", &|port, held| {
                (format!("module M<const K: usize>(in x: Bit<{}>){result} {{ {tail} }}", family.of("K")), format!("n: usize = {port}; {} let m = M::<{{ n }}>(p);", family.signal(held)))
            });
            // the param of the placed module in the port: its default, and what the placement gives it
            ConnectedWidths::compared(first, second, "E0251", &|port, held| {
                (format!("module M(in x: Bit<{}>){result} {{ k: usize = {port}; {tail} }}", family.of("{ k }")), format!("{} let m = M(p);", family.signal(held)))
            });
            ConnectedWidths::compared(first, second, "E0251", &|port, held| {
                (format!("module M(in x: Bit<{}>){result} {{ k: usize = 1; {tail} }}", family.of("{ k }")), format!("n: usize = {held}; {} let m = M {{ k: {port} }}(p);", family.signal("{ n }")))
            });
        }
        // two numbers are told apart by the check
        ConnectedWidths::compared(first, second, "E0251", &|port, held| (format!("module M(in x: Bit<{}>) {{ }}", family.of(port)), format!("{} let m = M(p);", family.signal(held))));
    }
}

#[test]
fn an_element_and_a_field_are_compared_by_value_at_a_connection() {
    // an array of carriers, whose elements are the port's
    ConnectedWidths::compared("2", "3", "E0251", &|port, held| {
        (format!("module M(in x: [Bit<UInt<{port}>>; 2]) {{ }}"), format!("n: usize = {held}; signal p: [Bit<UInt<{{ n }}>>; 2] = [0; 2]; let m = M(p);"))
    });
    // a field of a bundle, of the bundle whole and of a literal
    let bundle = "struct B<const N: usize> { in a: Bit<UInt<N>> = 0 }";
    ConnectedWidths::compared("2", "3", "E0251", &|port, held| (format!("{bundle}\nmodule M(b: B<{port}>) {{ }}"), format!("n: usize = {held}; signal b: B<{{ n }}>; let m = M(b);")));
    ConnectedWidths::compared("2", "3", "E0251", &|port, held| (format!("{bundle}\nmodule M(b: B<{{ k }}>) {{ k: usize = {port}; }}"), format!("signal b: B<{held}>; let m = M(b);")));
    ConnectedWidths::compared("2", "3", "E0251", &|port, held| {
        (format!("{bundle}\nmodule M(b: B<{{ k }}>) {{ k: usize = {port}; }}"), format!("n: usize = {held}; signal p: Bit<UInt<{{ n }}>> = 0; let m = M(B {{ a: p }});"))
    });
    // an `out` port hands the carrier over
    ConnectedWidths::compared("2", "3", "E0251", &|port, held| {
        (format!("module M(out x: Bit<UInt<{port}>>) {{ x = 1; }}"), format!("n: usize = {held}; signal p: Bit<UInt<{{ n }}>>; let m = M(p);"))
    });
    // a `bool` argument
    let flag = "#[derive(Repr)] struct Flag<const B: bool> { a: bool }";
    ConnectedWidths::compared("true", "false", "E0251", &|port, held| {
        (format!("{flag}\nmodule M(in x: Bit<Flag<{port}>>) {{ }}"), format!("n: bool = {held}; signal p: Bit<Flag<{{ n }}>> = Flag {{ a: true }}; let m = M(p);"))
    });
    // a negative one
    let level = "#[derive(Repr)] struct Level<const L: i32> { a: bool }";
    ConnectedWidths::compared("{ -1 }", "1", "E0251", &|port, held| {
        (format!("{level}\nmodule M(in x: Bit<Level<{port}>>) {{ }}"), format!("n: i32 = {held}; signal p: Bit<Level<{{ n }}>> = Level {{ a: true }}; let m = M(p);"))
    });
    // an argument over the index of a generation is its value in each iteration (§3.9.2), in the arm that iteration takes
    let placed = "module M<const K: usize>(in x: Bit<UInt<K>>) { }";
    let held = |body: &str| ConnectedWidths::codes(placed, &format!("signal p: Bit<UInt<2>> = 0; signal r: Bit<UInt<3>> = 0; {body}"));
    for equal in ["for i in 2..3 { let m = M::<{ i }>(p); }", "for i in 2..4 { if i == 2 { let m = M::<{ i }>(p); } else { let k = M::<{ i }>(r); } }", "for i in 0..2 { for j in 1..2 { let m = M::<{ j + 1 }>(p); } }"] {
        assert_eq!(held(equal), Vec::<String>::new(), "{equal}");
    }
    for other in ["for i in 3..4 { let m = M::<{ i }>(p); }", "for i in 2..4 { let m = M::<{ i }>(p); }"] {
        assert_eq!(held(other), ["E0251"], "{other}");
    }
}

#[test]
fn a_const_argument_over_a_param_is_compared_by_value_where_a_value_is() {
    // §1.2.3: a definition and an argument of a call compare the types as a length is compared
    ConnectedWidths::compared("2", "3", "E0180", &|wanted, held| {
        (String::new(), format!("n: usize = {wanted}; signal p: Bit<W<{held}>> = W {{ a: [true; {held}] }}; signal q: Bit<W<{{ n }}>>; q = p;"))
    });
    ConnectedWidths::compared("2", "3", "E0180", &|wanted, held| {
        (format!("fn first(x: W<{wanted}>) -> bool {{ x.a[0] }}"), format!("n: usize = {held}; signal p: Bit<W<{{ n }}>> = W {{ a: [true; {{ n }}] }}; signal q: Bit; q = first(p);"))
    });
    // two arguments of the definition itself stay two types, and so do two numbers
    assert_eq!(ConnectedWidths::codes("", "signal p: Bit<W<2>> = W { a: [true; 2] }; signal q: Bit<W<3>>; q = p;"), ["E0337"]);
}
