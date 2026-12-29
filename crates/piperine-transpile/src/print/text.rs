//! `Text`: the source writer every printer writes through. It owns the layout rules:
//! 4 spaces per level, one statement per line, reals in the shortest decimal that parses back to
//! the same bits, and identifiers that stay MSL names, raw where Rust reserves the word.
//!
//! Two name spaces never meet. A name the printer makes (`cx_`, `at_iterate_`, `vd_limit_`,
//! `b0_flow_`, `arg_4_`, `temperature_`) ends in exactly one `_` after a character that is not
//! `_`: [`Text::generated`]. An MSL name prints as written ([`Text::identifier`]) unless it ends in
//! `_` or is a name the generated code itself refers to (an import, `Ok`, `f64`, the four
//! keywords Rust refuses raw); then it prints with one more `_`. That map is one to one (an
//! escaped name ends in `_` again, so it is escaped again), and no MSL name prints as a
//! generated one: an escaped name either ends in `__` or is a reserved word plus `_`, and the
//! printer makes neither.

use std::cell::Cell;

use piperine_ir::IrOrigin;

/// The marks of a front-end name and their Rust spellings (see [`Text::spelled`]), the longer marks first so that
/// ` -> `, `::<`, `, ` and `; ` win over `-`, `<`, `,` and nothing; a mark is spelled once, in one walk of the name. The first
/// mark, the only one that starts with a letter, is asked at each `m`.
const SPELLINGS: &[(&str, &str)] = &[
    ("module `", "_n"),
    (" -> ", "_r"),
    ("::<", "_g"),
    (", ", "_c"),
    ("; ", "_l"),
    ("`", ""),
    ("<", "_g"),
    (">", "_e"),
    ("~", "_v"),
    (".", "_d"),
    ("$", "_s"),
    ("#[", "_s"),
    ("=", "_q"),
    (",", "_c"),
    ("-", "_m"),
    ("+", "_p"),
    ("(", "_t"),
    (")", "_z"),
    ("[", "_i"),
    ("]", "_j"),
];

thread_local! {
    /// The characters `Text::spelled_cased` has walked on this thread: what `Text::characters_walked` reads.
    static WALKED: Cell<u64> = const { Cell::new(0) };
}

/// Rust's keywords, strict and reserved, in edition 2024: an MSL name among them prints raw.
const KEYWORDS: &[&str] = &[
    "abstract", "as", "async", "await", "become", "box", "break", "const", "continue", "do", "dyn", "else", "enum",
    "extern", "false", "final", "fn", "for", "gen", "if", "impl", "in", "let", "loop", "macro", "match", "mod",
    "move", "mut", "override", "priv", "pub", "ref", "return", "static", "struct", "trait", "true", "try", "type",
    "typeof", "unsafe", "unsized", "use", "virtual", "where", "while", "yield",
];

/// The keywords Rust does not accept as raw identifiers: an MSL name among them prints with a
/// trailing `_`.
const UNRAWABLE: &[&str] = &["crate", "self", "Self", "super"];

/// The names generated code refers to besides MSL names, in the scopes MSL names print in: the
/// crates, the runtime module and the export, every name the printer imports, the type
/// parameter `R`, the prelude's names a generated line spells, Rust's primitive types (the
/// language's closed set, which an MSL type may be named after) and the fused unit's own items.
/// An MSL name among them prints with a trailing `_`, so it never shadows one of them. Any
/// other type parameter the printer makes is a generated name, and a prelude trait is written
/// by its full path.
const RESERVED: &[&str] = &[
    // crates, the runtime module, the exports and the thunks
    "std", "core", "alloc", "piperine_abi", "runtime", "piperine_abi_1", "piperine_derive_3", "Thunk",
    // the prelude and the primitive types generated code spells
    "Ok", "Err", "Some", "None", "Result", "Option", "Fn", "Box", "Vec", "String", "f64", "u8", "u32", "bool",
    "str", "R",
    "char", "f32", "i8", "i16", "i32", "i64", "i128", "isize", "u16", "u64", "u128", "usize",
    // the struct and the const parameter of a fused unit
    "FusedUnit", "TRACKED",
    // rt
    "RuntimeReal", "RealDual",
    // piperine_abi::device
    "DeviceImplementation", "Fault", "ParameterValues", "ReactionOutcome",
    // piperine_abi::lens
    "FunctionFrameLens", "ReactionFrameLens",
    // piperine_abi::layout
    "BIT", "BYTE", "F64", "HIGH", "LOW", "NONE", "REAL",
    // piperine_abi::raw
    "BytesMut", "List", "RawDeviceType", "RawLibrary", "ShapeField", "ShapeLayout", "Str", "leaf",
    // piperine_abi::shape::builder, index and specification
    "ShapeBuilder", "SharedShape", "FunctionIndex", "ReactionIndex", "ContinuousPinIndex", "DiscretePinIndex", "EventPinIndex", "TermIndex", "LimitIndex", "SmallSignalSourceIndex",
    "CrossingIndex", "OperatingPointVariableIndex", "TraceIndex", "ReadPosition", "WritePosition", "ContinuousPinSpecification",
    "DiscretePinSpecification", "DiscretePinFlag", "EventPinSpecification", "Linkage", "TermSpecification", "TermOperator", "TermEnd", "DelayInterpolation",
    "ToleranceSource", "LimitSpecification", "SmallSignalSourceSpecification", "SmallSignalSourceKind", "CrossingSpecification",
    "OperatingPointVariableSpecification", "TraceSpecification", "FunctionSpecification", "ReactionSpecification", "CommitSiteSpecification",
    "Read", "Write",
    // std::sync
    "Arc", "OnceLock",
];

/// A source text being written, line by line.
#[derive(Debug, Default)]
pub struct Text {
    out: String,
    depth: usize,
}

impl Text {
    /// An empty source writer at the outermost indentation level.
    pub fn new() -> Text {
        Text::default()
    }

    /// One line at the current depth; an empty `text` is an empty line, with no indentation. A
    /// `text` of several lines (an `if` or a block) has each of its lines placed at that depth.
    pub fn line(&mut self, text: &str) {
        for line in text.split('\n') {
            if !line.is_empty() {
                for _ in 0..self.depth {
                    self.out.push_str("    ");
                }
                self.out.push_str(line);
            }
            self.out.push('\n');
        }
    }

    /// The lines `write` writes, one level deeper.
    pub fn indented(&mut self, write: impl FnOnce(&mut Text)) {
        self.depth += 1;
        write(self);
        self.depth -= 1;
    }

    /// The comment an item sits under: `// <path> @ <file>:<line>:<col>`.
    pub fn comment(&mut self, path: &str, origin: &IrOrigin) {
        self.line(&format!("// {path} @ {}:{}:{}", origin.file, origin.line, origin.column));
    }

    /// The name a comment gives the body `name`: its module's, without the values that tell this body from the others of the module. The
    /// comment above the body's module has them all, once; they grow with the params, so an item that repeated them would make the
    /// printed text grow with their square.
    pub fn body_label(name: &str) -> &str {
        name.split_once('~').map_or(name, |(module, _)| module)
    }

    /// The text as one item of a module: without its last line break.
    pub(crate) fn item(self) -> String {
        let mut text = self.finish();
        text.pop();
        text
    }

    /// The text written so far.
    pub fn finish(self) -> String {
        self.out
    }

    /// `v` as a Rust `f64` expression: the shortest decimal that parses back to the same bits,
    /// always with a `.` or an exponent so it is a float literal; an infinity or the NaN of
    /// `f64::NAN` by its constant's name, and any other NaN by its bits, its sign and payload kept.
    pub fn real(v: f64) -> String {
        if v.is_nan() && v.to_bits() != f64::NAN.to_bits() {
            format!("f64::from_bits(0x{:016x}_u64)", v.to_bits())
        } else if v.is_nan() {
            "f64::NAN".to_string()
        } else if v == f64::INFINITY {
            "f64::INFINITY".to_string()
        } else if v == f64::NEG_INFINITY {
            "f64::NEG_INFINITY".to_string()
        } else {
            format!("{v:?}")
        }
    }

    /// The MSL name `name` as a Rust identifier: unchanged; `r#name` for a keyword; `name_` for
    /// a name that ends in `_`, one of the four keywords Rust refuses as raw identifiers, or a
    /// name the generated code refers to.
    pub fn identifier(name: &str) -> String {
        let name = Self::spelled(name);
        let name = name.as_str();
        if name.ends_with('_') || UNRAWABLE.contains(&name) || RESERVED.contains(&name) {
            format!("{name}_")
        } else if KEYWORDS.contains(&name) {
            format!("r#{name}")
        } else {
            name.to_string()
        }
    }

    /// A name the printer makes from `word` (`cx`, `vd_limit`, `b0_flow`): `word_`, a name no
    /// MSL name prints as. `word` must not end in `_` and must not be a reserved name.
    pub fn generated(word: &str) -> String {
        let word = Self::spelled(word);
        debug_assert!(!word.ends_with('_') && !RESERVED.contains(&word.as_str()) && !UNRAWABLE.contains(&word.as_str()), "{word}");
        format!("{word}_")
    }

    /// A name the front end made, spelled with Rust's characters. These characters mark such a
    /// name and none is in an MSL name or in Rust's: `~` a function variant (`rev3~1`), `.` a
    /// hoisted item under its frame (`gate.x`, `require.pass`), `$` a numbered local
    /// (`match$0`). They print as `_v`, `_d` and `_s`: `rev3_v1`, `gate_dx`, `match_s0`; the `#[` of an unnamed placement
    /// (`above#[0].init#[0].up`) prints as `_s` too, `above_s0_j_dinit_s0_j_dup`: snake-case names (contract.md D9). The name of a body variant
    /// (`Sw~short=1,gain=-0.5`) adds `=`, `,` and `-`, printed `_q`, `_c` and `_m`. The name of a
    /// The name of a resolver body (`Total<f64>$resolve~2+others0`) adds `+`, printed `_p`.
    /// The name of an element of an array of nodes (`bl[2]`, `g[1][0]`) adds `[` and `]`, printed `_i` and `_j`
    /// (`bl_i2_j`). The name of a
    /// generic instance (design D8) adds `::<` and `<` printed `_g`, `, ` printed `_c` and `>`
    /// printed `_e`; a tuple or array argument (`(u8, bool)`, `[u8; 2]`) adds `(` `)` `[` `]` and `; ` printed `_t`, `_z`, `_a`, `_y` and
    /// `_l`. A function type argument (`G<fn(f64) -> f64>`) adds ` -> `, printed `_r` (`G_gfn_tf64_z_rf64_e`), and any other character
    /// is printed `_u` and its code point in hex. A template argument (`Pair::<module `Square`>`, a module that meets a bound `Fn(..)`, §8.4.5) is `module `Name``, printed `_nName`:
    /// `Pair_g_nSquare_e`. `word::<(u8, bool)>` is `word_g_tu8_cbool_z_e`. `swap::<f64>` is `swap_gf64_e`, `Pair<Pair<f64>, u8>` is `Pair_gPair_gf64_e_cu8_e`
    /// and `Pair<Pair<f64, u8>>` is `Pair_gPair_gf64_cu8_e_e`, so nested argument lists spell apart. Two names of one owner that
    /// spell alike are refused where the owner is printed, never shadowed. A front-end name is also
    /// lowercased: an unnamed placement is `<module>#[<k>]`, with the module's own capital (`Lag#[0].y`,
    /// analog-structure design 5), which prints `lag_s0_j_dy_k0`, never `Lag_s0_j_dy` (a non-snake-case
    /// variable, a rustc warning). MSL tells names apart by letter case, so a lowercased name ends in `_k` and the place of
    /// each capital it had, in hex: `Lag#[0].y` is `lag_s0_j_dy_k0` and `lag#[0].y` is `lag_s0_j_dy`.
    fn spelled(name: &str) -> String {
        let cased = Self::spelled_cased(name);
        if !(name.contains(['~', '.', '$', '#']) || name.contains("::<")) {
            return cased;
        }
        let capitals: Vec<String> = cased.char_indices().filter(|(_, letter)| letter.is_ascii_uppercase()).map(|(place, _)| format!("{place:x}")).collect();
        if capitals.is_empty() {
            return cased;
        }
        let mut spelled = cased.to_ascii_lowercase();
        // no `__` inside a Rust name (`spelled_cased`)
        if spelled.ends_with('_') {
            spelled.pop();
            spelled.push_str("_u5f");
        }
        format!("{spelled}_k{}", capitals.join("_"))
    }

    /// `name` written inside the string literal of a `format!` of the generated code, where it reads as it is: quotes and
    /// backslashes are escaped and braces are doubled.
    pub fn in_format(name: &str) -> String {
        name.chars()
            .map(|letter| match letter {
                '{' => "{{".to_string(),
                '}' => "}}".to_string(),
                other => other.escape_debug().to_string(),
            })
            .collect()
    }

    /// The Rust name of an instance of a generic type, `Pair<f64>`: spelled as a generic instance and in upper camel
    /// case (`PairGf64E`), as a type name must be.
    pub fn instance_type(name: &str) -> String {
        let mut out = String::new();
        let mut upper = true;
        for c in Self::spelled_cased(name).chars() {
            if c == '_' {
                upper = true;
            } else if upper {
                out.push(c.to_ascii_uppercase());
                upper = false;
            } else {
                out.push(c);
            }
        }
        out
    }

    /// [`Self::spelled`] with the capitals kept: the spelling a type name is made from (a body
    /// variant's struct, `StartedBench_vv0_q0_d6`, which `LibraryPrinter::camel` turns into
    /// `StartedBenchVv0Q0D6`; a lowercase type name is a rustc warning).
    pub fn spelled_cased(name: &str) -> String {
        let mut spelled = String::with_capacity(name.len() + 8);
        let mut rest = name;
        let mut walked = 0u64;
        while let Some(c) = rest.chars().next() {
            if (c.is_ascii_alphanumeric() || c == '_') && !(c == 'm' && rest.starts_with(SPELLINGS[0].0)) {
                spelled.push(c);
                rest = &rest[1..];
                walked += 1;
                continue;
            }
            match SPELLINGS.iter().find(|(mark, _)| rest.starts_with(mark)) {
                Some((mark, spelling)) => {
                    // a `_` of the name before a mark spelled from `_` is spelled by its code point: a Rust name holds no `__`
                    // (rustc's snake case), so `else_` then `$0` reads `else_u5f_s0`
                    if spelling.starts_with('_') && spelled.ends_with('_') {
                        spelled.pop();
                        spelled.push_str("_u5f");
                    }
                    spelled.push_str(spelling);
                    rest = &rest[mark.len()..];
                    walked += mark.chars().count() as u64;
                }
                // any other character a type's name may hold is spelled by its code point, so every name is a Rust identifier
                None => {
                    spelled.push_str(&format!("_u{:x}", c as u32));
                    rest = &rest[c.len_utf8()..];
                    walked += 1;
                }
            }
        }
        WALKED.with(|count| count.set(count.get() + walked));
        spelled
    }

    /// How many characters [`Self::spelled_cased`] has walked on this thread: each name it spells is walked once, one
    /// character at a time, whatever marks it holds.
    pub fn characters_walked() -> u64 {
        WALKED.with(Cell::get)
    }
}

#[cfg(test)]
mod tests {
    use super::Text;
    use piperine_ir::IrOrigin;

    #[test]
    fn a_variants_type_spelling_keeps_its_capitals() {
        // `spelled` lowercases a front-end name (a snake-case item); a type name keeps its capitals, so a
        // body variant `StartedBench~v0=0.6` is `StartedBench_vv0_q0_d6`, not a lowercase type.
        assert_eq!(Text::spelled_cased("StartedBench~v0=0.6"), "StartedBench_vv0_q0_d6");
        assert_eq!(Text::identifier("StartedBench~v0=0.6"), "startedbench_vv0_q0_d6_k0_7");
    }

    #[test]
    fn names_that_differ_only_in_letter_case_spell_apart() {
        // MSL names are case-sensitive and a Rust item is snake case: a lowercased name says where its capitals were
        assert_eq!(Text::identifier("a.gain"), "a_dgain");
        assert_eq!(Text::identifier("a.Gain"), "a_dgain_k3");
        assert_eq!(Text::identifier("a.GaIn"), "a_dgain_k3_5");
        assert_eq!(Text::identifier("Lag#[0].y"), "lag_s0_j_dy_k0");
        assert_eq!(Text::generated("Lag#[0].y_changed"), "lag_s0_j_dy_changed_k0_");
        assert_ne!(Text::identifier("pick::<Mode>"), Text::identifier("pick::<mode>"));
        // a name that ends in `_` still holds no `__`
        assert_eq!(Text::identifier("a.Gain_"), "a_dgain_u5f_k3");
        // a name the author wrote prints as written, whatever its case
        assert_eq!((Text::identifier("Gain"), Text::identifier("gain")), ("Gain".to_string(), "gain".to_string()));
    }

    #[test]
    fn a_generic_instance_spells_with_the_marks_of_design() {
        // `::<` and `<` are `_g`, `, ` is `_c`, `>` is `_e`; nested argument lists differ
        assert_eq!(Text::spelled_cased("swap::<f64>"), "swap_gf64_e");
        assert_eq!(Text::spelled_cased("widen::<3, u8>"), "widen_g3_cu8_e");
        // an instance at a tuple or an array is still one Rust identifier (T54): `( )` are `_t` `_z`, `; ` is `_l`, and the
        // brackets are `_i` `_j`, the marks `main` gave them for element names (design D8, amended at the B10 merge)
        assert_eq!(Text::spelled_cased("word::<(u8, bool)>"), "word_g_tu8_cbool_z_e");
        assert_eq!(Text::spelled_cased("word::<[u8; 2]>"), "word_g_iu8_l2_j_e");
        assert_ne!(Text::spelled_cased("Pair<Pair<f64>, u8>"), Text::spelled_cased("Pair<Pair<f64, u8>>"));
        assert_eq!(Text::spelled_cased("G<fn(f64) -> f64>"), "G_gfn_tf64_z_rf64_e");
        assert_eq!(Text::instance_type("W<fn(f64, bool) -> (f64, u8)>"), "WGfnTf64CboolZRTf64Cu8ZE");
        assert_eq!(Text::spelled_cased("a b"), "a_u20b");
    }

    #[test]
    fn a_name_that_ends_in_an_underscore_before_a_mark_spells_no_double_underscore() {
        // the instance of `unwrap_or_else` at the closure of an `else_` (T250): rustc's snake case refuses `__` in a name
        let spelled = Text::spelled_cased("unwrap_or_else::<u8, closure$else_$0>");
        assert_eq!(spelled, "unwrap_or_else_gu8_cclosure_selse_u5f_s0_e");
        assert!(!spelled.contains("__"), "{spelled}");
    }

    #[test]
    fn a_template_argument_spells_as_the_module_it_names() {
        // a body variant of `DiffPair::<module `Square`>~fet=0` is one Rust identifier, apart from the one of `Linear`
        assert_eq!(Text::spelled_cased("DiffPair::<module `Square`>~fet=0"), "DiffPair_g_nSquare_e_vfet_q0");
        assert_ne!(Text::spelled_cased("DiffPair::<module `Square`>"), Text::spelled_cased("DiffPair::<module `Linear`>"));
    }

    /// A real printed as a literal and read back.
    struct RealLiteral;

    impl RealLiteral {
        /// The significant digits of a decimal literal: its mantissa's digits, leading and trailing
        /// zeros dropped.
        fn significant(literal: &str) -> usize {
            let mantissa = literal.trim_start_matches('-').split('e').next().unwrap_or("");
            let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
            let digits = digits.trim_start_matches('0').trim_end_matches('0');
            digits.len().max(1)
        }

        /// A finite `v` prints as a float literal that parses back to its bits, and no decimal with
        /// one significant digit fewer does (the nearest such decimal would if any did).
        fn round_trips_shortest(v: f64) {
            let text = Text::real(v);
            assert!(text.contains('.') || text.contains('e'), "{text} is not a float literal");
            let back: f64 = text.parse().unwrap_or_else(|e| panic!("{text}: {e}"));
            assert_eq!(back.to_bits(), v.to_bits(), "{text} does not parse back to {v:e}");
            let n = RealLiteral::significant(&text);
            if n > 1 {
                let shorter = format!("{v:.*e}", n - 2);
                let parsed: f64 = shorter.parse().unwrap_or_else(|e| panic!("{shorter}: {e}"));
                assert_ne!(parsed.to_bits(), v.to_bits(), "{shorter} is shorter than {text} and also round-trips");
            }
        }
    }

    #[test]
    fn reals_round_trip_in_the_shortest_form() {
        // the forms a reader expects, written from the values themselves
        assert_eq!(Text::real(0.1), "0.1");
        assert_eq!(Text::real(1e-14), "1e-14");
        assert_eq!(Text::real(-0.0), "-0.0");
        assert_eq!(Text::real(1.0), "1.0");
        assert_eq!(Text::real(1000.0), "1000.0");
        assert_eq!(Text::real(5e-324), "5e-324");
        assert_eq!(Text::real(f64::INFINITY), "f64::INFINITY");
        assert_eq!(Text::real(f64::NEG_INFINITY), "f64::NEG_INFINITY");
        assert_eq!(Text::real(f64::NAN), "f64::NAN");
        // re-pinned (§3.9.6, finding 11a of the conformance queue): a NaN keeps its sign and payload, which `f64::NAN` drops
        assert_eq!(Text::real(f64::from_bits(0x7ff8_0000_0000_0001)), "f64::from_bits(0x7ff8000000000001_u64)");
        assert_eq!(Text::real(f64::from_bits(0xfff8_0000_0000_0000)), "f64::from_bits(0xfff8000000000000_u64)");

        // the subnormals: the smallest, the largest, and a spread between them
        let smallest_normal = f64::MIN_POSITIVE.to_bits();
        let subnormals = [1u64, 2, 3, 0x000f_ffff_ffff_ffff, 0x0008_0000_0000_0000, 0x0000_0123_4567_89ab]
            .into_iter()
            .chain((1..64).map(|k| smallest_normal / 64 * k));
        for bits in subnormals {
            let v = f64::from_bits(bits);
            assert!(v.is_subnormal(), "{bits:#x}");
            RealLiteral::round_trips_shortest(v);
            RealLiteral::round_trips_shortest(-v);
        }
        for v in [-0.0, 0.0, 1e-14, 0.1, f64::MAX, f64::MIN, f64::MIN_POSITIVE, f64::EPSILON] {
            RealLiteral::round_trips_shortest(v);
        }

        // 1000 bit patterns from a fixed linear congruential sequence: every finite one
        let mut state: u64 = 0x2545_f491_4f6c_dd1d;
        let mut finite = 0;
        for _ in 0..1000 {
            state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            let v = f64::from_bits(state);
            if v.is_finite() {
                RealLiteral::round_trips_shortest(v);
                finite += 1;
            } else {
                assert!(Text::real(v).starts_with("f64::"), "{v}");
            }
        }
        assert!(finite > 900, "{finite} finite patterns of 1000");
    }

    #[test]
    fn keywords_become_raw_identifiers() {
        for (msl, rust) in [
            ("fn", "r#fn"),
            ("match", "r#match"),
            ("type", "r#type"),
            ("gen", "r#gen"),
            ("async", "r#async"),
            ("yield", "r#yield"),
            ("self", "self_"),
            ("crate", "crate_"),
            // MSL names that are not Rust keywords stay as written
            ("r", "r"),
            ("vt", "vt"),
            ("is", "is"),
            ("pnjlim", "pnjlim"),
            ("union", "union"),
            ("Resistor", "Resistor"),
        ] {
            assert_eq!(Text::identifier(msl), rust, "{msl}");
        }
    }

    #[test]
    fn an_msl_name_never_prints_as_a_generated_one() {
        // a name that ends in `_`, one of the four unrawable keywords, or a name the generated
        // code refers to takes one more `_`; any other name prints as written
        for (msl, rust) in [
            ("self", "self_"),
            ("self_", "self__"),
            ("self__", "self___"),
            ("cx", "cx"),
            ("cx_", "cx__"),
            ("vd_limit_", "vd_limit__"),
            ("limit_vd_last", "limit_vd_last"),
            ("arg_4", "arg_4"),
            ("Ok", "Ok_"),
            ("f64", "f64_"),
            ("RuntimeReal", "RuntimeReal_"),
            ("runtime", "runtime_"),
            ("RawDeviceType", "RawDeviceType_"),
            ("RawLibrary", "RawLibrary_"),
            ("usize", "usize_"),
            ("u64", "u64_"),
            ("FusedUnit", "FusedUnit_"),
            ("_new", "_new"),
        ] {
            assert_eq!(Text::identifier(msl), rust, "{msl}");
        }
        // the printer's own names: one trailing `_` after a character that is not `_`
        for (word, rust) in [("cx", "cx_"), ("vd_limit", "vd_limit_"), ("x__limit", "x__limit_"), ("arg_4", "arg_4_")] {
            assert_eq!(Text::generated(word), rust, "{word}");
        }
        // one to one over names that differ only in their `_`s and the reserved words, and
        // apart from every generated name
        let msl = ["x", "x_", "x__", "self", "self_", "self__", "Ok", "Ok_", "cx", "cx_", "vd_limit", "vd_limit_"];
        let printed: Vec<String> = msl.iter().map(|n| Text::identifier(n)).collect();
        for (i, a) in printed.iter().enumerate() {
            for (j, b) in printed.iter().enumerate() {
                assert!(i == j || a != b, "`{}` and `{}` both print as `{a}`", msl[i], msl[j]);
            }
        }
        for word in ["x", "cx", "vd_limit", "arg_4", "b0_flow", "temperature", "is_static"] {
            let generated = Text::generated(word);
            assert!(!printed.contains(&generated), "{generated} is also an MSL name's print");
        }
    }

    #[test]
    fn lines_are_indented_by_four_one_statement_each() {
        let at = IrOrigin { file: "tests/e2e/twins/devices.msl".into(), line: 8, column: 23 };
        let mut t = Text::new();
        t.comment("body Resistor", &IrOrigin { file: "tests/e2e/twins/devices.msl".into(), line: 5, column: 1 });
        t.line("pub mod resistor {");
        t.indented(|t| {
            t.line("use super::*;");
            t.line("");
            t.line("fn terms_block<R: RuntimeReal>(p: R, n: R, r: R) -> [R; 1] {");
            t.indented(|t| {
                t.comment("b0.flow", &at);
                t.line("let b0_flow = (p - n) / r;");
                t.line("[b0_flow]");
            });
            t.line("}");
        });
        t.line("}");
        let expected = "\
// body Resistor @ tests/e2e/twins/devices.msl:5:1
pub mod resistor {
    use super::*;

    fn terms_block<R: RuntimeReal>(p: R, n: R, r: R) -> [R; 1] {
        // b0.flow @ tests/e2e/twins/devices.msl:8:23
        let b0_flow = (p - n) / r;
        [b0_flow]
    }
}
";
        assert_eq!(t.finish(), expected);
    }
}
