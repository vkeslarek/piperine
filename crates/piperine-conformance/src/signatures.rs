//! One accepted and one refused program per signature of the library tables of Appendix H.
//!
//! A row is read as a declaration, `fn clamp(self, lo: Self, hi: Self) -> Self` or `const MAX: Self`, and tried on each receiver its section names. The case is a
//! function whose parameters have the types the row writes, so the call holds the operand types, and whose one `let` is annotated with the row's
//! result. The refused case is the same function with another annotation. A row marked "signed types only" is no method of an unsigned receiver.
//!
//! Each case stands on one line, so that many share a program and a diagnostic names its case by its line. A signature that cannot be read is a fault
//! that names the row.

/// The types a section's `Self` ranges over.
#[derive(Clone, Copy, Debug)]
struct LibraryReceiver {
    /// The type as a signature of a model writes it.
    written: &'static str,
    /// The type as a path of an expression writes it, before `::MAX`.
    path: &'static str,
    /// The type of the parameter `held` the receiver is made from.
    held: &'static str,
    /// The receiver, over `held`.
    expression: &'static str,
    /// What `T` stands for.
    element: &'static str,
    /// What `N` stands for.
    size: &'static str,
}

impl LibraryReceiver {
    /// A receiver that is the parameter itself.
    const fn of_type(written: &'static str, path: &'static str, element: &'static str, size: &'static str) -> LibraryReceiver {
        LibraryReceiver { written, path, held: written, expression: "held", element, size }
    }

    /// The receivers of the section `H.1` to `H.7`; none for a section that declares no method.
    fn of_section(section: &str) -> &'static [LibraryReceiver] {
        const INTEGERS: [LibraryReceiver; 6] = [
            LibraryReceiver::of_type("u8", "u8", "", "8"), LibraryReceiver::of_type("i8", "i8", "", "8"), LibraryReceiver::of_type("UInt<200>", "UInt::<200>", "", "200"),
            LibraryReceiver::of_type("Int<200>", "Int::<200>", "", "200"), LibraryReceiver::of_type("usize", "usize", "", "64"), LibraryReceiver::of_type("isize", "isize", "", "64"),
        ];
        const FLOATS: [LibraryReceiver; 5] = [
            LibraryReceiver::of_type("f16", "f16", "", "16"), LibraryReceiver::of_type("f32", "f32", "", "32"), LibraryReceiver::of_type("f64", "f64", "", "64"),
            LibraryReceiver::of_type("f128", "f128", "", "128"), LibraryReceiver::of_type("Float<32>", "Float::<32>", "", "32"),
        ];
        const BOOLEAN: [LibraryReceiver; 1] = [LibraryReceiver::of_type("bool", "bool", "u8", "")];
        const OPTIONS: [LibraryReceiver; 2] = [LibraryReceiver::of_type("Option<u8>", "", "u8", ""), LibraryReceiver::of_type("f64?", "", "f64", "")];
        const ARRAYS: [LibraryReceiver; 2] = [LibraryReceiver::of_type("[u8; 3]", "", "u8", "3"), LibraryReceiver::of_type("[f64; 2]", "", "f64", "2")];
        const RANGES: [LibraryReceiver; 2] = [LibraryReceiver::of_type("Range<u8>", "", "u8", ""), LibraryReceiver::of_type("Range<f64>", "", "f64", "")];
        // written as their sources: whether `rev` applies is a fact of the source (H.7 rule 3)
        const ITERATORS: [LibraryReceiver; 2] = [
            LibraryReceiver { written: "Iterator<u8>", path: "", held: "[u8; 3]", expression: "held.iter()", element: "u8", size: "" },
            LibraryReceiver { written: "Range<u8>", path: "", held: "u8", expression: "(0u8..4)", element: "u8", size: "" },
        ];
        match section {
            "H.1" => &INTEGERS,
            "H.2" => &FLOATS,
            "H.3" => &BOOLEAN,
            "H.4" => &OPTIONS,
            "H.5" => &ARRAYS,
            "H.6" => &RANGES,
            "H.7" => &ITERATORS,
            _ => &[],
        }
    }

    /// Whether the type is an unsigned integer.
    fn is_unsigned(&self) -> bool {
        self.written.starts_with('u') || self.written.starts_with("UInt")
    }
}

/// A declaration of a row: a method, or an associated constant.
#[derive(Clone, Debug, PartialEq, Eq)]
struct LibrarySignature {
    name: String,
    /// The type parameters with their bounds, as written: `("F", "Fn(T) -> U")`; an empty bound for none.
    generics: Vec<(String, String)>,
    /// The types of the parameters after `self`; `None` for a constant.
    parameters: Option<Vec<String>>,
    /// The type of the result, or of the constant.
    result: String,
}

impl LibrarySignature {
    /// The declaration written `text`, without its backticks.
    fn parse(text: &str) -> Option<LibrarySignature> {
        if let Some(constant) = text.strip_prefix("const ") {
            let (name, result) = constant.split_once(": ")?;
            return Some(LibrarySignature { name: LibrarySignature::identifier(name)?, generics: Vec::new(), parameters: None, result: result.trim().to_string() });
        }
        let rest = text.strip_prefix("fn ")?;
        let name_end = rest.find(['<', '('])?;
        let (name, rest) = rest.split_at(name_end);
        let (generics, rest) = if rest.starts_with('<') { LibrarySignature::bracketed(rest)? } else { ("", rest) };
        let (parameters, rest) = LibrarySignature::bracketed(rest)?;
        let result = rest.trim().strip_prefix("->")?.trim().to_string();
        let mut written = LibrarySignature::list(parameters).into_iter();
        if written.next()? != "self" || result.is_empty() {
            return None;
        }
        let parameters = written.map(|parameter| parameter.split_once(": ").map(|(_, of_type)| of_type.trim().to_string())).collect::<Option<Vec<_>>>()?;
        let generic = |written: &str| written.split_once(": ").map_or((written.to_string(), String::new()), |(name, bound)| (name.to_string(), bound.trim().to_string()));
        let generics = LibrarySignature::list(generics).into_iter().map(generic).collect();
        Some(LibrarySignature { name: LibrarySignature::identifier(name)?, generics, parameters: Some(parameters), result })
    }

    /// `text` when it is one name.
    fn identifier(text: &str) -> Option<String> {
        (!text.is_empty() && text.chars().all(|letter| letter.is_ascii_alphanumeric() || letter == '_')).then(|| text.to_string())
    }

    /// What stands between the bracket `text` opens with and the one that closes it, and what follows; the `>` of an arrow closes nothing.
    fn bracketed(text: &str) -> Option<(&str, &str)> {
        let mut depth = 0usize;
        let mut before = ' ';
        for (at, letter) in text.char_indices() {
            match letter {
                '<' | '(' | '[' => depth += 1,
                '>' if before == '-' => {}
                '>' | ')' | ']' => depth = depth.checked_sub(1)?,
                _ => {}
            }
            if depth == 0 {
                return Some((&text[1..at], &text[at + 1..]));
            }
            before = letter;
        }
        None
    }

    /// The parts of `text` between its outermost commas.
    fn list(text: &str) -> Vec<&str> {
        let (mut parts, mut depth, mut start, mut before) = (Vec::new(), 0usize, 0, ' ');
        for (at, letter) in text.char_indices() {
            match letter {
                '<' | '(' | '[' => depth += 1,
                '>' if before == '-' => {}
                '>' | ')' | ']' => depth = depth.saturating_sub(1),
                ',' if depth == 0 => {
                    parts.push(text[start..at].trim());
                    start = at + 1;
                }
                _ => {}
            }
            before = letter;
        }
        parts.push(text[start..].trim());
        parts.retain(|part| !part.is_empty());
        parts
    }

    /// `written` over a receiver: each name of a type replaced by the type it stands for there.
    fn over(&self, written: &str, receiver: &LibraryReceiver) -> Result<String, String> {
        let mut text = String::new();
        let mut rest = written;
        while let Some(start) = rest.find(|letter: char| letter.is_ascii_alphabetic()) {
            let length = rest[start..].find(|letter: char| !letter.is_ascii_alphanumeric()).unwrap_or(rest.len() - start);
            text.push_str(&rest[..start]);
            text.push_str(&self.named(&rest[start..start + length], receiver)?);
            rest = &rest[start + length..];
        }
        Ok(text + rest)
    }

    /// The type the name `name` stands for: a type of the language is itself.
    fn named(&self, name: &str, receiver: &LibraryReceiver) -> Result<String, String> {
        match name {
            "Self" => Ok(receiver.written.to_string()),
            "T" if self.generics.iter().any(|(generic, _)| generic == "T") => Ok("u8".to_string()),
            "T" if !receiver.element.is_empty() => Ok(receiver.element.to_string()),
            "N" if !receiver.size.is_empty() => Ok(receiver.size.to_string()),
            "bool" | "u32" | "i32" | "usize" | "UInt" | "Iterator" | "IntoIterator" | "fn" => Ok(name.to_string()),
            _ => match self.generics.iter().find(|(generic, _)| generic == name) {
                Some((_, bound)) if bound.is_empty() => Ok("u16".to_string()),
                // a closure is given as a function pointer, and a source of elements as an iterator
                Some((_, bound)) if bound.starts_with("Fn(") => self.over(&bound.replacen("Fn(", "fn(", 1), receiver),
                Some((_, bound)) if bound.starts_with("IntoIterator<") => self.over(&bound.replacen("IntoIterator<", "Iterator<", 1), receiver),
                _ => Err(format!("`{name}` is no type the generator knows")),
            },
        }
    }
}

/// One case: a function on one line of a program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignatureCase {
    /// The row and the receiver, for a report.
    pub name: String,
    /// The function.
    pub text: String,
    /// The code it is refused with, once; `None` when it is accepted.
    pub refused: Option<&'static str>,
}

/// Cases that share one program, one to a line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignatureProgram {
    /// The cases; the case at `index` stands on the line `index + 1`.
    pub cases: Vec<SignatureCase>,
}

impl SignatureProgram {
    /// The text of the program.
    pub fn text(&self) -> String {
        let lines: String = self.cases.iter().map(|case| format!("{}\n", case.text)).collect();
        format!("{lines}module Top() {{ }}\n")
    }

    /// What `found`, the code and the line of each diagnostic, has that the cases do not say, one line per case and per diagnostic outside them. A refused
    /// case gives its code once; another code beside it is a consequence (the bound of a closure over a type the annotation changed).
    pub fn differences(&self, found: &[(String, usize)]) -> Vec<String> {
        let mut faults = Vec::new();
        for (index, case) in self.cases.iter().enumerate() {
            let given: Vec<&str> = found.iter().filter(|(_, line)| *line == index + 1).map(|(code, _)| code.as_str()).collect();
            let held = case.refused.map_or(given.is_empty(), |code| given.iter().filter(|given| **given == code).count() == 1);
            if !held {
                faults.push(format!("{}: wanted {}, given {given:?}\n    {}", case.name, case.refused.unwrap_or("no diagnostic"), case.text));
            }
        }
        faults.extend(found.iter().filter(|(_, line)| *line == 0 || *line > self.cases.len()).map(|(code, line)| format!("{code} at line {line}, outside every case")));
        faults
    }
}

/// The rows of the method and constant tables of Appendix H.
#[derive(Clone, Debug, Default)]
pub struct MethodTables {
    /// The section, `H.1`, and the cells of each of its rows.
    rows: Vec<(String, Vec<String>)>,
}

impl MethodTables {
    /// The sections that declare methods and constants. H.8 to H.10 list traits, types and operators, which are no rows of this kind.
    pub const SECTIONS: [&'static str; 7] = ["H.1", "H.2", "H.3", "H.4", "H.5", "H.6", "H.7"];

    /// A result annotated with another type (Part I §1.4.3).
    const MISMATCH: &'static str = "E0180";

    /// A name that is no method of the type (Appendix H rule 1).
    const UNRESOLVED: &'static str = "E0161";

    /// The tables with the body rows of `section` after those it has.
    pub fn with(mut self, section: &str, rows: Vec<Vec<String>>) -> MethodTables {
        self.rows.extend(rows.into_iter().map(|cells| (section.to_string(), cells)));
        self
    }

    /// The accepted cases as one program and the refused ones as another, or one fault per row no case can be made of.
    pub fn programs(&self) -> Result<[SignatureProgram; 2], Vec<String>> {
        let made: Vec<Result<Vec<SignatureCase>, String>> = self.rows.iter().map(|(section, cells)| MethodTables::cases(section, cells)).collect();
        let faults: Vec<String> = made.iter().filter_map(|made| made.as_ref().err().cloned()).collect();
        if !faults.is_empty() {
            return Err(faults);
        }
        let (refused, accepted): (Vec<_>, Vec<_>) = made.into_iter().flatten().flatten().partition(|case| case.refused.is_some());
        let numbered = |cases: Vec<SignatureCase>| SignatureProgram {
            cases: cases.into_iter().enumerate().map(|(number, case)| SignatureCase { text: case.text.replacen("fn case(", &format!("fn case_{number}("), 1), ..case }).collect(),
        };
        Ok([numbered(accepted), numbered(refused)])
    }

    /// The cases of one row.
    fn cases(section: &str, cells: &[String]) -> Result<Vec<SignatureCase>, String> {
        let [name, declared, note, ..] = cells else { return Err(format!("{section}: a row of the library has three cells: `{}`", cells.join(" | "))) };
        let row = format!("{section} {name}");
        let unread = || format!("{row}: the declaration {declared} cannot be read");
        let signature = LibrarySignature::parse(declared.trim_matches('`')).ok_or_else(unread)?;
        if format!("`{}`", signature.name) != *name {
            return Err(format!("{row}: the declaration {declared} has another name"));
        }
        let receivers = LibraryReceiver::of_section(section);
        if receivers.is_empty() {
            return Err(format!("{row}: no receiver is known for the section"));
        }
        let mut cases = Vec::new();
        for receiver in receivers {
            let case = |annotated: &str, refused: Option<&'static str>| {
                let text = MethodTables::function(&signature, receiver, annotated).map_err(|fault| format!("{row}: {fault}"))?;
                Ok::<_, String>(SignatureCase { name: format!("{row} on `{}`, as `{annotated}`", receiver.written), text, refused })
            };
            let result = signature.over(&signature.result, receiver).map_err(|fault| format!("{row}: {fault}"))?;
            if note.contains("signed types only") && receiver.is_unsigned() {
                cases.push(case(&result, Some(MethodTables::UNRESOLVED))?);
                continue;
            }
            cases.push(case(&result, None)?);
            cases.push(case(if result == "bool" { "u8" } else { "bool" }, Some(MethodTables::MISMATCH))?);
        }
        Ok(cases)
    }

    /// The function that calls the method, or reads the constant, and annotates what it gives.
    fn function(signature: &LibrarySignature, receiver: &LibraryReceiver, annotated: &str) -> Result<String, String> {
        let Some(parameters) = &signature.parameters else {
            return Ok(format!("fn case() {{ let given: {annotated} = {}::{}; }}", receiver.path, signature.name));
        };
        let types = parameters.iter().map(|written| signature.over(written, receiver)).collect::<Result<Vec<_>, _>>()?;
        let declared: String = types.iter().enumerate().map(|(index, of_type)| format!(", x{index}: {of_type}")).collect();
        let given: Vec<String> = (0..types.len()).map(|index| format!("x{index}")).collect();
        Ok(format!("fn case(held: {}{declared}) {{ let given: {annotated} = {}.{}({}); }}", receiver.held, receiver.expression, signature.name, given.join(", ")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rows of the tests.
    struct Planted;

    impl Planted {
        /// The programs of one row of `section`.
        fn programs(section: &str, name: &str, declared: &str, note: &str) -> Result<[SignatureProgram; 2], Vec<String>> {
            let cells = [format!("`{name}`"), format!("`{declared}`"), note.to_string()];
            MethodTables::default().with(section, vec![cells.to_vec()]).programs()
        }

        /// The texts of the cases of a program.
        fn texts(program: &SignatureProgram) -> Vec<&str> {
            program.cases.iter().map(|case| case.text.as_str()).collect()
        }
    }

    #[test]
    fn a_signature_is_tried_on_each_receiver() {
        let [accepted, refused] = Planted::programs("H.3", "then", "fn then<T, F: Fn() -> T>(self, f: F) -> T?", "").expect("a signature");
        assert_eq!(Planted::texts(&accepted), ["fn case_0(held: bool, x0: fn() -> u8) { let given: u8? = held.then(x0); }"]);
        assert_eq!(Planted::texts(&refused), ["fn case_0(held: bool, x0: fn() -> u8) { let given: bool = held.then(x0); }"]);
        let [accepted, _] = Planted::programs("H.7", "zip", "fn zip<U, I: IntoIterator<U>>(self, o: I) -> Iterator<(T, U)>", "").expect("a signature");
        assert_eq!(accepted.cases[0].text, "fn case_0(held: [u8; 3], x0: Iterator<u16>) { let given: Iterator<(u8, u16)> = held.iter().zip(x0); }");
        let [accepted, _] = Planted::programs("H.1", "abs_diff", "fn abs_diff(self, o: Self) -> UInt<N>", "").expect("a signature");
        assert_eq!(accepted.cases[3].text, "fn case_3(held: Int<200>, x0: Int<200>) { let given: UInt<200> = held.abs_diff(x0); }");
        let [accepted, _] = Planted::programs("H.2", "MAX", "const MAX: Self", "").expect("a constant");
        assert_eq!(accepted.cases[4].text, "fn case_4() { let given: Float<32> = Float::<32>::MAX; }");
    }

    #[test]
    fn a_method_of_the_signed_types_is_none_of_the_unsigned() {
        let [accepted, refused] = Planted::programs("H.1", "abs", "fn abs(self) -> Self", "signed types only").expect("a signature");
        assert_eq!(accepted.cases.len(), 3);
        assert_eq!(refused.cases.iter().map(|case| case.refused).collect::<Vec<_>>(), ["E0161", "E0180", "E0161", "E0180", "E0161", "E0180"].map(Some));
    }

    #[test]
    fn a_signature_that_cannot_be_read_is_named() {
        let fault = |section: &str, name: &str, declared: &str| Planted::programs(section, name, declared, "").expect_err("no case can be made").remove(0);
        assert_eq!(fault("H.1", "abs", "abs of a value"), "H.1 `abs`: the declaration `abs of a value` cannot be read");
        assert_eq!(fault("H.1", "abs", "fn abs(o: Self) -> Self"), "H.1 `abs`: the declaration `fn abs(o: Self) -> Self` cannot be read");
        assert_eq!(fault("H.1", "abs", "fn sign(self) -> Self"), "H.1 `abs`: the declaration `fn sign(self) -> Self` has another name");
        assert_eq!(fault("H.1", "abs", "fn abs(self) -> Quaternion"), "H.1 `abs`: `Quaternion` is no type the generator knows");
        assert_eq!(fault("H.9", "abs", "fn abs(self) -> Self"), "H.9 `abs`: no receiver is known for the section");
    }

    #[test]
    fn a_diagnostic_is_judged_by_its_line() {
        let [_, refused] = Planted::programs("H.3", "then_some", "fn then_some<T>(self, v: T) -> T?", "").expect("a signature");
        let found = |code: &str, line: usize| (code.to_string(), line);
        assert!(refused.differences(&[found("E0180", 1)]).is_empty());
        assert_eq!(refused.differences(&[]).len(), 1);
        assert_eq!(refused.differences(&[found("E0181", 1)]).len(), 1);
        assert_eq!(refused.differences(&[found("E0180", 1), found("E0180", 1)]).len(), 1);
        assert!(refused.differences(&[found("E0180", 1), found("E0187", 1)]).is_empty());
        assert_eq!(refused.differences(&[found("E0180", 1), found("E0900", 2)]), ["E0900 at line 2, outside every case"]);
    }
}
