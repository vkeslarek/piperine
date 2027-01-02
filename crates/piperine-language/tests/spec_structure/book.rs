//! Scope: the MSL Book's source in `docs/book/`: that the three source files are in the
//! repository, that `build.py` writes an ignored `index.html`, and that every `msl` block of
//! `content.html` is MSL the parser accepts. The Book is read with plain string functions over the
//! HTML (sections by `<section id="..">`, blocks by `<pre data-lang="..">`, code spans by
//! `<code>`); nothing here parses HTML.


use std::path::PathBuf;
use std::process::Command;

use piperine_language::pom::{Design, LanguageItem, PomResolution, Reflect};
use piperine_language_fixtures::spec_corpus::SpecCorpus;

/// Reads the Book: its blocks, chapters, headings and code spans.
struct BookHtml;

impl BookHtml {
    fn repository() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn book_directory() -> PathBuf {
        BookHtml::repository().join("docs/book")
    }

    fn content() -> String {
        piperine_language_fixtures::book_assembly::BookAssembly::read(&BookHtml::repository())
    }

    /// The five entities the Book's source uses, decoded.
    fn decode(text: &str) -> String {
        text.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&")
    }

    /// Every `<pre data-lang="..">..</pre>` block as (language, decoded text), in order.
    fn blocks(html: &str) -> Vec<(String, String)> {
        let mut out = Vec::new();
        let mut rest = html;
        while let Some(at) = rest.find("<pre data-lang=\"") {
            let after = &rest[at + "<pre data-lang=\"".len()..];
            let (lang, body) = after.split_once("\">").expect("a block's opening tag closes");
            let (text, tail) = body.split_once("</pre>").expect("a block closes");
            out.push((lang.to_string(), BookHtml::decode(text)));
            rest = tail;
        }
        out
    }

    /// The parts of `order.txt`: each `part` line's id, with the ids listed under it.
    fn parts() -> Vec<(String, Vec<String>)> {
        let path = BookHtml::book_directory().join("order.txt");
        let order = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        let mut parts: Vec<(String, Vec<String>)> = Vec::new();
        for line in order.lines().map(str::trim) {
            if let Some(part) = line.strip_prefix("part ") {
                parts.push((part.split('|').next().unwrap_or(part).trim().to_string(), Vec::new()));
            } else if let (Some((_, ids)), Some(id)) = (parts.last_mut(), piperine_language_fixtures::book_assembly::BookAssembly::order(line).pop())
                && !line.starts_with("appendix ")
            {
                ids.push(id);
            }
        }
        parts
    }

    /// The ids of the Book's chapters, in order.
    fn chapter_ids(html: &str) -> Vec<String> {
        html.split("<section id=\"").skip(1).filter_map(|s| s.split_once('"')).filter(|(_, rest)| rest.starts_with(" class=\"chapter\"")).map(|(id, _)| id.to_string()).collect()
    }

    /// The text of the chapter `id`, from its `<section>` tag to the first `</section>`.
    fn chapter(html: &str, id: &str) -> String {
        let open = format!("<section id=\"{id}\" class=\"chapter\">");
        let at = html.find(&open).unwrap_or_else(|| panic!("the Book has a chapter `{id}`"));
        let rest = &html[at..];
        rest[..rest.find("</section>").expect("a chapter closes")].to_string()
    }

    /// The decoded text of every `<code>..</code>` span of `html`.
    fn code_spans(html: &str) -> Vec<String> {
        html.split("<code>").skip(1).filter_map(|s| s.split_once("</code>")).map(|(span, _)| BookHtml::decode(span)).collect()
    }

    /// The decoded text of every `<h3>..</h3>` heading of `html`, with its inline tags kept.
    fn headings(html: &str) -> Vec<String> {
        html.split("<h3>").skip(1).filter_map(|s| s.split_once("</h3>")).map(|(h, _)| BookHtml::decode(h)).collect()
    }

    /// Does a code span name `name`? A name of one or two characters (`m`, `E`, `PI`) must be the whole
    /// span or the head of a call; a longer name may be any identifier of the span.
    fn span_names(span: &str, name: &str) -> bool {
        let bare = name.trim_end_matches('!');
        if span == name || span.starts_with(&format!("{name}(")) {
            return true;
        }
        if name.len() <= 2 {
            return false;
        }
        let token = |c: char| c.is_alphanumeric() || c == '_';
        span.split(|c: char| !token(c) && c != '!').any(|t| t == name || t == bare)
    }

    /// The names of `names` that no code span of `html` names.
    fn missing(html: &str, names: &[String]) -> Vec<String> {
        let spans = BookHtml::code_spans(html);
        names.iter().filter(|n| !spans.iter().any(|s| BookHtml::span_names(s, n))).cloned().collect()
    }

    /// The text of `html` with tags removed and whitespace collapsed.
    fn plain(html: &str) -> String {
        let mut out = String::new();
        let mut in_tag = false;
        for c in html.chars() {
            match c {
                '<' => in_tag = true,
                '>' => in_tag = false,
                _ if !in_tag => out.push(c),
                _ => {}
            }
        }
        BookHtml::decode(&out).split_whitespace().collect::<Vec<_>>().join(" ")
    }
}

/// The embedded standard library and what its prelude exports.
struct EmbeddedPrelude;

impl EmbeddedPrelude {
    fn embedded() -> Design {
        Design::builder().source("top.msl", "").build()
    }

    /// The core names of §14: the carrier methods and the core primitives `std::core` declares (its functions, its modules
    /// and `settle`), each by its language item, the keyword `gnd`, and `Nature` and `str`.
    fn core_names() -> Vec<String> {
        let design = Self::embedded();
        let methods = LanguageItem::all().filter(|item| item.is_carrier_method()).filter_map(|item| design.language_items().declaration(item));
        let mut names: Vec<String> = methods.filter_map(|declaration| design.declaration(declaration).name().map(String::from)).collect();
        names.push(PomResolution::GROUND_KEYWORD.to_string());
        let declared = LanguageItem::all().filter(|item| item.is_core_function() || item.is_core_module()).filter_map(|item| design.language_items().declaration(item));
        names.extend(declared.filter_map(|declaration| design.declaration(declaration).name().map(String::from)));
        names.extend(["Nature", "str"].map(String::from));
        names
    }

    /// The `pub` namespaces of `std` the Book's chapter on the core and the standard library covers, by name: the prelude and
    /// the namespaces it re-exports. A namespace the prelude does not re-export (`std::spice`, §22.13) is a library of its own
    /// with its own part of the Book.
    fn std_namespaces(design: &Design) -> Vec<String> {
        let prelude = design.std_crate().root().submodules().into_iter().find(|n| n.name() == Some("prelude")).expect("std declares the prelude");
        let reexported: Vec<String> = prelude.items().into_iter().filter_map(|item| item.as_use()).flat_map(|import| import.imports()).map(|import| import.path.text().trim_start_matches("crate::").to_string()).collect();
        design
            .std_crate()
            .root()
            .submodules()
            .into_iter()
            .filter(|n| n.is_pub())
            .filter_map(|n| n.name().map(String::from))
            .filter(|name| name == "prelude" || reexported.contains(name))
            .collect()
    }

    /// The names `std::prelude` exports: the `pub` named items of each namespace it glob-imports.
    fn prelude_exports(design: &Design) -> Vec<String> {
        let prelude = design.std_crate().root().submodules().into_iter().find(|n| n.name() == Some("prelude")).expect("std declares the prelude");
        let mut names = Vec::new();
        for item in prelude.items() {
            for import in item.as_use().expect("the prelude holds only `use`").imports() {
                let ns = import.path.text().strip_prefix("crate::").expect("a crate path").to_string();
                // a glob of an enum (`option::Option`) brings its variants
                if let Some(enumeration) = design.std_crate().find(&ns).and_then(|found| found.as_enum()) {
                    names.extend(enumeration.variants().into_iter().filter_map(|variant| variant.name().map(String::from)));
                    continue;
                }
                let namespace = ns.split("::").try_fold(design.std_crate().root(), |at, segment| at.submodules().into_iter().find(|n| n.name() == Some(segment))).expect("a namespace");
                names.extend(namespace.items().into_iter().filter(|i| i.is_pub() && i.as_namespace().is_none()).filter_map(|i| i.name().map(String::from)));
            }
        }
        names
    }
}

#[test]
fn the_book_source_is_in_docs_book() {
    for file in ["content.html", "order.txt", "template.html", "build.py"] {
        assert!(BookHtml::book_directory().join(file).is_file(), "docs/book/{file} exists");
    }
    let ids = BookHtml::chapter_ids(&BookHtml::content());
    for id in ["welcome", "language", "types", "generics", "values", "natures", "modules", "analog", "digital", "mixed", "packages", "errors", "pom", "cheatsheet"] {
        assert!(ids.iter().any(|c| c == id), "the Book keeps its chapter `{id}`: {ids:?}");
    }
}

#[test]
fn build_python_writes_an_ignored_index() {
    let index = BookHtml::book_directory().join("index.html");
    let _ = std::fs::remove_file(&index);
    let status = Command::new("python3").arg("docs/book/build.py").current_dir(BookHtml::repository()).status().expect("python3 is installed: the Book check never skips");
    assert!(status.success(), "python3 docs/book/build.py exits 0");
    let html = std::fs::read_to_string(&index).expect("build.py wrote docs/book/index.html");
    assert!(html.contains("<section id=\"welcome\""), "the output holds the chapters");
    let ignored = Command::new("git").args(["check-ignore", "-q", "docs/book/index.html"]).current_dir(BookHtml::repository()).status().expect("git is installed");
    assert!(ignored.success(), "git ignores docs/book/index.html");
}

#[test]
fn every_msl_block_parses() {
    let mut failures = Vec::new();
    for (n, (lang, text)) in BookHtml::blocks(&BookHtml::content()).into_iter().enumerate() {
        match lang.as_str() {
            "msl" => {
                let diags = SpecCorpus::fragment_diagnostics(&text);
                if !diags.is_empty() {
                    failures.push(format!("block {n}: {diags:?}\n{text}"));
                }
            }
            "msl-error" => {
                if SpecCorpus::fragment_diagnostics(&text).is_empty() {
                    failures.push(format!("block {n} (msl-error) has no diagnostic:\n{text}"));
                }
            }
            _ => {}
        }
    }
    assert!(failures.is_empty(), "{} Book blocks do not parse:\n{}", failures.len(), failures.join("\n---\n"));
}

#[test]
fn the_book_has_at_least_40_msl_blocks() {
    let count = BookHtml::blocks(&BookHtml::content()).iter().filter(|(lang, _)| lang == "msl").count();
    assert!(count >= 40, "the Book has {count} msl blocks, at least 40 are required");
}

#[test]
fn the_core_std_chapter_follows_the_cheat_sheet() {
    let html = BookHtml::content();
    let ids = BookHtml::chapter_ids(&html);
    let at = ids.iter().position(|c| c == "core-std").expect("a chapter `core-std`");
    assert_eq!(ids.get(at.wrapping_sub(1)).map(String::as_str), Some("cheatsheet"), "{ids:?}");
    assert!(BookHtml::chapter(&html, "core-std").contains("<h2>Core and standard library</h2>"), "the title");
}

#[test]
fn the_chapter_names_every_core_name() {
    let absent = BookHtml::missing(&BookHtml::chapter(&BookHtml::content(), "core-std"), &EmbeddedPrelude::core_names());
    assert!(absent.is_empty(), "the chapter does not name these core names: {absent:?}");
}

#[test]
fn the_chapter_has_a_part_per_namespace() {
    let design = EmbeddedPrelude::embedded();
    let namespaces = EmbeddedPrelude::std_namespaces(&design);
    assert_eq!(namespaces.len(), 17, "{namespaces:?}");
    let heads = BookHtml::headings(&BookHtml::chapter(&BookHtml::content(), "core-std"));
    let absent: Vec<String> = namespaces.iter().filter(|n| !heads.iter().any(|h| h.contains(&format!("<code>std::{n}</code>")))).cloned().collect();
    assert!(absent.is_empty(), "no heading with `std::<name>` for: {absent:?}; headings: {heads:?}");
}

/// Prelude exports the Book does not name: none since `resolved-nets` removed `Wire`, `SumNet` and `Drive` from `std`.
const STD_BEHIND_THE_BOOK: [&str; 0] = [];

#[test]
fn the_chapter_names_every_prelude_export() {
    let exports = EmbeddedPrelude::prelude_exports(&EmbeddedPrelude::embedded());
    assert!(exports.len() >= 78, "the prelude exports {} names", exports.len());
    let html = BookHtml::chapter(&BookHtml::content(), "core-std");
    let absent: Vec<String> = BookHtml::missing(&html, &exports).into_iter().filter(|name| !STD_BEHIND_THE_BOOK.contains(&name.as_str())).collect();
    assert!(absent.is_empty(), "the chapter does not name these prelude exports: {absent:?}");
    // the exceptions are honest: each is still exported and still unnamed (explicit-unknowns removed it from
    // the Book ahead of the files; its task T23 deletes it from `std` and empties the list)
    for name in STD_BEHIND_THE_BOOK {
        assert!(exports.iter().any(|e| e == name), "{name} is no longer exported: drop it from STD_BEHIND_THE_BOOK");
        assert!(BookHtml::missing(&html, &[name.to_string()]).len() == 1, "the chapter names {name} again: drop it from STD_BEHIND_THE_BOOK");
    }
}

#[test]
fn the_chapter_explains_the_prelude_and_the_engine_items() {
    let html = BookHtml::chapter(&BookHtml::content(), "core-std");
    assert!(BookHtml::headings(&html).iter().any(|h| h.contains("std::prelude")), "the chapter has a part on `std::prelude`");
    let design = EmbeddedPrelude::embedded();
    // the intrinsic functions, modules (the core modules, T107), structs (`Range`, `Iterator`, T110) and the `impl`s whose
    // methods are intrinsic (`impl Float<N>`, T112), an `impl` named once for all its methods
    let intrinsic = |d: &piperine_language::pom::Declaration<'_>| d.as_function().is_some_and(|f| f.is_intrinsic()) || d.as_module().is_some_and(|m| m.is_intrinsic()) || d.as_struct().is_some_and(|s| s.is_intrinsic());
    let engine_name = |d: piperine_language::pom::Declaration<'_>| match d.declared_in().and_then(|owner| owner.as_impl()) {
        Some(implementation) => Some(format!("impl {}", implementation.self_value_type().text())),
        None => d.name().map(String::from),
    };
    let mut intrinsics: Vec<String> = design.std_crate().declarations().into_iter().filter(intrinsic).filter_map(engine_name).collect();
    let mut seen = std::collections::BTreeSet::new();
    intrinsics.retain(|name| seen.insert(name.clone()));
    assert_eq!(intrinsics.len(), 54, "{intrinsics:?}");
    let part = html
        .split("<h3>")
        .skip(1)
        .find(|p| p.split_once("</h3>").is_some_and(|(h, _)| h.to_lowercase().contains("engine")))
        .expect("a heading that contains `engine`");
    let absent = BookHtml::missing(part.split("<h3>").next().unwrap(), &intrinsics);
    assert!(absent.is_empty(), "the part on the engine does not name: {absent:?}");
    // C107: the part on the engine also names `std::prelude` (how the items reach a model).
    assert!(BookHtml::code_spans(part.split("<h3>").next().unwrap()).iter().any(|s| s == "std::prelude"), "the part on the engine names `std::prelude`");
}

/// Markers of chapter blocks that use library names the standard library does not hold yet: none since `resolved-nets`
/// `resolved-nets` gave `std` `Driven` and the modules over `Resolve<Driven>`.
const BLOCKS_AHEAD_OF_STD: [&str; 0] = [];

#[test]
fn chapter_blocks_build_against_std() {
    let html = BookHtml::chapter(&BookHtml::content(), "core-std");
    let msl: Vec<String> = BookHtml::blocks(&html).into_iter().filter(|(lang, _)| lang == "msl").map(|(_, text)| text).collect();
    assert!(!msl.is_empty(), "the chapter has msl blocks");
    for text in msl {
        let design = Design::builder().source("top.msl", &text).build();
        let found: Vec<String> = design.diagnostics().iter().map(|d| format!("{}: {}", d.diagnostic.code, d.diagnostic.message)).collect();
        // a block that needs `Driven` and `Resolve` (core-std#6) is registered in GAPS.md section 11 as
        // refused until the feature `resolved-nets` adds them: it must still fail with E0161 on exactly those names
        if BLOCKS_AHEAD_OF_STD.iter().any(|marker| text.contains(marker)) {
            assert!(!found.is_empty() && found.iter().all(|f| f.starts_with("E0161")), "a block ahead of std now builds or fails otherwise: drop it from BLOCKS_AHEAD_OF_STD: {found:?}");
            continue;
        }
        assert!(found.is_empty(), "a chapter block does not build against std: {found:?}\n{text}");
    }
}

#[test]
fn a_missing_name_is_listed() {
    let names: Vec<String> = ["ddt", "delay", "limit", "m", "emit"].map(String::from).to_vec();
    let html = "<p><code>ddt(x)</code> and <code>m: f64</code> and <code>emit(\"a\")</code></p>";
    assert_eq!(BookHtml::missing(html, &names), ["delay", "limit", "m"], "every missing name is listed, in order");
    assert!(BookHtml::missing("<code>delay</code>", &["delay".to_string()]).is_empty());
}

#[test]
fn packages_and_cheatsheet_name_std() {
    let html = BookHtml::content();
    let packages = BookHtml::chapter(&html, "packages");
    assert!(BookHtml::code_spans(&packages).iter().any(|s| s == "std::prelude"), "the chapter `packages` names `std::prelude` in a code span");
    let text = BookHtml::plain(&packages);
    assert!(text.contains("Every crate depends on it"), "packages says `std` is a dependency of every crate: {text}");
    assert!(text.contains("implied in every file"), "packages says the prelude is implied in every file");
    let cheat = BookHtml::code_spans(&BookHtml::chapter(&html, "cheatsheet"));
    let absent: Vec<String> = EmbeddedPrelude::std_namespaces(&EmbeddedPrelude::embedded()).into_iter().filter(|n| !cheat.iter().any(|s| *s == format!("std::{n}"))).collect();
    assert!(absent.is_empty(), "the cheat sheet does not name these namespaces as `std::<name>`: {absent:?}");
}

#[test]
fn the_book_says_transient() {
    let html = BookHtml::content();
    for (n, (lang, text)) in BookHtml::blocks(&html).into_iter().enumerate() {
        assert!(!text.contains("analysis(Tran)"), "block {n} ({lang}) writes `analysis(Tran)`: the analysis kind is `Transient`");
    }
    assert!(!html.contains("analysis(Tran)"), "no span or paragraph writes `analysis(Tran)` either");
    // The list of analysis kinds in chapter 8 names the kind, not the pass-gate module.
    assert!(!html.contains("<code>Dc</code>, <code>Tran</code>"), "the analysis kinds are Dc, Transient, Ac and Noise");
    assert!(html.contains("<code>Dc</code>, <code>Transient</code>"), "the analysis kinds name `Transient`");
}

// ---- the chapter "The command line" (feature `msl-cli`, CLI-19 AC 1 and 13) -------------------------

#[test]
fn the_reference_part_holds_the_command_line_between_the_libraries_and_the_host() {
    // CLI-19 AC 1 in the order of `book-excellence`: the chapter `cli`, titled `The command line`, is a
    // reference chapter, after `core-std` and before `host`
    let parts = BookHtml::parts();
    let (_, reference) = parts.last().expect("the order has parts");
    assert_eq!(reference, &["cheatsheet", "core-std", "cli", "host", "solver", "pom", "compiler", "structure", "abi"]);
    assert!(BookHtml::chapter(&BookHtml::content(), "cli").contains("<h2>The command line</h2>"), "the title");
}

#[test]
fn the_book_has_six_parts_and_opens_with_the_circuits() {
    let parts = BookHtml::parts();
    let ids: Vec<&str> = parts.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(ids, ["part-circuits", "part-design", "part-spice", "part-firmware", "part-models", "part-reference"]);
    let first = |part: usize| parts[part].1.first().map(String::as_str);
    assert_eq!([first(0), first(1), first(2), first(3), first(4), first(5)], [Some("welcome"), Some("exploring"), Some("spice"), Some("mcu-first"), Some("types-depth"), Some("cheatsheet")]);
    assert_eq!(parts[1].1, ["exploring", "slopes", "sizing", "tolerances", "converter"], "Part 2 goes from the map to the slopes, the search, the tolerances and the whole design");
    let chapters = BookHtml::chapter_ids(&BookHtml::content());
    let mixed = chapters.iter().position(|c| c == "mixed").expect("a chapter `mixed`");
    assert_eq!(chapters.get(mixed + 1).map(String::as_str), Some("simulation"), "{chapters:?}");
}

#[test]
fn the_cli_chapter_closes_the_fundamentals_before_the_cheat_sheet() {
    // CLI-19 AC 1: the chapter `cli`, titled `The command line`, belongs to Part 1 of the Book, after
    // `errors` and before `cheatsheet`, which closes the part; Part 2 follows with `pom`, `abi`,
    // `device-authoring`, `solver`, `compiler`, `structure` and `host` (the Book's order: reading errors 14, the
    // command line 15, the cheat sheet 16, then the object model 17 to how Piperine is organized 22 and
    // the host library 23, the reference chapter of PYH-15.2); Part 3, the SPICE model library, goes from `spice` 24 to `spice-reference` 34, and Part 4, from a model to a design, has `exploring` 35, `slopes` 36, `sizing` 37, `tolerances` 38 and `converter` 39, and Part 5, a firmware in the circuit, closes the Book with `mcu-first` 40, `mcu-measure` 41, `mcu-buses` 42, `mcu-time` 43 and `mcu-targets` 44; the chapter numbers are consecutive from 1
    let html = BookHtml::content();
    let ids = BookHtml::chapter_ids(&html);
    let tail: Vec<&str> = ids.iter().rev().take(31).rev().map(String::as_str).collect();
    assert_eq!(tail, ["errors", "cli", "cheatsheet", "pom", "abi", "device-authoring", "solver", "compiler", "structure", "host", "spice", "spice-passive", "spice-sources", "spice-diode", "bipolar", "spice-jfet", "spice-mos", "spice-bsim", "spice-soi", "spice-lines", "spice-reference", "exploring", "slopes", "sizing", "tolerances", "converter", "mcu-first", "mcu-measure", "mcu-buses", "mcu-time", "mcu-targets"], "{ids:?}");
    assert!(BookHtml::chapter(&html, "cli").contains("<h2>The command line</h2>"), "the title");
    let numbers: Vec<usize> = html
        .split("<p class=\"ch-num\">Chapter ")
        .skip(1)
        .map(|s| s.split_once('<').expect("the label closes").0.parse().expect("a chapter number"))
        .collect();
    assert_eq!(numbers, (1..=ids.len()).collect::<Vec<_>>(), "chapter numbers are consecutive from 1");
    assert_eq!(ids.len(), 44, "{ids:?}");
}

#[test]
fn the_book_has_five_parts_and_the_second_starts_at_the_object_model() {
    // The Book is five parts, each opened by a `<div class="part">` that names it: Part 1, Fundamentals,
    // before the first chapter, Part 2, In depth, right before `pom`, Part 3, The SPICE model library, right after
    // `host` and before `spice`, its first chapter, Part 4, From a model to a design, right before `exploring`, its first chapter, and Part 5, A firmware in the circuit, right before `mcu-first`, its first chapter; `simulation` follows `mixed`
    // in Part 1, and the value language takes the chapters `language`, `types` and `generics`, the second to
    // the fourth, before `values` shows where a value meets hardware
    let html = BookHtml::content();
    let parts: Vec<(&str, &str)> = html
        .split("<div class=\"part\" id=\"")
        .skip(1)
        .map(|s| {
            let number = s.split_once("data-part=\"").and_then(|(_, rest)| rest.split_once('"')).expect("a part has a number").0;
            let title = s.split_once("data-title=\"").and_then(|(_, rest)| rest.split_once('"')).expect("a part has a title").0;
            (number, title)
        })
        .collect();
    assert_eq!(parts, [("1", "Fundamentals"), ("2", "In depth"), ("3", "The SPICE model library"), ("4", "From a model to a design"), ("5", "A firmware in the circuit")]);
    let first = html.find("<div class=\"part\" id=\"part-fundamentals\"").expect("Part 1");
    let second = html.find("<div class=\"part\" id=\"part-in-depth\"").expect("Part 2");
    let at = |id: &str| html.find(&format!("<section id=\"{id}\" class=\"chapter\">")).unwrap_or_else(|| panic!("a chapter `{id}`"));
    assert!(first < at("welcome"), "Part 1 opens the Book");
    assert!(at("cheatsheet") < second && second < at("pom"), "Part 2 opens right before the object model");
    let third = html.find("<div class=\"part\" id=\"part-spice\"").expect("Part 3");
    assert!(at("host") < third && third < at("spice"), "Part 3 opens after the host library, right before its opening chapter");
    let fourth = html.find("<div class=\"part\" id=\"part-design\"").expect("Part 4");
    assert!(at("spice-reference") < fourth && fourth < at("exploring"), "Part 4 opens after the SPICE library, right before its first chapter");
    assert!(at("exploring") < at("slopes") && at("slopes") < at("sizing") && at("sizing") < at("tolerances") && at("tolerances") < at("converter"), "Part 4 goes from the map to the slopes, the search, the tolerances and the whole design");
    let fifth = html.find("<div class=\"part\" id=\"part-firmware\"").expect("Part 5");
    assert!(at("converter") < fifth && fifth < at("mcu-first"), "Part 5 opens after the whole design, right before its first chapter");
    let ids = BookHtml::chapter_ids(&html);
    assert_eq!(&ids[..5], ["welcome", "language", "types", "generics", "values"], "{ids:?}");
    let mixed = ids.iter().position(|c| c == "mixed").expect("a chapter `mixed`");
    assert_eq!(ids.get(mixed + 1).map(String::as_str), Some("simulation"), "{ids:?}");
    assert!(ids.iter().position(|c| c == "pom").expect("a chapter `pom`") == 16, "the object model is chapter 17: {ids:?}");
}

#[test]
fn the_book_teaches_the_language_on_its_own_terms() {
    // No sentence of the Book sends the reader to another language to learn this one: the prose (code
    // blocks apart, which show what the binary prints) never names Rust except as what it is
    // here, the compiled design, the generated source, `rustc` and the host library. Part 5 is outside: it
    // teaches a firmware, which is written in Rust, so its prose explains Rust where the firmware needs it
    let html = BookHtml::content();
    let (html, _) = html.split_once("<div class=\"part\" id=\"part-firmware\"").expect("Part 5 follows the parts on the language");
    let mut prose = String::new();
    let mut rest = html;
    while let Some(open) = rest.find("<pre") {
        prose.push_str(&rest[..open]);
        rest = rest[open..].split_once("</pre>").map_or("", |(_, after)| after);
    }
    prose.push_str(rest);
    let text = BookHtml::plain(&prose);
    for deferral in ["like Rust", "as in Rust", "is Rust", "are Rust", "know Rust", "Rust's", "Rust has", "Rust and Cargo", "follow Rust", "to Rust's", "Rust habits", "Rust programmer", "Rust eyes", "Rust local", "Rust variable", "Rust method", "Rust-like", "Rust 2018"] {
        assert!(!text.contains(deferral), "the Book defers to Rust: `{deferral}`");
    }
    let allowed = ["Rust backend", "generated Rust", "compiled Rust", "as Rust", "Rust source", "Rust compiler", "Rust crates", "Rust program", "Rust library", "Rust side", "in Rust", "In Rust", "to Rust", "from Rust", "into Rust", "Generated Rust"];
    let words: Vec<&str> = text.split(' ').collect();
    for (at, _) in words.iter().enumerate().filter(|(_, word)| word.contains("Rust")) {
        let around = words[at.saturating_sub(1)..(at + 2).min(words.len())].join(" ");
        assert!(allowed.iter().any(|phrase| around.contains(phrase)), "an unexpected mention of Rust: `{around}`");
    }
}

#[test]
fn the_welcome_chapter_says_a_bench_is_msl() {
    // CLI-19 AC 13: chapter 1 says a bench is written in MSL and that sweeps, Monte Carlo and
    // optimization live in the host, and no sentence of it says testbenches or stimulus do not
    // live in MSL
    let text = BookHtml::plain(&BookHtml::chapter(&BookHtml::content(), "welcome"));
    let sentences: Vec<&str> = text.split(". ").collect();
    assert!(sentences.iter().any(|s| s.contains("bench") && s.contains("written in MSL")), "a sentence says a bench is written in MSL");
    assert!(
        sentences.iter().any(|s| s.contains("Sweeps") && s.contains("Monte Carlo") && s.contains("optimization") && s.contains("host")),
        "a sentence says sweeps, Monte Carlo and optimization live in the host"
    );
    let negations = [" not ", " no ", "outside", "never"];
    let denies: Vec<&&str> = sentences
        .iter()
        .filter(|s| {
            let lower = s.to_lowercase();
            (lower.contains("testbench") || lower.contains("stimulus")) && lower.contains("msl") && negations.iter().any(|n| lower.contains(n))
        })
        .collect();
    assert!(denies.is_empty(), "a sentence says testbenches or stimulus do not live in MSL: {denies:?}");
}

// ---- the chapter "From source to solver" and the cheat sheet know the command line (CLI-19 AC 9, 10) ----

#[test]
fn the_compiler_chapter_says_the_command_line_exists() {
    // CLI-19 AC 9: the chapter `compiler` names `piperine run`, and its part on what comes next
    // does not list the command line as work to come
    let html = BookHtml::chapter(&BookHtml::content(), "compiler");
    assert!(BookHtml::code_spans(&html).iter().any(|s| s.starts_with("piperine run")), "the chapter names `piperine run`");
    let next = html.split("<h3>What comes next</h3>").nth(1).expect("a part `What comes next`");
    let text = BookHtml::plain(next.split("<h3>").next().unwrap_or(next));
    assert!(!text.to_lowercase().contains("command line"), "what comes next still mentions the command line: {text}");
    assert!(text.contains("Chapter 15"), "what comes next points at the chapter that runs a design: {text}");
}

#[test]
fn the_cheat_sheet_lists_the_seven_commands() {
    // CLI-19 AC 10: the cheat sheet names `piperine check`, `build`, `run`, `test`, `new`,
    // `clean` and `fmt`
    let html = BookHtml::chapter(&BookHtml::content(), "cheatsheet");
    let text = BookHtml::plain(&html);
    for command in ["check", "build", "run", "test", "new", "clean", "fmt"] {
        assert!(text.contains(&format!("piperine {command}")), "the cheat sheet names `piperine {command}`");
    }
}
