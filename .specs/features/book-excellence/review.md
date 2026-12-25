# book-excellence: the review

**Text reviewed:** `docs/book/content.html` at `origin/all-join-round-5` (53947eca1), chapters 1 to 39, and Part 5
(chapters 40 to 44) at `origin/mcu/join`. Places are given as `@L<line>` of that file (Part 5: of the file on
`mcu/join`). The language's truth is `docs/spec/`.

**How it was read.** Every chapter was read whole and in order, by a reader told to know no MSL. The author of this
review read the spine: chapters 1, 2, 6, 8, 9, 10, 11, 35 and 39. Six parallel readers of the same model, each with the
same form and the same rules, read the rest (3-5, 7, 12-14; 15-17, 21-23; 18-20; 24-34; 36-38; 40-44), with chapter 34
sampled (it is 1.2 MB of param tables). Their sections are below as they wrote them. One caveat: the text the
readers worked from lost `<...>` inside some listings, so quotes are taken from prose and outputs, not from generic
code.

**Tags.** DRY: rules with no purpose or example. TERM: a term used before it is explained. CLAIM: a value or an
outcome with no listing behind it. JUMP: a jump in difficulty. REPEAT: material told twice. LANG: MSL or the tool
explained where the reader wants a circuit done. VOICE: tone. ORDER: belongs elsewhere. SPEC: against `docs/spec/`.

---

## The verdict in one page

The Book is a good base and most of it stays. Its sentences are short and exact, its examples are small and whole,
its outputs are the program's own, and it has three things few manuals have: `emit` taught as the reader's window from
page one, "Common mistakes" with the error code the reader will see, and "Try it" with the answer. Part 4 (chapters
35 to 39) is already the book the user asks for: a design question, a pencil estimate, a run, the residue explained,
a decision. Chapter 11 is the best explanation of a mixed-signal solver this reviewer has read. Chapters 12, 19, 25,
27, 30, 33, 37 and 42 need little or nothing.

What keeps it from "excellent" is not the writing of any one page. It is the order, and five habits.

1. **The path to a circuit is blocked.** Chapter 1 runs an RC filter and promises "Each chapter of the language builds
   one or two small circuits" (@L20). Chapters 2, 3 and 4 then build none: 70 kB of value language on a scaffold
   `module Name() {}`. The next real circuit is the clipper of chapter 8, six chapters and about 160 kB later. The
   reader who came to simulate a converter reads types, patterns, traits and const generics first.
2. **Reference sits inside the path, and teaching sits inside the reference.** Chapter 13 (library tables), half of
   15, half of 18 and of 20, and chapter 34 (1.2 MB, a quarter of the Book's lines, between the SPICE chapters and
   Part 4) are reference in the reading line. In the other direction, chapter 15 holds six tutorials found nowhere
   else (`pss`, `sp`, Fourier, raw files, `repl`, `i(part)`), and chapter 23 is the only place that teaches the
   interactive transient, against the standing rule that the host chapter holds only detail.
3. **No chapter hands over.** Most open with a Goal box; none says what the reader can already do, and none closes
   by saying what comes next and why. All 44 end on "Try it" or a table. The parts do not meet either: Part 3 and
   Part 4 never mention each other, and the Book has three unrelated buck converters (chapters 10, 15 and 39) and a
   fourth in Part 5 that claims to be the third.
4. **Results without a run.** 327 of the 754 blocks are `shown` in `tests/book/inventory.tsv`: 205 shell commands
   with no output under them, 79 text blocks, 41 TOML. Twelve of the text blocks are hand-drawn "stream" tables
   (`stream state, written by Count.ctr`, @L3290) with rounded values and an `instant (t, n)` column the command never
   prints; the microstep is visible only in the JSON Lines file of chapter 15. Designs a reader most wants have a
   stated answer and no output: the motor ("133.3 rad/s ... 2.67 A", @L2332), the self-heating resistor, the
   switched-capacitor integrator, noise in Part 3, the failure tables of chapter 38.
5. **The project talks inside the Book.** Ten `Status` callouts report what "exists and is growing" (@L445), name
   internal features, and in two places contradict each other (chapters 3 and 4). Part 5 carries draft notes ("Not
   run", "Expected, not run yet"). A reader of a guide wants what runs; the place for the rest is `GAPS.md`.
6. **The assumed reader is a Rust programmer.** The mistakes tables and "What a model may not do" explain MSL by what
   Rust has and MSL lacks (`&dyn`, lifetimes, `Vec::new()`, `let mut`). Hosts are thin where the circuit designer
   works: Part 3 has 65 command-line runs and no Python or Rust; chapters 35, 36 and 38 have none; Part 5 has none.

Two smaller families, both mechanical: stale chapter numbers (chapter 14's symptom table has five; the cheat sheet
says "chapters 11 and 26" for 35; chapter 11 calls the full-size buck "of chapter 15"), and a handful of sentences
against the spec (listed under chapters 4, 12 and 18).

---

## Chapter by chapter

### Chapter 1: Welcome (`welcome`, @L11)
**Role today:** teaching. The reader creates a project, runs an RC filter, reads a table and a record, and runs the same from Python and Rust.
**Contract today:** opens yes ("By the end of this chapter you have created a project, run an RC filter"); closes no: the last prose is the host box, then `Status`, mistakes, Try it.
**Designs and hosts:** the `rc` project (`Step`, `Delayed`), an inverter. CLI 6 runs, Python 1, Rust 1.
**Works and stays:**
- "A first look" (@L24): nine lines, read line by line. "The arrow `+>` is called a contribution."
- "Run it: your first project" (@L49): the pencil check comes with the first output. "The theory puts it at 1 µs · ln 2 = 693.147 ns; the solver locates the crossing to within its time tolerance, here 0.04 ns early."
- "Seeing what your model does: emit" (@L191): "`emit` is MSL's print." The three rules that make it a tool to trust.
- "Three ways to write" (@L321): "Learn these three and you can read any MSL file."
- The Try it predicts before it runs: "Before you run it, say at what time the `trip` record will appear."
**Falls short:**
- [VOICE] `Status` (@L445): "The front end that parses MSL and builds the object model (chapter 17) exists and is growing" - project status on the first chapter's page - move to `GAPS.md`; keep one sentence on what is refused by name.
- [ORDER] opening (@L20): "Each chapter of the language builds one or two small circuits" - chapters 2 to 4 do not - make it true by the reorder, or cut the promise.
- [TERM] "What you get" (@L354): "A design is fixed at elaboration" - elaboration is explained in chapter 7 - say "when the design is built" here.
- [JUMP] "Reading the project" (@L175): "Two crates. The library under `src/` is the package's crate." - crate arrives in a list of six new things - keep, with one clause on what a crate is.
- [CLAIM] the part map (@L22) says "four parts"; with Part 5 there are five - mechanical.
**Verdict:** touch. The model first chapter; add the hand-over, drop the status box, fix the promise.

### Chapter 2: Language basics (`language`, @L470)
**Role today:** mixed; rules with four scaffold runs. The reader can write expressions, `let`, `if`, `match`, constants and functions.
**Contract today:** opens yes; it is the one chapter that says where it stands ("The value language takes three chapters, and each builds on the one before it."); closes no.
**Designs and hosts:** no circuit. Four files on `module Name() {}`; CLI 4, Python 0, Rust 0.
**Works and stays:**
- "Operators and arithmetic" (@L609): limits stated as hardware. "Integers behave like registers."
- Every rule has a file that runs, with output: `wrapped=4 below=255 quotient=3`.
- `functions.msl` (@L716) already computes circuit things: thresholds of a supply, two resistors in parallel, the thermal voltage.
**Falls short:**
- [LANG] the whole chapter: "Nothing in it has time." - true, and the reason the reader waits - give the four files one circuit to serve (the RC of chapter 1: its time constant, its thresholds, its divider), so each rule answers a sizing question.
- [DRY] "Source text" (@L493): the keyword table and "A few more words are reserved although no construct uses them" - a list with no use in this chapter - move the table to the cheat sheet.
- [DRY] "What the compiler runs today" (@L779): "The rules of this chapter are the language, and the compiler runs the function below" - a status note written as a section - fold `sum_below` into the loops paragraph.
- [TERM] "How to read the examples" (@L481): "Chapter 5 explains the scaffold itself." - a three-chapter forward dependency - goes away when chapter 5 comes sooner.
- [VOICE] mistakes table: "`mut` is a reserved word: a local needs no marker to be assigned" - a row for the Rust programmer - keep one row, move the others to an appendix "Coming from Rust".
**Verdict:** touch. Keep the rules and the runs; give them a circuit and move two lists out.

### Chapter 3: Your own types (`types`, @L817)
**Role today:** mixed (teaching in form, language reference in substance). After it the reader can declare `Option`, tuples, arrays, enums, structs, match on them and attach functions with `impl`.
**Contract today:** start yes: "Chapter 2 computed with numbers and flags. A model soon needs more: a result that may be missing, two results at once, a table of coefficients, a state with a name, a reading with its validity." End no: the chapter stops at "Try it"; nothing says what comes next or why.
**Designs and hosts:** no circuit. Three scaffold files (`option.msl`, `levels.msl`, `family.msl`), each a port-less module with one `on at(1u)`. CLI runs: 3. Python: 0. Rust: 0.
**Works and stays:**
- @L826: "MSL has no null and does not ask you to reserve a number such as −1 for "nothing"." The reason comes before the form.
- @L940: "Add a fourth variant later and this `match` stops the build until it has an arm for it, so a new case cannot be forgotten silently." A rule told by what it protects.
- @L1136: "That is the whole memory model: there is no allocation, no pointer and nothing to free." Short, complete, true to the spec.
- Try it: predictions with the answer in brackets ("`false`, 0 and `false`: `rising` is now `None`").
- The engineering flavour of the small examples (`Level` against `0.7 * VDD`, `Family::Ttl => 1.4`).
**Falls short:**
- [LANG] whole chapter: chapter 1 promises "Each chapter of the language builds one or two small circuits" and this one builds none - eleven sections of types before the reader has written a second circuit - fix: carry one small design (a threshold receiver or the window monitor of chapter 5) and let each type arrive when it needs it.
- [DRY] [TERM] @L890 "Fields of a record": "A function may close its parameters with a named variadic, `..fields: F`, where `F` is a type parameter of the function bounded by `RecordFields`." - one dense paragraph, no listing, and "type parameter" and "bounded" are chapter 4 terms - fix: move to the reference entry of `emit` (chapter 13, `std::records`).
- [LANG] [VOICE] @L1150 "What a model may not do": "References and pointers of any kind; the words `mut`, `ref` and `move`" and "`macro_rules!`, `println!`, `format!`" - a table of absences that only a Rust programmer can miss; the analog or digital designer learns ten things that do not exist - fix: move to an appendix "Coming from Rust (and from Verilog)".
- [VOICE] mistakes table: "`#[derive(Clone, Copy)]`", "`let xs: Vec<f64> = Vec::new();`", "`fn mean(xs: &[f64])`" - same audience assumption - fix: keep the rows a newcomer can make (E0180, E0184, E0143, the `100` literal), move the Rust rows to that appendix.
- [CLAIM] @L1171 Status: "Parsed and checked, and not run yet: functions generic over a length, and methods that take `self`." - chapter 4's status says "Every listing of this chapter runs where a top reaches it", and chapter 4's listings are methods with `self` and functions over a length; one of the two is stale - fix: settle against the final `spec-closure` code (waits for it).
- [REPEAT] @L1171: the `mean` function is printed twice in the chapter (Arrays, then "What the compiler runs today") - fix: one status line that names it.
- [REPEAT] @L1136 "Values are copied, never shared" is said again at @L1546 (chapter 5: "A value is copied wherever it is used, so no two names ever share one.") - fix: keep it once, where hardware is contrasted (chapter 5).
- [CLAIM] @L940 `Shape`/`area`, @L1009 `Reading`/`scaled`, @L1063 `switches_at`/`reads_high`: listings with no run and no output - fix: one bench that emits their results, as `option.msl` does.
- [TERM] @L1063: "what the blocks of a module share is written in its body (chapter 7)" - "blocks of a module" is not a term yet; harmless as a pointer, but it is a rule the reader cannot use here - fix: drop, say it in chapter 7.
**Verdict:** touch and split - the core (Option, enum, struct, patterns) is clear and stays; record fields, the `impl` limits, "may not do" and the Rust rows move to reference, and the examples hang on one design.

### Chapter 4: Traits and generics (`generics`, @L1224)
**Role today:** mixed, mostly language reference. After it the reader can declare a trait, write generic functions/types, const generics, `where`, closures.
**Contract today:** start yes: "You have used all three from the outside already. `Option<f64>` is a generic type with `f64` in its placeholder, `#[derive(PartialEq)]` provides a trait, and a signal of type `Bit<u8>` is a generic kind of wire." End no.
**Designs and hosts:** no circuit. One scaffold file (`clip.msl`). CLI runs: 1. Python: 0. Rust: 0.
**Works and stays:**
- @L1224: "Hardware repeats itself with small differences: a register is the same circuit for 8 bits or for an enum, a filter is the same loop for 3 taps or for 64" - the best motivation of the group.
- @L1405 "What the compiler builds from a generic item": the four-row table (`pick` twice, "nothing new: `T` = `f64` exists already") makes monomorphization concrete without the word.
- @L1429 "Generic hardware": the three-row bridge to chapters 6, 9, 7.
- @L1399: "`where` has this one meaning everywhere in the language: a condition that must be true."
**Falls short:**
- [ORDER] [LANG] whole chapter: it stands before the reader has seen a module, a wire or an equation; what chapters 5-11 need of it is to *read* `Bit<u8>`, `Option<f64>`, `Ladder::<3>` and a bound such as `T: Repr`; writing a trait, const-generic arithmetic (`[f64; N + 1]`) and `F: Fn(f64) -> f64` are first needed at `impl Resolve` (ch. 6), `Ladder<const N: usize>` and templates (ch. 7), `Dff<T>` (ch. 9) - fix: a two-page "reading angle brackets" early; the authoring half after modules and digital, driven by `Dff<T>` and `Ladder<N>`.
- [SPEC] @L1291: "Arithmetic and ordering have no trait; they belong to the numbers and to a derived `PartialOrd`." - spec Part I §3.7: "Each of `Add`, `Sub`, `Mul`, `Div`, `Rem` has the form `<Rhs = Self, Out = Self>`", and chapter 13 itself lists "`Add`, `Sub`, `Mul`, `Div`, `Rem`, `Neg` | The operators `+`, `-`, `*`, `/`, `%` and unary `-` on a type of your own" - fix: correct the sentence.
- [SPEC] @L1291: "numbers and `bool` have the traits of the other rows but not `Default`" (the other rows include `PartialOrd`) - spec Part I: "`bool` has no `PartialOrd`" - fix: say it per type.
- [DRY] [TERM] @L1291: "The trait is `BitAnd<Rhs = Self, Out = Self>`, and an `impl` that leaves its arguments out takes the defaults, as any generic use does." - generic parameters and their defaults are explained two sections later (@L1341) - fix: move the operator-trait paragraph after "Generic types", with a run.
- [CLAIM] @L1235 `Receiver`, @L1310 `pick`/`larger`/`overdrive`, @L1341 `Window`, @L1367 `dot`/`mean_of`/`widened`, @L1443 `at_middle`/`corrected`: no run and no output; the chapter's one run is `clip.msl` - fix: emit one result per section.
- [TERM] @L1507 Status: "a module over a type, a length or a nature is lowered once for each list of arguments a placement gives it" and "runs where a top reaches it" - "lowered", "placement", "top" are not explained yet (placement: chapter 7) - fix: plain words, or drop with the status box.
- [VOICE] mistakes table: "`fn over(r: &dyn Receiver) -> f64`", "`fn first<'a>(xs: &'a [f64]) -> f64`", "`<Family as Receiver>::LEVELS`" - every row is a Rust habit; none is a mistake of a reader who has never seen Rust - fix: Rust appendix.
- [JUMP] @L1443: "Every closure has a type of its own that cannot be written down, so the general form is a generic parameter with a bound that says how it is called" - the hardest sentence of Part 1 so far, for a feature whose first real use (`limit`, chapter 8) is four chapters away - fix: teach `|v| …` where `map` or `limit` first needs it; keep `Fn` bounds for the authoring half.
**Verdict:** move and split - precise and well written, but it is the chapter that most reads as "MSL explained" rather than "a circuit done"; a short reading part stays early, the rest moves behind the hardware chapters.

### Chapter 5: Values in hardware (`values`, @L1537)
**Role today:** teaching. After it the reader can write a clocked counter, report with `emit`, read records from the CLI, Python and Rust, carry an enum on a wire, and handle `None`/`x` inputs.
**Contract today:** start yes: "A value is data with no time: a number, a flag, an enum, a struct. Chapters 2 to 4 gave the rules of values." End no (ends at Try it).
**Designs and hosts:** blinky (clock + counter), window monitor (ramp, clock, zone enum), adder with an undriven input, four-state `Peek`, a sample-and-hold fragment. CLI runs: 5. Python: 1. Rust: 1.
**Works and stays:**
- @L1546: "`<-` is not `=`. `count <- count + 1;` does not change `count` now. It schedules the new value, and every read in the same reaction still sees the old one." The list "each place where a familiar form means something new" is the best teaching page of the group.
- @L1594: "the first record says `count = 0` although the line above it committed `count + 1`" - the surprise is shown in real output and then explained.
- @L1662: "\"A record is data, not text\" is a claim you can test." Host examples exactly where the idea lands (the standing rule, done right).
- @L1975: "A register with no reset value has no meaning that a number could express, because zero is a value like any other."
- @L1990: "The classic bug: an input nobody drives." A task, then the feature.
**Falls short:**
- [ORDER] whole chapter: under the title "Values in hardware" it is in fact the first digital chapter (clock, counter, `on`, `<-`, `after`), the reference of `emit`, the `Repr` rule, four-state logic and a sample-and-hold - five jobs; and it is the first chapter since chapter 1 in which something happens - fix: blinky + `emit` + the host tabs come right after chapter 1; `Logic`/`Option` on wires join the digital chapter.
- [TERM] @L1718 "eleven concepts": "`probe +> x` adds to a branch's flow or potential at every Newton iteration." and "`(t, n)`: at one time, microsteps run until nothing is pending, after the analog side is solved once at that time." - carrier (ch. 6 @L2114), elaboration (ch. 7 @L2386), Newton (ch. 8 @L2781), microstep (ch. 9 @L3315) are all used here first - fix: move the table to the end of chapter 10 as the recap it is, or to the cheat sheet.
- [TERM] @L1594 and @L1990: record tables print instants as "(0.5 µs, 0)" and the text says "the reaction runs in the microstep of the clock edge" - the second number and "microstep" are explained in chapter 9 ("A commit made at microstep n applies at microstep n + 1") - fix: print the time alone here, or one sentence on the pair.
- [CLAIM] @L1768: "The values of `v` are \"near\" on purpose. A reaction that runs on a clock edge reads the analog solution the solver had just before the edge" - the output under it prints `v=5.000000e-1`, `v=1.500000e0`, `v=2.500000e0`, exact to seven digits, so the listing does not show the claim - fix: drop "near" here and leave the point to chapter 10, or use a stimulus where the difference prints.
- [DRY] @L1740 "Where a function may be called": "one that probes a voltage or reads `now()` works where the solver is running; one that returns `Event`, like `handshake`, works where events go" - "where the solver is running" and "where events go" name no place the reader knows, and no refusal is shown - fix: one refused call with its code, or move to chapter 13.
- [CLAIM] [TERM] @L1740 Good to know: "`fn f(x: f64) -> f64 { noise(x) }` is an error ... write `module f(x: f64) -> f64 { noise(x) }`" - no code for the error, and a module with a result is chapter 7 (@L2507) - fix: move to chapter 7.
- [CLAIM] @L2079 `SampleHold`: no run, no output - fix: run it (it is the fragment chapter 14 later breaks on purpose).
- [REPEAT] @L1546 and chapter 9 @L3275 "The one rule: reads see the past": the commit rule is taught twice in full - fix: teach once, recall once.
- [VOICE] mistakes: "`println!(\"count = {}\", count);`" - Rust row again.
**Verdict:** rewrite as a split - the content is the strongest of the group and nearly all of it stays, but under its real names and earlier: "first digital design and `emit`" (to the front), "what a wire may carry" (`Repr`, `Option`, `Logic`, with digital).

### Chapter 6: Natures and carriers (`natures`, @L2114)
**Role today:** mixed. After it the reader can choose among `Bit`, a resolved nature, `Electrical` and `VSignal`, declare signals and ports, build a shared open-drain line, and declare a nature (thermal, mechanical).
**Contract today:** start yes: "You have used three already: the node `vout`, the clock `clk` and the register `count`." End no (the last section points to chapter 10, the chapter does not close).
**Designs and hosts:** alarm line with two open-drain drivers and a pull-up (run), self-heating resistor, DC motor with a load, valid/ready `Slice`. CLI runs: 1. Python: 0. Rust: 0.
**Works and stays:**
- @L2123: "Think about real wires. A logic net driven by one gate holds one value and has one owner." The four-column table that follows is the map of the whole language.
- @L2196: "Three records, not four. ... That is the question a debug print should answer: not \"what did I write\" but \"what does the wire hold\"."
- @L2299 Motor: "The bound does the checking: `speed` takes any nature whose potential is an `AngularSpeed`, so `speed(p)` on the electrical side is an error and not a wrong number."
- @L2277 `HotResistor`: two physical worlds in eleven lines; a design a reader wants to make.
**Falls short:**
- [JUMP] [ORDER] @L2138 "How a nature is declared" comes second, before any use: "impl Potential<Voltage> for Electrical { const UNITS: str = \"V\"; const ABSTOL: f64 = 1u; }" - the reader has only placed `Electrical` and `Bit`; trait impls with associated constants are chapter 4's hardest part - fix: use first (signals, ports, the alarm line), declare last ("A nature of your own" is the right place for these eight lines).
- [DRY] @L2153: "A signal of `Thermal` could call a method its nature gives it, `t.celsius()` for an `impl Thermal` that writes one, as a number can call its own methods." - a hypothetical with no listing in a paragraph of rules - fix: cut, or show it in the `HotResistor` example.
- [TERM] @L2161 Signals: "signal sda:   Sda;                          // resolved: any number of drivers, no value of its own" - `Sda` is declared nowhere in the Book before this line - fix: use `AlarmLine`, after the example.
- [TERM] @L2179 Ports table: "bundle | `tx: Stream<T>`, `rx: flip Stream<T>` | a bundle carrier or literal" and "operand, after the others, of a module that returns a value (chapter 7)" - bundle and `flip` are explained at @L2334, operands in chapter 7 - fix: two rows now, the other two where they are taught.
- [TERM] @L2161: "Until the signal changes again, `prev()` is that initial value." and "A model that wants to act at the start says so with `init()`." - both named, neither shown (first shown in chapter 9) - fix: move the sentences to chapter 9.
- [CLAIM] @L2299: "the shaft settles at 133.3 rad/s, and the motor draws 2.67 A" - the numbers are right by hand, but no bench and no run are shown; same for `HotResistor` ("the solver finds the temperature at which the power in equals the power out") and `Slice` - fix: an `op` run of each, three lines of output.
- [LANG] @L2153: the `Resolve` theory ("`resolve` is a function and not a module, and the library declares no net nature, for one reason: what the drives mean is the model's business") comes before the alarm line that needs it - fix: the task first ("two sensors, one line"), the capability as its answer.
**Verdict:** touch - the examples are right and stay; reorder to use-then-declare, give the motor and the hot resistor a run, and move the stray rows.

*This chapter is the sample: `sample.html` rewrites it to the rubric.*

### Chapter 7: Modules and hierarchy (`modules`, @L2386)
**Role today:** mixed: teaching for its first half (netlist, ladder, paths, modules with a result), reference for the second (templates, alias in four sections, multiplicity).
**Contract today:** start no: it opens with a definition, "A module is ports, params and a netlist of signals and instances, all fixed at elaboration", not with what the reader can do. End no.
**Designs and hosts:** RC ladder of `N` sections (run: op, dc sweep), `lowpass`/`SlowBuffer`, `PiAw` controller, switched-capacitor integrator, DRAM bank and `DiffPair` templates, `Divider`/`Bank`/`Binned` alias benches. CLI runs: 2 commands, 1 output. Python: 0. Rust: 0.
**Works and stays:**
- @L2395: "A module body is not a sequence of statements. It is a list of things that exist."
- @L2414: "The capacitor of the middle section is `LadderTop.lad.sec[1].c1`, and its param is `LadderTop.lad.sec[1].c1.c`." Paths taught by one real name.
- @L2507: "`y` reads itself. `let y = idt((x - y) / tau);` is the differential equation `dy/dt = (x − y) / tau`, written directly."
- @L2652 alias: the divider numbers ("the node `b` settles at 7.5 V", "about 2.857 V") make the binding order checkable by hand.
- Good to know @L2507: "Two calls with equal arguments are two integrators."
**Falls short:**
- [CLAIM] @L2470: "Swap the DC source for the `Step` of chapter 1" - chapter 1's source is `StepSource` (@L261); `Step` is chapter 1's bench - fix: the right name, and show the swapped line.
- [CLAIM] @L2470: the `half` stream is printed as "stage = 1   t = …" with "The times are left for you" - the one result that shows a ladder doing something is withheld, and the "Run it" box runs `op` and a DC sweep whose lesson is "the output equals the input at every point of the sweep" - fix: run the transient, print the three times, keep the Elmore estimate as the Try it.
- [JUMP] @L2599 Templates: "module MemoryBank<C: Fn(Cell), const ROWS: usize, const COLS: usize>" then "`N: Mosfet + Fn(Electrical, Electrical)`" - from a three-resistor ladder to modules as generic params bounded by call shape and a trait, with no run; the stand-in models ("potential(d) +> k * v(g) * v(g);") are not circuits anyone would check - fix: move to a later chapter on swappable parts, with one real pair of models and a run.
- [DRY] [ORDER] @L2728 "What the host sees": "The metadata also lists each alias with its target and bindings as written and the instances placed through it" - host reference with no listing, inside a language chapter - fix: to the host chapter (23), with the call that prints it.
- [LANG] @L2652-@L2728: alias takes four sections, about a quarter of the chapter, for one convenience - fix: one section here (name, override, 7.5 V); chain, alias-as-value and the error codes to the chapter where a PDK or the SPICE library needs them.
- [ORDER] [TERM] @L2736 Multiplicity: "Multiplicity and temperature. No instance carries an implicit param: the run sets one temperature and one multiplicity, and a model reads them." - the section repeats its heading, reads as spec text, and uses `--simparam` (chapter 15) and ngspice's defaults with no circuit that needs them - fix: to Part 3 (SPICE library), where `m` matters.
- [CLAIM] @L2507 `SlowBuffer`, `PiAw`; @L2560 `ScIntegrator`: no run here ("Chapter 8 walks through what the solver does with it") - fix: one transient of `SlowBuffer` at least; the value module is the chapter's best idea and never moves on the page.
- [TERM] @L2560: "A SAR ADC hangs a parasitic capacitor on the output node of its DAC this way: `analog for SarAdc { charge(qpar) +> cpar * v(dac.core); i(dac.core) +> ddt(qpar); }`" - a design the Book has not shown - fix: use the ladder (`lad.tap[1]`).
**Verdict:** split - "building a design from parts" (netlist, ladder, `pub`, paths, modules with a result) is teaching and stays early; templates, the alias chain, host metadata and multiplicity become a later chapter or reference.

### Chapter 8: Analog behavior (`analog`, @L2781)
**Role today:** teaching, with a reference tail. The reader writes a nonlinear device, builds a clipper, prints its waveform and traces Newton.
**Contract today:** opens yes; closes no.
**Designs and hosts:** the diode clipper (whole, run, plotted), a switch, a nullor, coupled inductors, a pulse stage, a junction with charge. CLI 2 runs, Python 1, Rust 1.
**Works and stays:**
- The one picture (@L2788): "an `analog` block is straight-line code that runs at every Newton iteration and remembers nothing between iterations."
- The clipper's check (@L2882): "At 0.6 V the diode carries about 0.12 mA, which drops 0.12 V over the resistor, so the input is at 0.72 V: the record confirms the hand calculation."
- "The waveform in a program" (@L3010): the host answers a question the plot cannot. *A program answers "how high does it go", and the answer is a number you can test.*
- The table of three outputs (@L3082): waveform, moment, trace.
- "A value has no memory; a carrier has" (@L3184).
**Falls short:**
- [CLAIM] `stream clip` (@L2876) and `stream newton` (@L3072): hand-drawn tables, "vd = …   id = …" - the trace, the tool for "a circuit will not converge" named in the Goal, is never run - run the clipper with `--stream newton` and print the first lines.
- [JUMP] "A few more shapes" (@L3105): "a node of a helper nature holds a free unknown, and its flow is the residual the solver drives to zero" - a nullor through a nature with trait impls, no run, no circuit around it - move to the reusable-models part, with a bench.
- [JUMP] "A device that takes a law, and one that takes a waveform" (@L3136): "Give the module a type parameter bounded by `Fn`" - templates and closures before the reader placed a library source - lead with `VoltageSource { waveform: pulse {…} }` as a user, move the authoring to later.
- [CLAIM] the same section: "With 1 V at its input it gives `2·tanh(3)`, 1.99 V." - no run.
- [DRY] "The operators" (@L3164): an eleven-row table, "These are the tools of the trade" - reference inside the path - keep the four the chapter used, point to the library reference for the rest.
- [ORDER] "Walkthrough: the switched-capacitor integrator" (@L3227): "Go back to `ScIntegrator` in chapter 7." - a walkthrough of a circuit that is never run, in either chapter - give it a run or move it to the simulation chapter.
- [CLAIM] noise (@L3221): three lines of listing, no run; noise has no run in Part 1 at all.
**Verdict:** rewrite the second half; keep the clipper, the host box and the trace.

### Chapter 9: Digital behavior (`digital`, @L3266)
**Role today:** teaching. The reader writes clocked logic (counter, debouncer, PWM), checks it and gets a verdict from a program.
**Contract today:** opens yes; closes no.
**Designs and hosts:** counter, SR latch, phase detector, debounced button, PWM with a check, four resolved nets, a flip-flop, a pipeline. CLI 5, Python 1, Rust 1.
**Works and stays:**
- "The one rule: reads see the past" (@L3275): "Why 254 and not 255?"
- The habit (@L3299): "one `emit("state", …)` at the top of a clocked reaction gives you the whole history of the block, one row per edge."
- The debouncer read "as a hardware designer would read RTL" (@L3420).
- "From print to check" (@L3521): print, then `require`, then `piperine test`, then the verdict in a program.
**Falls short:**
- [CLAIM] `stream state` (@L3290, @L3431): hand-drawn, with instants "(254.5 µs, 0)" - the command prints `@2.545000e-4 …`; the real output of the counter is never shown - print the tail of the real run.
- [JUMP] "Many drivers: resolved nets" (@L3589): four natures, `Driven`, strengths, `Resolve<X, V>`, `others()` (never explained) in 120 lines with no run - it doubles the chapter's difficulty at its end - one net here, run (the I2C line), the rest to the reusable-models part.
- [DRY] "The rules of a microstep" (@L3315): "Five rules govern it" - a list before the reader has seen a second microstep - keep rule 1 here, bring the others in where an example needs them.
- [REPEAT] `Osc` is listed three times in the chapter and "the `Osc` of chapter 5" is needed to run the first example - list it once.
- [CLAIM] "Walkthrough: a flip-flop with async reset" (@L3712) and `MacPipe`: no run.
**Verdict:** touch, and split the resolved nets.

### Chapter 10: Mixed-signal (`mixed`, @L3776)
**Role today:** teaching. The reader connects the two sides both ways and closes a loop: a buck converter with a digital controller.
**Contract today:** opens yes ("You will be able to say, for any record in your debug streams, which analog solution it saw."); closes no.
**Designs and hosts:** the cycle counter, a comparator, `D2A`, the buck loop with its acceptance check, a delta-sigma modulator, a SAR ADC outline. CLI 3, Python 1, Rust 1.
**Works and stays:**
- "A measurement in a program" (@L3860): "The bench counts the cycles; it does not measure them. A program can".
- "Which analog value does a reaction read?" (@L3938): sampler, comparator, oscilloscope.
- The controller read line by line (@L4044), and the print turned into the acceptance test.
**Falls short:**
- [CLAIM] the buck's start-up (@L4056): the drawn table says "the duty climbs, the output follows" and jumps from 70 µs to 7 ms; the real output under it shows `vout=-7.747872e0` at 150 µs - the converter swings to −7.7 V and the text does not say so - say it, and say why (ideal switches conduct both ways; the loop is slow), or soften the start.
- [CLAIM] the cycle counter (@L3841): "And the microstep is 1, not 0. That number is the story of the instant" - the number is in no output the chapter prints - show the two JSON Lines records, or drop the claim to the level of the output.
- [ORDER] the buck (@L3979): "a pulse timed directly instead of a counter-based PWM" - chapter 9 built that PWM one chapter earlier - place chapter 9's `Pwm` in the loop, or say why not in one sentence.
- [CLAIM] the delta-sigma walkthrough (@L5308) and `SarAdc`: no run, no bench.
- [VOICE] `Status` (@L5361): "starts from its `.msl` and regulates at 0.8 V within 3 mV" - another converter's result, in a status note.
**Verdict:** touch. The spine design of the Book starts here; make that explicit and make its first run honest.

### Chapter 11: Inside a simulation (`simulation`, @L5389)
**Role today:** teaching. The reader can say what the solver is doing and why a run is fast, slow or stuck.
**Contract today:** opens yes, and is the only chapter that names its reference twin ("Read chapter 20 when you want the rule; read this one when you want to see why the rule is there."); closes no.
**Designs and hosts:** one divider from first section to last; a circuit with no operating point; the `tune` project. CLI 9, Python 4, Rust 4.
**Works and stays:**
- "From a circuit to equations" (@L5468): *A simulator does not "follow the current around".*
- The step controller (@L6132): "Quiet stretch: grow." "Getting busy: shrink." "Too much: reject."
- "What the knobs actually do" (@L6832) and the table of three runs: "When you want more accuracy, ask for accuracy".
- "Reading a failure" (@L6857): what the solver was doing, where to look.
- 17 figures, each under the paragraph it serves.
**Falls short:**
- [VOICE] Goal (@L5393): "You do not need to know how to build a solver. You need to know what yours is doing with your model." - the phrase the standing rule forbids - cut the first sentence.
- [ORDER] "Many points from one run" (@L5619): grid, Monte Carlo and search, 250 lines between "equations" and "Newton" - it interrupts the chapter's own line, and chapters 35, 37 and 38 teach each again - move it to open Part 4.
- [TERM] "Why a fast clock makes a run slow" (@L6772): "The buck converter of chapter 15 is the worked case." - the reader has not met it; chapter 15 comes four chapters later - use the buck of chapter 10.
- [TERM] "Let the search choose" (@L5791): `target` appears with one clause of explanation; margins are defined in chapter 35 - goes away with the move.
**Verdict:** touch. Keep whole; move one section out, cut one sentence.

### Chapter 12: Files, modules and packages (`packages`, @L6883)
**Role today:** teaching, task-first. After it the reader can split a design over files, write a manifest, add, lock, update and remove dependencies, and open a project from a program.
**Contract today:** start yes: "Until now every example was one file. Real designs are not". End no.
**Designs and hosts:** `lowpass` (three files), `tuner` (two sections, depends on `lowpass`), `amps` (git dependency), a `MeasuredDiode` fragment. CLI: about 12 commands with real output. Python: 1. Rust: 1.
**Works and stays:**
- @L6892: "Splitting a design changes nothing about its instances: the capacitor is still `Bench.lp.c1`".
- @L7100-@L7254: the `tuner` story (add by path, add by git, a branch that moves, `--locked`, `--offline`, remove), every step with the output the binary prints. This is the model of a task-first section for the whole Book.
- @L7193: "This is the point of a lockfile: what you simulated yesterday is what you simulate today."
- @L6892 host tabs: "`piperine.Session(\".\", \"op\")` of the earlier chapters is the short form of the two steps `Project.open` and `project.session`".
- @L7288: name collision with both ways out shown.
**Falls short:**
- [SPEC] @L7272: "`include_str` is for data. It is allowed only in a `const` initializer" - spec Part VI §21 rule 1: "`include_str` is legal wherever an expression is, because its result has stage `const` when its path does" - fix: state the spec's rule (the path is known at elaboration).
- [REPEAT] "a hardware module and all its behavior blocks are in the same file" appears at @L6892 (bullet), again at @L7038 ("A hardware module and all its behavior blocks must be in the same file."), again in the mistakes table (E0401), and already in chapter 7's table - fix: once, plus the mistake row.
- [REPEAT] [DRY] @L7038 "Namespaces: mod, use, pub": one paragraph that restates the bullets of the example and chapter 3's "Paths and visibility" - fix: keep only what is new (`pub use`, `self`, `super`), each on a line of the `adc` tree.
- [DRY] @L7022 "A bigger project on disk", @L7049 "The manifest": each opens on a listing with no sentence of purpose, and the `adc` project is never checked or run - fix: one lead sentence each; or show `piperine tree` of `adc`.
- [VOICE] @L6892 Status: "Crates and packages are implemented: the object model resolves names across crates, and `piperine-project` reads `Piperine.toml`" - talk about the implementation's crates, of no use to the reader, and the runs above already prove it - fix: delete the box.
- [VOICE] @L7022: "exactly like `name.rs` and `name/mod.rs`" - assumes Rust - fix: drop the comparison.
- [CLAIM] @L7272: "table_model(v(a, k), IV, \"3E\")" with the comment "cubic, error outside" - the control text is explained nowhere before, and nothing runs - fix: a run of `MeasuredDiode` with a small table, or a pointer to where `table_model` is taught.
**Verdict:** touch - already close to excellent; fix the `include_str` rule, cut the repeats and the status box.

### Chapter 13: Core and standard library (`core-std`, @L7340)
**Role today:** reference, by its own word: "This chapter is a tour, not a lesson: read the first two parts, then skim the tables and come back when you need a name."
**Contract today:** start no (it says how to read it, not what the reader has). End no.
**Designs and hosts:** fragments only (`Tour`, `Rc`, `Latch`, `DacRamp`, `Board`, `Pad`, `Reg`, `Probe`, `Watchdog`, `Lowpass` by `convolve`). CLI runs: 0. Python: 0. Rust: 0.
**Works and stays:**
- @L7340: "The core is what only the simulator can provide: reading a voltage, taking a time derivative, locating a crossing. Everything else, `idt`, `transition`, `Setup`, is ordinary source code written in the language".
- `std::diagnostics`: "None of these is magic. Each is one line over `emit`, `finish` or `check`" with the four-row equivalence table.
- `Watchdog`: the "debugging kit" as one real module.
- @L7658 `convolve`: the worked low-pass ("0.368 V at 1 ms", "its gain is `1/√2` and its phase −45°") and "Prefer the cheaper tool when there is one."
- @L7778: "A library item has no privilege."
**Falls short:**
- [CLAIM] unmet promise: chapter 2 says "The methods a number has, such as `abs`, `min`, `sqrt`, `exp` and `checked_add`, are a fixed list; chapter 13 has it", chapter 3 says "The methods of arrays, such as `iter`, `sum`, `map` and `contains`, are a fixed list; chapter 13 has it" and "The methods of the built-in types are a closed list, given in chapter 13" - chapter 13 has no such list, only "such as `x.sqrt()`, `n.checked_add(1)` and `ready.then_some(v)`" (@L7706); the cheat sheet has none either; the spec has them (Appendix H, 75 methods) - fix: add the method tables (numbers, `bool`, `Option`, arrays, ranges, iterators).
- [DRY] @L7698-@L7710 (`std::sequences`, `std::option`, `std::numbers`, `std::complex`): "Both are `extern \"intrinsic\"` structs: the engine holds their values, and no struct expression makes one." - four paragraphs on how the library is declared, none on what the reader may call - fix: replace by the tables above.
- [DRY] [ORDER] @L7714 "Implemented by the engine": "Fifty-two library items have no body to read." and a 52-row table ("`bool` | Holds a truth value.") - of use to someone building on Piperine, not to someone looking for a name - fix: to Part 2.
- [ORDER] [JUMP] @L7658 `convolve`: a tutorial on memory kernels of lossy lines ("its second integral `K`, with `K'' = k` and `K(0) = 0`") in the middle of a library tour - fix: to the analog chapter or to "Transmission lines" (chapter 33), with a run.
- [TERM] @L7611: "`Try`, `ControlFlow` | How `?` leaves a value" - no chapter before this one writes the operator `?`; same for "`Omittable`, `Lift`", "`Reversible` | What `rev` needs", "`zip`", "`fold`" - fix: teach `?` where `Option` is taught or drop the row to the spec.
- [REPEAT] @L7488 `std::nets`: the `IrqLine`/`IrqSource`/`Board` listing is chapter 6's `AlarmLine`/`OpenDrain`/`Alarm` under other names; "A `Bit` is never connected to an `Electrical` node for you" (@L7519) and "a `Bit` that starts high has not risen" (@L7432) repeat chapter 6 - fix: refer back.
- [CLAIM] "every one of those modules is a complete file" - none is run and none shows an output - fix: either run two or three (the `Watchdog`, `DacRamp`) or stop promising.
- [DRY] the namespace tables give one line per name with no signature: "`slew` | Follows a signal with a bounded rate of change." - a reader cannot call it from this - fix: add the signature column (the spec's §22 has them).
**Verdict:** move and split - it is reference and says so; move to the reference part, add the method and signature tables it is cited for, send `convolve` to an analog chapter and the engine table to Part 2. The `log`/`require`/`Watchdog` kit is teaching and belongs with chapter 14's debugging method.

### Chapter 14: Reading errors (`errors`, @L7808)
**Role today:** mixed: a short lesson (worked example, an error in a program, the debugging method) and two code tables.
**Contract today:** start no (opens on the code format: "Every error condition has one code, `Eppnn`"). End no.
**Designs and hosts:** the sample-and-hold of chapter 5 with three mistakes; `broken.msl`. CLI: 2 commands, 1 real output. Python: 1. Rust: 1.
**Works and stays:**
- @L7842: "Here is a first attempt at the sample-and-hold of chapter 5, written the way a newcomer would." Three errors, three one-line fixes.
- @L7935: "the method of this book is always the same: make the model say what it sees, then compare with what you expected." The symptom table is the most task-first page of these chapters.
- @L7935: "keep the useful prints and turn the expectation into a `require`".
- @L7871: the same failure as a value in Python and Rust, with "`str(error)` is the whole text of the shell tab".
**Falls short:**
- [CLAIM] @L7935 symptom table, column "Chapter": five of eight rows point to the wrong chapter. "A state machine takes a wrong turn ... | 7" (state machines: chapter 9); "`on settle() { emit(\"wave\", …) }` ... | 6" (chapter 8, @L2859); "A sampled value is \"one step old\" ... | 8" (chapter 10); "The solver fails to converge, or crawls ... | 6" (chapter 8); "Compare the microstep numbers ... | 7, 8" (chapters 9, 10). The numbers are from an older chapter order - fix: correct them, and make them links so a reorder cannot break them again.
- [CLAIM] @L7808: the first two diagnostics are drawn in a format the tool does not print ("error[E0210]: mismatched types ... --> sample_hold.msl:2:29") and the text admits it: "These two renderings are illustrative. The exact wording is the tool's" - the real format is on the same page (@L7871: "× `Resistor` has 2 port(s), found 1 connection(s)") - fix: replace both by real, held output.
- [CLAIM] @L7842 Run it: "The diagnostics come on the error output, each with its code, the file, the line and the source excerpt, as in the two renderings at the top of this chapter" - the three diagnostics of the worked example are never shown - fix: print them.
- [REPEAT] [DRY] @L7954 "The codes you will meet first": 33 rows in no order (E0900, E0901, E0161 ... E0430, then E0171, E0175, E0250 ... E0180, E0602), nearly all already in a chapter's own mistakes table - fix: sort by code, move to the cheat sheet or an appendix, keep ten here.
- [DRY] @L7838: "An error belongs to one of five phases: package (reading manifests and dependencies), parse, elaboration ..., run ... and host" - one sentence, no example of a run or a host error; the run-time table at the end ("E0503 | A solve is singular") has no listing either - fix: one real run-time failure (a floating node, E0503) shown from the CLI.
- [ORDER] the debugging method (@L7935) is used from chapter 1 on and stated at chapter 14 - fix: state it early (with `emit`), and let this chapter be the collected table.
**Verdict:** touch - fix the chapter numbers and the invented renderings (both are precision defects), show the worked example's real output, move the long code table to reference.

### Chapter 15: The command line (`cli`, @L8014)

**Role today:** mixed: a reference (commands, every run key, output shapes, exit codes) that also holds
the Book's only tutorial for six analyses and five tools. After it the reader can name every command and
every key, and has run `tf`, `pz`, `sens`, `pss`, `sp`, a Fourier table, a raw file, `info`, `repl`.

**Contract today:** opens well, yes: "You have used `piperine run` since chapter 1. This chapter is the
reference behind those boxes". Closes no: the last thing is a "Try it"; nothing says what comes next (Part 2
starts on the next line with no bridge).

**Designs and hosts:** the RC project of chapter 1 (repeated whole), `lowpass.msl` (divider + capacitor),
`pulse.msl` (square wave over RC), `twoport.msl`, `Watched`/`Meter`, the full buck (`startup`). CLI: about
30 commands with output. Python: 2 (CSV, metadata). Rust: 2 (the same two).

**Works and stays:**
- "What a run prints" @L8263: "Always in this order: a header line, `run <name>: <analysis>, top <Top>`; the record lines, each printed as its record is written; one empty line; the table." A rule, then the run that shows it.
- The current of a part @L8263: "Read the two columns against each other. At time 0 the capacitor is empty, all of the 1 V stands across the 1 kΩ resistor, and 1 mA flows." Circuit reading, not tool description.
- Fourier and S-parameters @L8713: "At high frequencies nobody touches a node with a probe. You send a wave down a cable into one port of the circuit" and "The even rows are nothing. The second half of this wave mirrors the first". This is the best teaching prose of the chapter; it is the model for the rewrite.
- Operating-point variables @L8854: "You wired nothing and emitted nothing; you gave a value a name."
- "The same, from a program" @L10355: the map shell / Python / Rust / chapter in one table. Stays as the index of the host boxes.
- The mistakes table @L10376 and the exit codes: complete and exact.

**Falls short:**
- [ORDER] "Five more analyses" @L8713: "Beyond `op`, `dc`, `ac` and `transient`, a run can ask for the small-signal transfer function, the poles and zeros, the sensitivity of a node to params, the periodic steady state, and the scattering parameters." - `pss`, `sp`, `--fourier` and `--raw` appear in no other chapter of Parts 1, 4 or 5 (`tf` and `sens` only in the solver chapter 20); five analyses are taught inside a tool reference, on toy files saved "anywhere", after the reader has finished the language - move each to the teaching chapter of its question (see (a)) and keep here one row each.
- [ORDER] "Describing a design: piperine info" @L8854: "The last table is the one to look at when a model has more to tell than its voltages." - operating-point variables are a modelling feature (a top-level `let` of an `analog` block is printable) taught only here and then relied on by chapters 28 and 36 - teach it in chapter 8, keep `info`'s columns here.
- [ORDER] "What a run prints" @L8263: "The instance does not have to be a source. Any part that joins two nodes can be asked for its current" - `--print 'i(r1)'` is in no other chapter; the reader measured circuits through chapters 8 to 11 without it - move to chapter 8.
- [REPEAT] "A project, its benches and its runs" @L8045: "This is the project `piperine new rc` writes, the RC low-pass of chapter 1, file for file." - `Piperine.toml`, `src/lib.msl` and `benches/step.msl` are printed whole a second time (56 lines of MSL the reader typed in chapter 1), and the `Monitor` block a third time under "Records" @L8362 - show the tree and refer to chapter 1.
- [REPEAT] "Records: your emit, live" @L8362: "`emit` is the print function of MSL, and the command line is where its output lands." - chapter 1 ("Seeing what your model does: emit") already taught the record line; here the same 10-line output is printed four times with one line selected each - keep the filter table and the JSON Lines format, cut the re-teaching.
- [DRY] "The run table" @L8148: "That listing shows the keys side by side; it is not a run you could execute, because each analysis reads only its own numbers and a key outside its analysis is an error." - a 44-key listing that cannot run, followed at once by a 47-row table of the same keys - keep the table (it is the reference), drop the listing or split it into one runnable table per analysis.
- [DRY] "Five more analyses" @L8713: "the run drives the instance's potential branch, else its switch branch (a potential contribution under a condition), as a voltage source, else its one flow contribution by a unit current across that contribution's two nodes, the gain then in volts per ampere, and refuses with `E0801` an instance with neither branch and no flow contribution or several." - one sentence of five rules before the reader has seen a single `tf` run - give the run first, then the rule as a list of three cases.
- [DRY] "A project, its benches and its runs" @L8045: "A top may have digital `in` ports. Such a port starts at its `= value`, else at the value a host program gave it, else at the `Default` of its type; with none of the three the run is refused with E0187. A top with an analog port is refused." - four rules, no example and no reason a reader would have such a top - give the case (a host driving a top) or cut to a pointer to chapter 23.
- [TERM] `piperine info` output @L8854: the column `gradient` ("structural  gradient ... false       yes") is printed and never explained; the text explains only `origin`. First explained in chapter 36 (slopes) - one sentence with a forward reference.
- [TERM] "The other commands" @L8940: "A `target` is an objective that reports and never fails." - fine as a reminder (taught in chapter 11), but "objective" is the word of chapter 37, not yet read - say "a `target` (chapter 11)".
- [CLAIM] "A bigger project" @L9061: "Then it simulates 600 µs of a circuit switching at 500 kHz with a 200 MHz clock, a couple of minutes on a laptop." - a duration with no measurement behind it, and one that the solver work in progress moves - cut the number or cite the measured figure.
- [JUMP] "A bigger project: the buck converter" @L9061: "It is the bigger sibling of the converter of chapter 10" - a 60-line bench with `Host`, `Osc`, `Fault`, `Mode`, a setpoint register and a supervisor arrives with two sentences of introduction; the reader has not been told what the blocks are - either walk the bench or say plainly that the design is read in chapter 39 and only the run keys matter here.
- [ORDER] the chapter's position: "You have used `piperine run` since chapter 1." - a reader meets `--csv`, `--plot -`, `print_step`, `piperine test`'s verdict lines and the lone-file rules 14 chapters after first needing them; the reference is in the right place, the first use of each is not.

**Verdict:** move or split. Keep the reference (command table, run-key table, output shapes, files, exit codes, mistakes) as it is, close to word for word; move the six tutorials into the teaching chapters where the question arises; remove the three repeats.

### Chapter 16: Cheat sheet (`cheatsheet`, @L10426)

**Role today:** reference. One screen of syntax cards, each a listing that runs.

**Contract today:** no goal callout, and none needed: "One screen of syntax. The rules of the value language are in chapters 2 to 4, and each hardware form has its own chapter." No closing.

**Designs and hosts:** none (cards). CLI: one card of commands. Python 0, Rust 0.

**Works and stays:**
- The cards themselves: 10 of 15 are `run` in the inventory (`piperine/book::cheat_sheet::*`), so the sheet cannot drift from the language.
- The closing table "Write | Where | Applies" @L10560: "`let x = expr;` | anywhere | writes nothing; names an expression" - the four write forms on four lines.
- "Where names come from" @L10506: reserved / core / prelude in three lines.

**Falls short:**
- [CLAIM] "Many runs from one" @L10541: "# one more key in a run: chapters 11 and 26" - there is no such chapter 26 for this; `sweeps`/`mc`/`optimize` are chapter 11 and chapters 35, 37, 38 (the `exploring` chapter still carries the old number in its HTML comment). A stale cross-reference - fix the number; the rewrite should make chapter references checked (by id, not by number).
- [ORDER] position: it closes Part 1 after the 74 kB command reference and just before "Part 2, In depth" - a cheat sheet is looked up, not read in sequence - appendix (see (c)).
- [TERM] "Templates" @L10496: "cell: C;                               // C: Fn(Cell)" - acceptable on a cheat sheet, but there is no chapter pointer on any card; every card should carry its chapter (the intro promises "each hardware form has its own chapter" and names none).

**Verdict:** keep, and move to an appendix; fix the stale reference and add a chapter pointer per card.

### Chapter 17: The object model (`pom`, @L10579)

**Role today:** reference with a short tour. After it the reader knows what a `Design` is and what it does not do.

**Contract today:** opens yes: "Everything so far was about writing models. This chapter is about reading them by program." Closes no (ends on a "Try it").

**Designs and hosts:** `Front` (comparator with hysteresis into a flip-flop), 21 lines. Rust: 1 listing of queries (inventory verdict `shown`, not run). CLI 0, Python 0.

**Works and stays:**
- The hook @L10579: "it is the precise version of a question you ask all the time while debugging: \"who drives this signal?\""
- "The promise" @L10590: "A generation `for` stays one `for`, never unrolled; a `let` stays a `let`."
- The mistakes table: "You expected | What the object model does" - four wrong expectations, each answered; all four are `holds` claims.

**Falls short:**
- [CLAIM] "A short tour" @L10601: "With the design built, you ask it questions in Rust. These lines are from the POM's own tour:" - the goal promises "you can ask a design questions from Rust", but no line shows how a `Design` is obtained (the builder call, the crate to depend on); `build()` is named later without a receiver. The listing is `shown` in the inventory, so its eight assertions are not held by a Book test - show the three lines that build `design` from the `Front` source and run the listing.
- [TERM] "A short tour" comment: "// The `above(..)` calls are instances of a module" - true and surprising (two instances from two event calls); it is asserted, not explained - one sentence, or a pointer to chapter 10 where `above` is defined.
- [DRY] "What it is and is not" @L10635: "A plain value. A `Design` is `Clone`, comparable with `==`, `Send + Sync` and serializable to JSON." - five properties with no use shown - say what each buys a tool author in half a line, or leave as reference (acceptable in an appendix).

**Verdict:** touch. Short, honest and well aimed; add the build lines, hold the tour by a test, and place it with the other tool-author reference.

### Chapter 18: The device ABI (`abi`, @L10685)

**Role today:** mixed: about 45 % teaching (the ideas, two devices followed through every phase), 55 %
reference (structures, catalogues, validation rules). After it the reader can read a shape printed as
text and say which code the solver calls in each phase.

**Contract today:** half. It opens by saying who it is for and what follows: "You never write against
this interface when you write MSL; the compiler does it for you. This chapter is for the day you want to
know what your module becomes, or you want to bring a device that was not written in MSL." and "Chapter
19 then writes devices, step by step." It does not say what the reader already has from Part 1 (the
Newton, checkpoint, landing and microstep of chapter 11, all used freely). It closes on a Try-it with no
line about what comes next.

**Designs and hosts:** a resistor and a D flip-flop (MSL, 2 lines each, with their printed shapes), a
3 V divider of 1 kΩ and 2 kΩ, a host write refused by a `where`. No CLI run, no Python, no Rust host:
0 / 0 / 0. The sentences "Run the operating point and the middle node sits at 2 V" (@L10927) and "Hold
`d` high and raise the clock at 1 µs" (@L10949) ask the reader to run something and give no command.

**Works and stays:**
- "A device has no memory" (@L10715): the best section of Part 2. "This sounds like a restriction. It is what makes the interface small, because of what the solver can then do without asking the device anything" then six consequences (undo, redo, skip, run ahead, parallel, test). A rule, with its reason, before any structure.
- "Two devices to keep in mind" (@L10748): "Meet them before any definition, so that each definition has something to point at." The printed shapes are held by `tests/book/listings/device_shapes.txt`.
- "How the solver uses a shape" (@L10886): the two devices through load, bind, DC, transient, crossing, events, AC, host write. The flip-flop's edge in five numbered steps (@L10949) is exactly the growing example the idea file asks for.
- "Where does X go?" (@L11622) and "What your MSL becomes" (@L11656): "I have this; where do I put it?" is a task-first table; the second is the one place the MSL reader sees each construct land.
- The Try-it (@L11691): a capacitor's shape "without looking back", with the answer, checks the whole chapter in six lines.

**Falls short:**
- [CLAIM] "Fourteen linkages" @L10848: "private: a net of the instance's own. Internal nodes and state are private." - contradicts the chapter's own tables ("an internal node | a continuous pin whose linkage is `PORT`, which the circuit wires to a node of its own", @L11622 and @L11656) and ABI §4.1 ("an internal node of a body is a `PORT` pin") - say "State and the current of a voltage-source branch are private; an internal node is a port the circuit wires".
- [REPEAT] "Reference" @L11447-11620: "The tables below collect what the chapter introduced." - the nine kinds are given three times (@L10792 prose, @L11451 table, and `docs/abi/index.md` verbatim); the linkage, aspect, access, entry-point and validation tables are ABI §5, §7.1, §7.3, §8, §10 row for row - keep the eleven-tables table and the nine refusals listing, replace the rest by one line per table citing its ABI section.
- [REPEAT] "The data types" @L10985-11445: six `#[repr(C)]` listings (library, shape, pins, analog tables, code, frames) - they restate ABI §2-§8 and are followed by prose that again restates each field ("A term names the two pins whose equations it enters...") - keep `RawShape` (it shows the eleven tables) and one frame; move the rest behind "ABI §n has every field".
- [DRY] "Twenty-nine aspects" @L10878: "Twenty-one aspects are facets of the eleven tables: the value of a continuous pin; the value, previous value and changed mark of a discrete pin; the fired mark of an event pin; the value and the delay of a term, and the four of a convolution's kernel..." - a 90-word sentence that lists 21 items with no device to point at, against the chapter's own rule of "something to point at" - name the five the two devices use, and send the rest to the table.
- [DRY] "What a pin holds" @L11002: "This contract is still major 1 and is unreleased: until the first release it changes in place, symbol `piperine_abi_1` and minor 0 included" and, three lines later, the orphan "There is one `commit`, and a field is `{ name, leaf, offset, count }`." - release-process text (already in the Status callout) and a sentence with no antecedent, both in the middle of a paragraph about layouts - delete both; start the paragraph at "A layout is a size...".
- [TERM] "Create and bind" @L10917: "That last group is the parameter cone, and it comes back under host writes below." - the only definition of the term in the Book, given in passing, then relied on at @L10973 and in two reference tables - define it where it is used (host writes).
- [TERM] "Fourteen linkages" @L10848: "the event `SETTLE`, which fires at the end of each time point" - "time point" is the language's term (the callout of chapter 11, @L6504) and is never tied here to "landing", which this chapter uses three paragraphs later - one clause: "a time point: an instant the analog side lands on (chapter 11)".
- [CLAIM] "A DC solve" @L10927: "Run the operating point and the middle node sits at 2 V" - a run the reader is told to make, with no command and no output block; the same at @L10949 for the flip-flop - add the `piperine run … --analysis op` listing (the divider is three lines of MSL), or say which test holds the value.
- [VOICE] Status callout @L10695: "This chapter describes the device ABI of the feature `device-abi-simplification`... the contract has not been released, so it is corrected in place." - project bookkeeping addressed to maintainers, in the reader's first screen - keep "the specification of record is `docs/abi/`, cited as `ABI §n.m`", drop the feature name and the release note.
- [LANG] "The data types" @L10985: "The marker `#[repr(C)]` on each listing is how that promise is spelled in Rust" - 460 lines of struct layout in a chapter whose stated reader "never writes against this interface"; the reader who does write against it needs the offsets, which only `docs/abi/` gives - same fix as the REPEAT above.

**Verdict:** move or split. Keep the first half whole (@L10701-10983: what a device is, no memory, two devices, nine kinds, four catalogues, the phases) with the two tables "Where does X go?" and "What your MSL becomes"; cut "The data types" and "Reference" down to a guide that points to `docs/abi/`. The teaching half is already excellent and needs only the fixes above.

### Chapter 19: Writing a device (`device-authoring`, @L11704)

**Role today:** teaching, with a look-up section at the end. After it the reader can write a device in
Rust by hand or with the attributes, test it, and check any library with `piperine abi-check`.

**Contract today:** yes at the start, no at the end. Start: "Chapter 18 explained what a device is and
what the solver does with it. This chapter is the practice: every section adds one idea to a device small
enough to read in one sitting." plus when one writes a device by hand ("a table measured in a laboratory,
an existing simulator of a part, an emulator of a processor"). End: Common mistakes and a Try-it; no line
about what comes next (Part 5's firmware device is the natural pointer and is not named).

**Designs and hosts:** six devices that grow: resistor by hand (5 steps), resistor with attributes,
D flip-flop, diode (limit + noise), comparator (crossings), counter with its own clock (horizon, wake);
a C library checked by `piperine abi-check` (2 CLI outputs, one broken on purpose). All Rust is device
code, not host code; Python 0. None of the six devices is ever placed in a circuit and run.

**Works and stays:**
- "A resistor by hand" (@L11728): five steps, each one listing and a line-by-line reading. "Look at the numbers 0, 1 and 2... Nothing checks that agreement but you. Keep this in mind; it is the reason the attributes exist." A need created before the tool that meets it.
- "A comparator" (@L12236): "Why not compare the two voltages every time, and leave the fired marks out? Because a crossing is located within a tolerance." The reader's own question, asked and answered.
- "A foreign device" (@L12308): "Four ideas are in this method, and they are the four that any device with a clock of its own uses." followed by a worked count ("one call per toggle, where a counter woken at each of its counts would have taken ten").
- "Testing a device" (@L12559): "A wrong partial is the most common fault in a hand-written device, and the hardest to see: the simulation still runs, and merely converges badly or not at all." Three tests, the third justified.
- "Checking a device library" (@L12609): "The fourth verdict deserves attention, because it is not a pass." and "What a pass does not say." Precise about the limits of its own tool.
- Rust is explained as it appears ("The mark `&mut` before a type means that the function receives the caller's own value and may change it"), never with an apology.

**Falls short:**
- [CLAIM] "A resistor by hand" @L11838 (end of step 5): "Place two of these in a divider across 3 V, with 1 kΩ on top and 2 kΩ below, and the solver calls `create` twice and `evaluate` on each at every iteration, as chapter 18 followed." - the chapter never shows a hand-written device loaded into a design and run; the flip-flop, diode, comparator and counter also end at the listing ("the output toggles every 10 µs", @L12308, has no output block) - one listing: the library built, a design that places it, the run and its numbers; the Goal promises "hand it to the solver".
- [REPEAT] "Checking a device library" @L12609: the second `abi-check` block holds the same 42 lines as the first to show line 20 - in the page only the selected lines show (`data-cli-lines`), so the reader is fine; and "The last line of the answer, which the listing leaves out, counts the verdicts: `26 passed, 0 failed, 0 not applicable, 14 not exercised`" is right for the page. No change; noted so a rewrite does not "fix" it.
- [REPEAT] "The pieces, in one place" @L12722-12800 and "The compile errors" table @L12507: the builder calls, lenses, seventeen attributes and ten messages are ABI Annex E.2-E.4.4 row for row - keep the worked error (the missing attribute, the E0308) and point the full tables to Annex E, or keep them and say once that Annex E is the record.
- [JUMP] "A diode" @L12080: "`limit_junction` would have seven parameters beside `&self`, and the project's checker, Clippy, objects to more than seven in all, which the project does not silence." - the central function of the section is in the cut part of a 95-line listing and its form is explained by a house lint rule, not by the device - show `limit_junction` in its own listing before `conduct`, and say "a function with many reads is written against the lens" without the lint.
- [TERM] "A diode" @L12080: "Clippy" - used once, never explained, nowhere else in the Book - drop it (see above).
- [TERM] "A comparator" @L12236: "An instant that runs such a reaction is a landing (chapter 18)" - the term is taught in chapter 11 (@L6504), chapter 18 only reuses it - cite chapter 11.
- [DRY] "The seventeen attributes" @L12770: "`#[discrete_pin(linkage, layout, unit, initial_value, element_count, untracked, record_stream, relaxed_loop_allowed, structural, where_condition)]`" - key lists with no example for 9 of the 17 (`operating_point_variable`, `trace`, `element_count`, `whole_array`, `partial_at` never appear in a device) - mark the table as look-up and name the Annex E section, or add the DAC the text mentions ("a converter from digital to analog", @L12559) as a seventh device that uses them.
- [VOICE] Status callout @L11712: "Every listing of this chapter is a piece of a file that the test suite compiles and runs, or lines of a file that a test holds to the text" - good to know, but written as a maintenance note; the reader's version is "every listing here compiles and runs; the values stated are the ones it prints".

**Verdict:** touch. It is already the task-first chapter the idea file describes; it needs one run of a hand-written device inside a circuit, the diode's limiting function shown, and a closing line that says where foreign devices go next.

### Chapter 20: The solver (`solver`, @L12822)

**Role today:** reference with a thin narrative layer. After it the reader can look up the keys of any
analysis and the default and range of any option of a run.

**Contract today:** no Goal callout (chapters 18 and 19 have one). The opening states two purposes at
once: "This chapter explains what it does with them, so that you can predict what a simulation will do
and read what it reports." and "It is also the reference for running it". It does say how it sits beside
its neighbours: "Chapter 11 walks through the same ground slowly, with a picture for every idea and one
circuit that is run from start to end. Chapter 15 is the reference of the command itself". It ends on
"Watching and steering a run" with no mistakes, no Try-it and no next step.

**Designs and hosts:** `filter.msl` (5 V, 1 kΩ, 1 µF) run through op, dc, ac, transient, tf, pz, sens;
`hiss.msl` for noise; one failing run (`--max-steps 20`). 10 CLI runs with output, 1 TOML fragment,
Python 0, Rust 0. PSS and S-parameters have no run here ("chapter 15 runs one").

**Works and stays:**
- "Running each analysis" (@L12867): "One small circuit serves every command of this chapter" - each analysis is a command and its real output, with one sentence that reads the numbers ("The one pole is at −1/RC.").
- The refusal rule (@L12848): "A key that the chosen analysis does not read is refused with P0010 before anything runs, so a setting is never silently ignored."
- "Every option of a run" (@L13050): default, range and effect per option, and the budget message read for the reader: "Here every attempt was accepted and the step had grown from 5 µs to 50 µs... the run was healthy and the budget was simply too small for it."
- "What is fixed" (@L13146): "Some numbers that other simulators expose are not options here. They are listed so that you know their values." An ngspice user's first question, answered.
- The initial-value paragraph (@L13098): "Use an initial value to say where a transient begins, and `nodeset` to help an operating point that has more than one answer."

**Falls short:**
- [REPEAT] "Three parts, one boundary" @L12833, "Finding the operating point" @L13003, "One transient step" @L13011, "Integration and step size" @L13042, "The digital side" @L13163: "The analog solver uses Newton's method: guess, linearize every device at the guess, solve the linear system, repeat." - each is chapter 11 again in a tenth of the words and without its figures (11: Newton @L5865, the two tests @L5917, gmin and source stepping @L5959, TR-BDF2 @L6096, the owner's five-step loop @L6504, microsteps @L6610); the seven-step list here even disagrees in count with chapter 11's five - cut to what chapter 11 does not have and cite it for the rest.
- [REPEAT] closing of "What is fixed" @L13146: "Choosing among these options is the subject of 'What the knobs actually do' in chapter 11... The short version: for more accuracy lower `reltol`; use `max_step` only when something narrow is being stepped over" - the advice lives in the teaching chapter and the table lives here, so the reader reads both twice - fine as a pointer; drop the "short version".
- [REPEAT] the bounds: "After 20 rounds that still change something the solver stops with `E0506`" (@L13003) and `maxrounds` "20" (@L13098); "After 1000 microsteps the solver stops with `E0501`" (@L13163) and `maxmicro` "1000" (@L13110) - each number stated twice in one chapter, the first time as if fixed - state them once, in the option table.
- [TERM] "The analyses" table @L12848: "The state that repeats itself after one period, by shooting." - "shooting" appears nowhere else in the Book - replace by the sentence the chapter already has at @L12867 ("repeats one period until the state at its end equals the state at its start").
- [TERM] "Integration and step size" @L13042: "A PI controller then grows or shrinks the step from that estimate, smoothly, so it does not oscillate on a stiff edge." - "PI controller" is used as known (its only other uses are as a design in chapters 7 and 41); "stiff" is never defined in chapter 11 - "the step grows or shrinks from that estimate and from the previous one".
- [TERM] "One transient step" @L13011: "The estimate is a secant through the attempts so far." - unexplained, and not needed to use `ttol` - drop or say "a straight line through the attempts".
- [TERM] "The digital side" @L13163: "A loop of functions is accepted only if it passes through a net marked to relax" - Part 1 never says how a net is marked to relax (chapter 9 has E0511 but not the word) - name the MSL form and cite chapter 9.
- [CLAIM] Status callout @L12829: "with numbers bit-for-bit equal to the solver it replaced, whose results were validated against ngspice" - a claim about a solver the reader never met, with no listing and no reference - replace by what the reader can check: the side-by-side runs with ngspice (chapter 21).
- [CLAIM] "Watching and steering a run" @L13176: "The language lets a host change a parameter between analyses, schedule a change at a time inside a transient (the solver lands exactly there), or wait for an event and react to it. The library does not do all of it" - no listing, no spec reference, and it leaves the reader not knowing which of the three works - move to chapter 23, which owns it, with one line here.
- [CLAIM] "One transient step" @L13011: "a wave that turns and turns back between two stages of one step leaves no trace in the values of the run, nor in its derivatives (chapter 36)" - a known limit stated with no example and no remedy - add the remedy (`max_step` below the pulse width) or the GAPS id.
- [DRY] "Sweeps and small-signal keys" @L13119: "`optimize` | all | `vary`, with objectives or constraints | The sizing of params." - four rows (`sweeps`, `mc`, `vary`, `optimize`) of four words each for the subject of all of Part 4, no chapter cited - add "(chapters 35 to 38)".
- [ORDER] "The analyses" and "Running each analysis" @L12848-13001: one command per analysis on one RC filter is what a designer needs in Part 1, and chapter 15 (the command line) is said to be "the reference of the command itself" - a designer looking for "how do I run an AC" has three candidate chapters (11, 15, 20) - give the analyses and the option tables one home; "the solver, opened" (architecture) is then a short chapter that cites chapter 11.
- [LANG] opening @L12822: "It knows physics and time, not the language: it never sees an MSL expression, only devices that speak the ABI of chapter 18." - the first paragraph of the chapter that holds every run option is about the machine's internals - open with the task: "which analysis, which keys, which options".

**Verdict:** move or split. The reference half (analyses with a run each, every option, what is fixed) is precise and stays, as a reference chapter named for what it is ("Analyses and options of a run"); the narrative half is a summary of chapter 11 and should shrink to a page that cites it, or go.

### Chapter 21: From source to solver (`compiler`, @L13187)

**Role today:** reference/overview. After it the reader knows the stages and which one reports which error.

**Contract today:** opens yes: "The compiler is what connects the two halves of this book: the language of Part 1 and the solver of chapters 18 to 20." Closes with a project note, not a reader's next step: "One integrated test for every example of this book, run through the same entry point you use".

**Designs and hosts:** `Divider` (10 V, 1k/3k, 7.5 V) and a `Diode` analog block. No command, no host program.

**Works and stays:**
- "The stages" @L13196: "Elaborate. Starting from the top module, parameters are folded to numbers, instances are walked, and each distinct combination of a module and its compile-time values becomes one body."
- "Reading what runs" @L13279: "The generated Rust stays on disk next to the library, formatted, and is meant to be read." with the six-line `terms_block` of the resistor: the single most convincing listing about how the tool works.
- "Compared with ngspice" @L13242: "The tolerance is never loosened to make a test pass." The table rows are `holds` claims.

**Falls short:**
- [VOICE] "Status" callout @L13190: "Built for analog circuits, and for digital and mixed-signal ones. Resistors, capacitors, voltage and current sources and a diode with junction limiting run end to end from source" - a project status log inside the Book, and stale: Part 3 documents BJTs, BSIM and transmission lines running from source - remove the callout (the same applies to the `Status` callouts of chapters 1, 2, 3, 4, 10, 12, 18, 19, 20; noted for the other reviewers).
- [VOICE] "What comes next" @L13292: "One integrated test for every example of this book, run through the same entry point you use, and a single home for end-to-end scenarios compared with ngspice." - a roadmap of the project, already delivered (the Book's own `tests/book/` is that), not a path for the reader - replace with the reader's next chapter or delete.
- [CLAIM] "Compared with ngspice" @L13242: "Twenty-two deliberate faults were planted in the models and the compiler, such as removing `gmin` from the diode, and every fault large enough to show above the tolerance turned a test red." - a count of a past campaign; not reproducible by the reader - keep only if a test holds the number, else cut the sentence.
- [REPEAT] "One path: compiled Rust" @L13269: "A host has nothing to pick: on the command line there is no flag for it and in a library there is no key." - said in chapter 15 "Always compiled" ("There is nothing to choose: the command line has no flag for it.") and again in chapter 23 "The compiler and threads" ("The library never falls back") - say it once, here.
- [LANG] "A source that runs" @L13216: "let v1 = Vsource { dc: 10.0 }(vin, gnd);" - the divider is written in the template-call form while every earlier chapter writes `Vsource(vin, gnd) { dc: 10.0 }`; the form is valid (`piperine check` accepts it) but the chapter does not say why it changed - use the Book's usual form, or say in a clause that both are the same placement.
- [TERM] "A source that runs": "a limited junction voltage, the solver's `gmin`, and a charge term" and the listing's `pnjlim`, `vt`, `temperature()` - shown with no explanation and no pointer (junction limiting is taught in chapter 27, diodes) - add the pointer.

**Verdict:** touch. The stages and "Reading what runs" stay; remove the status and roadmap paragraphs, drop the repeat, and give it a goal line.

### Chapter 22: How Piperine is organized (`structure`, @L13300)

**Role today:** reference. A crate map for someone opening the repository.

**Contract today:** opens yes: "This chapter names the crates so that you know where a piece of behavior lives." No closing.

**Designs and hosts:** none; one diagram, one table, three rules. No listing at all.

**Works and stays:**
- The opening: "no crate knows about the ones above it: the solver never sees MSL, and the language never sees the solver."
- "Three rules that hold it together" @L13339: "The two sides of the solver never call each other. Everything that crosses between analog and digital is an event the owner of time carries."

**Falls short:**
- [CLAIM] "The crates" @L13320: the table lists twelve crates and leaves out `piperine-python` (which chapter 23 names: "`crates/piperine-python` of a Piperine checkout"), `piperine-numbers` and, on the MCU branch, `piperine-mcu` - a reader who asks "where does the Python host live" gets no answer here - add the rows.
- [DRY] the owners paragraph @L13318: "A `BodyPlan` is what the `Transpiler` prints, and the compiled library gives the solver a `DeviceImplementation`. The solver's `Protocol` owns time, a `Session` of the api binds a run, and the `Cli` prints it." - eleven type names in three sentences for a reader who models circuits; it is contributor documentation and says so itself ("`ARCHITECTURE.md` in the repository lists the same path") - appendix, or one sentence with the pointer.
- [REPEAT] the stage descriptions of `piperine-language`, `piperine-ir`, `piperine-plan`, `piperine-transpile` repeat chapter 21 "The stages" nearly clause for clause ("parameters folded, instances walked, one body per variant") - merge the two chapters.

**Verdict:** move or split: merge with chapter 21 into one chapter ("From source to solver, and where each step lives") or make it an appendix. One page, nothing wrong in it, nothing a circuit task needs.

### Chapter 23: The host library (`host`, @L13351)

**Role today:** mixed. Mostly the reference it claims to be (names in both languages, every key, cell types, failures), plus the Book's only teaching of interactive transients.

**Contract today:** opens yes, the best opening of the six: "Part 1 taught the host one run at a time, in the chapter where each thing was needed. This chapter is the reference behind those boxes. It repeats none of them". Closes no: it ends inside "Stopping a run" and the next line is Part 3.

**Designs and hosts:** the divider of chapter 11 (`divider.msl`), `pulse.msl` of chapter 15. Python: 3 programs (actions, sequence, outcome). Rust: the same 3. CLI: 0.

**Works and stays:**
- The map "You learned to | In chapter | The part of the library" @L13351: every earlier host box indexed.
- "One library, two languages" @L13374: "What a language adds is spelling and presentation."
- "A transient in pieces" @L13534: "\"Just after it came up\" is an event of the circuit, and only the run finds it." and "Read the output line by line: The first line is the event. The program never said 11.1 µs." Task first, four moves, one program, output read line by line. Excellent as written.
- "When should the sequence live in the bench instead?" @L13534: "Come to the program when the next move depends on something only the program knows, or when you want to break something the design would never break by itself." Tells the reader when not to use the feature.
- "The table and its values" @L13655: the MSL / Rust / Python cell table; "No value goes through an `f64` on its way to you unless it is one".

**Falls short:**
- [ORDER] "A transient in pieces" @L13534: "So you let the transient run until the event, and there it stands still." - `run_until`, `Wait`, `read`, `force`, `release`, `forceable`, `continue_to`, `analyze_here` and `CancelToken` appear in no other chapter of the Book (grep over all 44); this is a tutorial of a major capability inside the chapter that says "It repeats none of them" and by the standing rule holds only detail - move the section, as it is, to a teaching chapter (chapter 11, or the converter of chapter 39 where a load step is the natural task) and leave here the wait table, the state table and the two costs.
- [ORDER] "The life of a session" @L13466: "Here is one of them at work on the divider of chapter 11: a transient in which the program sets `r2` from 4 kΩ to 1 kΩ at 20 µs." - a timed `set` is first shown here; chapter 11 sets a param only before the run - the example belongs beside chapter 11's sweep box.
- [CLAIM] the actions table @L13466: "`source(port, source)` | Gives a node port of the top a source to ground before the run: a `NodeSource` with a DC value, optionally an AC magnitude and phase (`with_ac`)" and "`drive(port, value, at)` | Drives a discrete `in` port of the top" - neither `source` nor `drive` has a listing anywhere in the Book, and chapter 15 says "A top with an analog port is refused" while `source` is defined on "a node port of the top": the two sentences read as a contradiction and no run settles it - one listing for `drive` and `source`, and reconcile the two sentences against the spec.
- [ORDER] "The outcome" @L13727: "Some of what a run finds does not fit in its table." - reading the Fourier table from a program is a first teaching (chapter 15 shows only the shell); it follows the same pattern as the boxes spread through Part 1 - it belongs as the host tabs of the Fourier example wherever that example lands.
- [DRY] "The request: every key" @L13431: "`stop`, `max_step`, `print_step`, `from`, `to`, `step`, `reltol`, `abstol`, `vntol`, `trtol`, `ttol`, `dt_min`, `temp`, `resolution`, `period`, `tstab`, `fourier` | a number | `Option<f64>`" - correct reference, and exactly what the chapter is for; no change beyond stating that the meaning of each key is the table of chapter 15 (it does).
- [TERM] "A transient in pieces", costs: "The simulator joins parts of a digital design into units that run as one piece, and it cannot stand still inside one." and the outcome's `fusion` section - explained in place, well; but P0014 ("a later wait on a discrete signal is refused") has no example - one line of output.
- [CLAIM] "The outcome" table: "`timing` | a `transient` | How long the setup, the steps and the end of the run took. | no" and "`fusion` ... | no" - two sections Python cannot read, stated without a reason or a gap reference - cite the GAPS owner or say why.

**Verdict:** touch and split. The reference tables stay word for word. Three teaching pieces (timed `set`, the transient in pieces, the outcome from a program) move to the teaching chapters with their listings and tests; `source` and `drive` get a listing.

### Chapter 24: Using the SPICE library (`spice`, @L13860)
**Role today:** teaching. After it the reader can translate a netlist line by line, bring a card over as an `alias`, set temperature and `m`, read a device's operating point, and pick a model family.
**Contract today:** opens well with a Goal and with who the Part is for; says nothing of what the reader already has (Part 1) and has no close. Opening: "This part of the Book is for two readers. If you know SPICE netlists, it shows where each element and each card goes." Close: no. The chapter ends on the mistakes callout ("Expecting `.tran` in the file. The file describes the circuit. The analysis belongs to the run.").
**Designs and hosts:** a buck power stage from a 12-line deck (transient), three diodes from cards (op), three diodes at temperatures (op, twice), resistors and diodes with `m` (op). CLI 6, Python 0, Rust 0.
**Works and stays:**
- "A first deck, line by line" @L13896: a real deck, its MSL twin and a three-column table of what changed. "A misspelled node is an error, not a new floating node." This is the best opening of any Part.
- The run is explained by physics, not by syntax @L13896: "The run gives less because the diode, while it conducts, holds the switch node about 0.4 V below ground instead of at ground, and the switch and the diode both have resistance. That is what the models are for."
- "A card is an alias" @L14019, with numbers the reader can check by hand: "The third drops 380.2 mV, 15 mV less than the first, which is exactly the 15 mΩ taken off its `rs` times 1 A."
- "Choosing a model by what you design" @L14202 is task-first: "A converter's power stage, to see waveforms, ripple and control".
- "How far to trust it" @L14276 states the tolerance in plain numbers: "a voltage must agree within one part in a thousand plus a microvolt, a current within one part in a thousand plus a picoampere." (It matches `crates/piperine-parity/src/contract.rs`.)
**Falls short:**
- [CLAIM] "How far to trust it" @L14276: "each is compared with ngspice on a set of small circuits that covers its regions of operation, its temperature behavior, its small-signal response, its transients and its noise." - the reader is told the comparison exists and is given no way to see it or to run it for the model they use - name where the comparison lives and show one comparison (one circuit, both simulators' numbers, the tolerance) as a listing.
- [CLAIM] "Reading a device's operating point" @L14162: "The same path works in every analysis and in a host program (chapter 23)." - no host program reads a device value anywhere in Part 3 - add the few Python lines that read `d1.gd` right here; it is the Part's first chance to keep the standing rule "host examples spread through the teaching chapters".
- [DRY] "Starting conditions" @L14193: "`off` tells the solver to begin its search for the operating point with the device's junctions at zero volts." - two params explained with no circuit and no run, in a chapter whose every other section has one - show one bistable circuit (a latch of two inverters) settling to the other state with `off`, or move the two bullets into the reference chapter.
- [ORDER] "From a netlist to MSL: the table" @L14219 (46 rows) sits between "Choosing a model" and "How far to trust it" - it is a lookup table inside a teaching chapter, and "Find the module. The card's type and its `level` choose it; the table at the end of this chapter lists every one." already treats it as reference - keep a short table (the 10 rows of the first deck's elements) here and move the full map to the head of the reference chapter.
- [VOICE] none found. The mistakes callout is the only one in the Part.
**Verdict:** touch. The best chapter of the Part as a way in; add the contract lines, one host listing, one visible parity comparison, and move the full table.

### Chapter 25: Passive elements (`spice-passive`, @L14294)
**Role today:** mixed, mostly teaching. After it the reader can place R, C, L by value or geometry, couple inductors, and read values back.
**Contract today:** Goal yes; before/after no; close is only "Every parameter of the seven modules, with its default and unit, is in the reference chapter at the end of this part."
**Designs and hosts:** a copper shunt at two temperatures (op), an RC discharge from `ic` (transient), a switched inductor and an air coil (transient), a 4:1 transformer (ac). CLI 5, Python 0, Rust 0.
**Works and stays:**
- The opening table by what the reader has in hand @L14294: "A strip of a resistive layer: a sheet resistance, a length and a width | `SemiconductorResistor`".
- "Use case: a shunt that warms up" @L14351 turns a parameter into a design consequence: "A current measured across a copper trace reads that much high when the board is hot."
- "Use case: the band of a transformer" @L14514 explains both corners from the circuit: "The lower corner comes from the magnetizing inductance and the source resistance, the upper one from the leakage inductance and the load."
- Honest limit in the text of the use case @L14463: "An inductor in a circuit like this one saturates long before 24 A; the model does not know that, as the limits below say."
**Falls short:**
- [DRY] "The parameters that matter" (Resistors) @L14340: "Noise: `noisy`, `kf`, `af`, `ef`. Every resistor has thermal noise, a current of density `4·k·T/R`; `kf` above zero adds flicker noise, `kf·|i|^af / f^ef`." - noise is described here and in every later chapter ("its two sources are named `thermal` and `1overf`") and the Part never runs one noise analysis - show one noise run of a resistor divider here (the smallest circuit where the answer is known by hand), and let later chapters refer to it.
- [CLAIM] same section: "When the voltage across the resistor exceeds it, the resistor writes a record to the stream `resistor_over_voltage`." - the safe-operating-area records are announced in chapters 25, 27, 28, 30 and 31 and never read in a run - show it once, here, with `--stream resistor_over_voltage` and the record printed.
- [LANG] "Coupled inductors and transformers" @L14486 ends on the task the reader came for and gives it one sentence: "A coupled pair is also how a flyback converter's transformer and a coupled-inductor filter are written" - a power reader wants the flyback, not the AC band of a signal transformer - either make the flyback the use case or say where the Book builds it.
- [TERM] "Reading it back, and limits" @L14576: "A saturating inductor is a module of yours whose flux is a function of the current (chapter 8 shows the form with `ddt`)." - chapter 8 shows the linear `Inductor` (`flux(phi) +> l * i(p, n)`), not a saturating one - show the five lines here, or point to the exact listing.
**Verdict:** keep, with light touches. The house shape of the Part (what it is / placing it / the parameters that matter / use case / reading it back, and limits) is set here and works.

### Chapter 26: Sources and switches (`spice-sources`, @L14589)
**Role today:** mixed. After it the reader can drive a circuit with any waveform, write a behavioral law, place controlled sources and switches.
**Contract today:** Goal yes; before/after no; close no ("The params of every source, waveform and switch are in the reference chapter at the end of this part.").
**Designs and hosts:** eight waveforms (transient of four), a constant-power load (dc sweep), a current-sense chain (op), a relaxation oscillator (transient), an over-current flag (transient). CLI 5, Python 0, Rust 0.
**Works and stays:**
- The opening sentence gives sources a design purpose @L14589: "an amplifier that is only a gain, a load that is only a power, a transistor that is only a switch."
- "Use case: a constant-power load" @L14720 teaches a convergence lesson from the listing itself: "A behavioral law should be finite everywhere the solver can wander, not only where the circuit ends up."
- "When to choose it" (Switches) @L14822: "Choose a switch for the transistors of a power stage when the question is about the stage and not about the transistor".
- The stated difference from SPICE for `F`/`H` @L14762: "In MSL the source has the sensing branch itself, between its ports `sp` and `sn`".
- Determinism of the random waveforms @L14612: "The same seed gives the same sequence in every run, on every machine".
**Falls short:**
- [DRY] "The eight waveforms" @L14612: a table of eight rows of param lists, then "Print the first four over a millisecond:" - `frequency_modulated`, `amplitude_modulated`, `transient_random` and `transient_noise` are listed and never shown - either plot the other four in a second figure or cut them to the reference chapter with one sentence.
- [TERM] "When to choose it" @L14822: "The first chapter's buck converter used one." - chapter 1 is Welcome and builds an RC filter; the buck is in chapter 24 - write "the buck stage of chapter 24". The same slip is in chapter 27.
- [CLAIM] listing `Trip` @L14835: "/// An over-current flag: the switch closes when the load current, read in its sensing branch, passes 2 A." against the prose "it closes when the load current passes 2.2 A on the way up and opens below 1.8 A on the way down." - the comment and the text give two thresholds - correct the comment to 2.2 A.
- [CLAIM] "What it is" (Behavioral sources) @L14714: "the law receives them as an array, with a second argument that carries the time, the run's temperature and the frequency." - the one law shown ignores it (`_environment`) - show a law that reads the time or the temperature, or say in one line what the three fields are named.
- [LANG] "Behavioral sources" @L14714: "For most behavior you would write a module of your own with an `analog` block (chapter 8) and not a behavioral source at all." - right, and it is the Part's only bridge back to Part 1; the constant-power load would be shorter as that module - show the same load both ways, six lines each.
**Verdict:** keep, light touches. The four use cases are all circuits a power or sensing designer builds.

### Chapter 27: Diodes (`spice-diode`, @L14980)
**Role today:** teaching. After it the reader can place a diode from a card, relate each parameter group to a curve, and see breakdown, capacitance, recovery and self-heating in runs.
**Contract today:** Goal yes. It does say what it prepares, which no other chapter of the Part does: "Time spent on its parameters is repaid in every later chapter." Before: no. Close: no.
**Designs and hosts:** 1N4148 at three temperatures (op), a Zener regulator (dc sweep), a junction capacitance (dc sweep), reverse recovery of three diodes (transient), a self-heating rectifier (transient). CLI 5, Python 0, Rust 0. Figures 3.
**Works and stays:**
- "The parameters that matter" @L15079 is the model for the Part: five groups, each tied to a part of the curve and to a design consequence. "`rs`, the series resistance, bends the curve over at high current ... For a power diode it decides the conduction loss."
- "Use case: reverse recovery" @L15225 is the best section of the Part: three aliases that differ in one param, a table, a figure, a hand check ("`tt · ln(1 + If / Ir)`, here 100 ns times the logarithm of 2") and then advice: "If your design rings at turn-off, look at the card's `tt` and `vp` first, and add the loop inductance and a snubber to the circuit, not to the card."
- "Limits" @L15392 tells the reader how to fit, not only what is missing: "Fit `tt` to the datasheet's recovery charge at the current and the slope you design for."
**Falls short:**
- [CLAIM] "Use case: a diode that heats itself" @L15332: "The forward drop falls as the junction warms, from 0.972 V at 50 ms to 0.927 V" - the printed table starts at 0.1 s (`--from 0.1`); 0.972 V is in no row the reader sees - print from 0.05 s, or quote the 0.954 V of the first row.
- [CLAIM] "Limits" @L15392: "the node rings, with spikes of hundreds of volts in a 30 V circuit." - a strong number with no listing - either show it (the recovery listing with 20 nH in the loop is five more lines) or drop the number.
- [TERM] "Temperature: xti, eg, tnom, trs" @L15107: "as the first chapter showed" - means chapter 24 - name it.
- [DRY] "The integrated diode" @L15371: "And the model adds the capacitances of the metal and the polysilicon that run over the junction, from their dimensions (`lm`, `wm`, `lp`, `wp`) and the oxide under them (`xom`, `xoi`)." - one paragraph of names, no listing, for a module the opening table offers as a choice - a three-line placement and one number, or move it to the reference chapter.
**Verdict:** keep. Already excellent; three small corrections. Use it as the pattern the weaker chapters are rewritten to.

### Chapter 28: Bipolar transistors (`bipolar`, @L15409)
**Role today:** mixed: the Gummel-Poon third teaches, the VBIC and HICUM two thirds are reference written as prose. After it the reader can choose among the three models and place each.
**Contract today:** Goal yes; before/after no; close no. The chapter ends in the middle of a caveat: "Switched off, the model puts nothing into its thermal port and reads no rise, and the port is a node with no branch of the model's, which the rest of the circuit must still hold at a defined potential."
**Designs and hosts:** two GP transistors at one bias (op), 2N2222 output curves (dc sweep), a saturated switch (transient); a VBIC at defaults (op), a common-emitter stage (op, ac), saturation and the substrate (op); a HICUM at defaults (op), transit frequency against bias (dc sweep); three self-heating transistors (op). CLI 11, of which 6 print nothing on the page. Python 0, Rust 0.
**Works and stays:**
- The opening picture @L15409: "Everything else a model adds describes how a real transistor departs from that picture".
- "Use case: a saturated switch" @L15577, with the table, the figure and the reason: "Those 300 ns are the storage time. The card's `tr`, 46.9 ns, sets it, together with how hard the base was driven".
- "Choosing it" (VBIC) @L15716 gives a migration rule a designer can use: "the gain `bf` becomes the base saturation current `ibei = is / bf`".
- The HICUM core in two lines of equations @L15885 and what follows from it: "the same parameters that bend the current at high injection make the transit frequency fall there."
- The honest warning about `ft` @L16010: "a value that does not follow the transconductance and is not the transit frequency. Form the transit frequency from `gmi` and the capacitances, as the use case does."
**Falls short:**
- [JUMP] the chapter changes shape and voice at @L15699. Gummel-Poon has the house sections, with output tables and figures; VBIC and HICUM have "What it is / Choosing it / Placing it / A model card / The parameters, explained / Use cases / Reading it back, and limits", no output tables, no figure, and "What to keep in mind" in place of "Limits" - three writing passes are visible - rewrite VBIC and HICUM to the Gummel-Poon shape.
- [CLAIM] six runs show the command and no output: "The collector current is 56.70 µA and the base current 0.5670 µA, so `beta` is 100.0." @L15720; "the collector sits at 4.652 V" @L15809; "In saturation it is 65.7 µA" @L15809; "the transit frequency rises to 377 GHz at a base voltage of 0.95 V" @L16002; "`inside.dtsh`, 3.647 K" @L16044 - the tests hold these numbers, the page does not show them - print the output block under each command, as chapters 24 to 27 do.
- [LANG] "Use cases" (HICUM) @L16002: "Form the transit frequency from the columns at each row." - the one curve HICUM exists for is left to the reader's calculator, with no figure - this is the place for the Part's host listing: ten lines of Python that sweep `vbe`, form fT and print the peak, and a figure of fT against collector current.
- [DRY] "The parameters, explained" (VBIC) @L15775: "Temperature: `tnom`, the activation energies `ea`, `eaie`, `eaic`, `eais`, `eane`, `eanc`, `eans`, `eap`, `dear`, the exponents `xis`, `xii`, `xin`, `xisr`, `xikf`, `xre`, `xrbi`, `xrci`, `xrs`, `xrcx`, `xrbx`, `xrbp`, `xvo`, the coefficients `tnf`, `tavc`, `tvbbe1`, `tvbbe2`, `tnbbe`, and `dtemp_model`." - a list of 28 names in one sentence; the HICUM twin @L15972 has 23 - keep the groups a designer tunes (transport, Early, quasi-saturation, substrate, avalanche), each with one sentence of effect as the diode chapter does, and leave the name lists to chapter 34, which already has them.
- [REPEAT] "A model card" (VBIC) @L15744: "A real transistor is described by a model card ... In MSL a card is an `alias` (chapter 7) ... ngspice, the open-source SPICE simulator this library's models are written from and compared with." and "To share a card between the files of a project, write it once as `pub alias` in a module of its own and `use` it where it is needed (chapter 12). A process kit is a file of such aliases, one per device." - both are chapter 24 again, almost word for word ("A vendor's library or a foundry's kit becomes a file of such aliases, one per device.") - cut to a reference to chapter 24.
- [TERM] listings from @L15720 on write `dc: Some(0.7)`, `rcx: Some(10.0)`, `acmag: Some(1.0)`, where chapter 24 told the reader "You write the value the same way, `bv: 40.0`, and leave the param out to leave it not given" and every other chapter writes `dc: 12.0` - the reader meets two spellings of one thing with no word on it - one spelling through the Part (the plain one, if `piperine check` takes both).
- [CLAIM] "Reading it back" (Gummel-Poon) @L15673: "`ic`, `ib`, `ie`, `is` | The currents into the collector, the base, the emitter and the substrate", while `is` is also the card's saturation current (`Bjt(c, b, gnd, gnd) { is: 1e-14, ...`), and VBIC says "The substrate current is `is_`, because `is` is a parameter's name." and HICUM names its collector current `ic_` - one rule is stated and the first model of the chapter seems to break it - check against the library; if `Bjt` really reports `is`, say why it can, and if not, fix the table.
- [CLAIM] "Self-heating" @L16044: "`inside.dtsh`, 3.647 K, is the same product for the HICUM transistor ... With a thermal resistance of 10 000 K/W the loop of heating and current settles 3.557 K up" - two rises, and the text does not say that the second is `junction` of the VBIC - print the output and name each number.
- [ORDER] "Reading it back, and limits" (VBIC) @L15850: "Four answers are the library's own, where ngspice's stamp of the C code is not the derivative of its own currents: a pnp with excess phase (`td` above zero), whose operating point ngspice does not find; the rise of a pnp with self-heating ..." - a 90-word sentence of implementer's findings in a user's chapter - a four-row table "case / what you see here / what ngspice gives".
**Verdict:** rewrite the VBIC, HICUM and self-heating sections to the shape of the Gummel-Poon section; keep Gummel-Poon as it is. Consider a split: Gummel-Poon as one chapter, VBIC and HICUM with self-heating as the next, as the MOSFETs are split.

### Chapter 29: JFETs, MESFETs and HFETs (`spice-jfet`, @L16081)
**Role today:** teaching for the JFET, catalogue for the gallium-arsenide models.
**Contract today:** Goal yes; before/after no; close no.
**Designs and hosts:** JFET output curves (dc sweep), a one-resistor current regulator (dc sweep), seven GaAs models at their defaults (op). CLI 3, Python 0, Rust 0.
**Works and stays:**
- The opening explains the device from the channel @L16081: "these are depletion devices, on with zero gate voltage, and an N-channel one is turned off with a negative gate."
- "Use case: a current regulator" @L16205 with its hand check: "1.1 mA/V² times the square of 0.76 V is 0.635 mA."
- The GaAs section says plainly what it is for @L16247: "You will rarely write one by hand. What you need to know is which module a card belongs to, and that it runs."
**Falls short:**
- [DRY] "The gallium-arsenide models" @L16247: "Every one conducts." - the only result of the section is that seven modules build and carry current; the five bullets after it name params (`kappa`, `delf`, `fgds`, `taud`, `taug`, `lfgam`, `hfgam`) with no circuit - either one RF use case (the gain of a MESFET stage against frequency, where "an output conductance that changes with frequency" shows) or shrink the section to the choosing table and the `cd`/`id` note.
- [TERM] "The gallium-arsenide models" @L16247: "the MESFETs and HFETs report it as `cd`, as ngspice does, and the JFETs as `id`." - in chapter 27 `cd` is a diode's capacitance ("`cd` | The small-signal capacitance") - the clash of names is the library's, but the Book should warn at the point of use, in bold or in a mistakes callout.
- [CLAIM] "The parameters that matter" @L16131: "`vt0`, the pinch-off voltage ... SPICE cards write it `vto`." - chapter 24 promised "A handful are renamed because they collide with a keyword or a port; each family's chapter says which."; `vto` is neither - say why this one is renamed (chapter 30's `Mos1` keeps `vto`).
**Verdict:** touch. Keep the JFET half; decide whether the GaAs half earns a use case or becomes a table.

### Chapter 30: MOSFETs: the classic levels and the power MOSFET (`spice-mos`, @L16315)
**Role today:** teaching. After it the reader can predict a level-1 current by hand and model a power MOSFET from a datasheet: on-resistance, gate charge, body diode, heating.
**Contract today:** Goal yes. It places itself in the Part: "The models of today's integrated processes, BSIM and its relatives, are the next two chapters." Before: no. Close: no.
**Designs and hosts:** level-1 output curves (dc), a CMOS inverter (dc), one transistor in four levels (dc), power MOSFET curves and on-resistance at two temperatures (dc, op), a clamped inductive load (transient), a half bridge with body-diode recovery and a snubber (transient), self-heating (transient). CLI 9, all with output. Python 0, Rust 0. Figures 4.
**Works and stays:**
- "Use case: output curves you can check by hand" @L16381: "Every number in the table is the formula."
- "The parameters, from a datasheet" @L16589: a table whose third column is "Where the datasheet shows it" ("`Crss` against drain voltage, and the plateau of the gate-charge curve"). This is the task-first form of a parameter list and the Part should use it everywhere a datasheet exists.
- "Use case: switching a clamped inductive load" @L16690: "That step is the Miller plateau. While the drain swings, all the current the driver can deliver goes into the gate-drain capacitance, and none is left to raise the gate."
- "Use case: the body diode in a half bridge" @L16803 ties the model to the board: "with a real layout's values in their place the run shows the ringing your board will have."
- Models compared by a run, not by adjectives @L16485: "At 5 V level 1 gives 2.51 mA, level 2 gives 1.93 mA and level 3 gives 1.50 mA."
**Falls short:**
- [CLAIM] "Use case: switching a clamped inductive load" @L16690: "Switching loss is the integral of drain voltage times drain current over each edge, which a host program computes from the columns of the same run (chapter 23)." - the number a power designer wants from this section is the one it does not give - add the Python (or Rust) listing that integrates `v(d)·id` over each edge and prints the two energies. This is the natural home of a host example in Part 3.
- [CLAIM] "Reading it back, and limits" @L16960: "It is how the 213 A of the first run would have been caught." - said, not shown - rerun the first sweep with `id_max` in the card and `--stream drain_over_current`, and print the record.
- [DRY] "The later levels" @L16485: "`Mos6` stands apart. Its current is `kc · (vgs − vt)^nc` in saturation ... It was made to estimate gate delays quickly and has no noise." - `Mos6` is in the opening table and has no placement anywhere - one line in the `Levels` listing, or leave it to the reference chapter.
- [ORDER] the chapter is two chapters: @L16339 to @L16545 (classic levels) and @L16545 to the end (the power MOSFET), with different readers (IC teaching, power electronics) - not a defect of the text; a split would let the power MOSFET be found from the contents and let the classic levels lead into BSIM.
**Verdict:** keep. The power-MOSFET half is the strongest task-first writing in the Part. Add the switching-loss host listing and the over-current record.

### Chapter 31: MOSFETs: BSIM (`spice-bsim`, @L16982)
**Role today:** mixed. The foundry-card sections teach a workflow (card, bins, corners, mismatch); "The parameters, explained", "The selectors", the earlier versions and the long limits are reference.
**Contract today:** Goal yes, and the chapter says how it is ordered: "BSIM3 comes first and takes most of the chapter, because what you learn on it, the card, the bins, the corners, the selectors and the reading back, is the same in the others." Before: no. Close: no; it ends on "`tox` of BSIM1 must be given and positive. ngspice takes zero and prints the leakage of the junctions as the drain current."
**Designs and hosts:** a default BSIM3 (op), a foundry card with a replaced threshold (op), a binning function, corners, a mismatch offset (op each), selectors and a refused `capmod`, earlier versions, a three-stage ring oscillator (transient with a stream), a gm/id sweep (dc), BSIM4 at defaults and four releases (op, dc), BSIM1 and BSIM2 cards (dc). CLI 10, of which 5 print nothing on the page. Python 0, Rust 0. Figure 1.
**Works and stays:**
- "Working with a foundry card" @L17052 is the workflow an IC designer needs, in order: card as `pub alias`, bins as a function, corners as aliases of the typical alias, mismatch on the instance. "A corner is the typical card with a few values replaced, which is an alias of the typical alias."
- "Use case: gm/id curves" @L17333 ends on the design step: "pick a `gm/id`, read the current density, divide the current the circuit needs by it, and the result is the width."
- "Use case: a ring oscillator" @L17288 uses Part 1 (a `Tracked` signal, `on cross`, `emit`) inside a SPICE-library design: the one place in the Part where the two halves of the Book meet.
- The refusal shown as a listing @L17210: "The run stops with E0317, the code of a param value that fails its `where`, and names `Top.m1.capmod` and the value 4."
- "Output resistance" @L17180 gives a parameter group a debugging use: "they are the ones to check first when an amplifier's gain does not match measurement."
**Falls short:**
- [ORDER] "Mismatch" @L17160: "Drawing belongs to the host, not to the model (chapter 23): the model only says what one draw does." - the Book's Monte Carlo chapter is chapter 38 ("Parts that are not exact"), and corners as "one value of the run" @L17135 is chapter 35 ("One circuit, many points"); neither is named, and chapters 35 to 39 never mention `std::spice`, `Bsim`, `delvto` or mismatch (0 matches) - point forward to 35 and 38, and have 38 run this very mismatch with drawn `delvto`.
- [CLAIM] five runs print nothing: "The drain current is 329.9 µA" @L17027; "147.1 µA against 101.0 µA" @L17052; "224.1 µA against 3.752 µA" @L17101; "195.4 µA, 227.0 µA and 258.5 µA" @L17135; "that spacing is the period, 0.4258 ns" @L17288 - held by tests, not shown; the bins, corners and mismatch listings do not even give the command - print each output; for the ring, print the `rise` records so the reader sees a stream.
- [LANG] "Use case: gm/id curves" @L17333: "Divide the two columns." and "Plot it against `m1.id` divided by the width" - the designer's curve is left as an exercise - a host listing that sweeps, divides and writes the curve, with the figure drawn from it.
- [DRY] "The parameters, explained" @L17180: "`a0`, `ags`, `b0`, `b1` and `keta` shape the bulk charge factor `Abulk`, which says how the depletion charge changes along the channel. `a1` and `a2` shape the transition into saturation." - thirteen groups in this register, with no curve moved by any of them - keep the five groups a circuit designer touches (threshold, subthreshold, mobility, output resistance, capacitance), each with a two-point run as chapter 27 does, and move the rest to chapter 34.
- [ORDER] "BSIM3: reading it back, and limits" @L17398: "ngspice 3.0's setter stores `ldvt0w` but sets the given-flag of `ldvt0`, so the setup zeroes it; it writes `ldvt1w` and `ldvt2w` into `ldvt1` and `ldvt2`, which the setup zeroes unless the card gives `ldvt1` or `ldvt2` too" - a note for whoever ports ngspice, in the reader's way - a short table "where a run differs from ngspice" (case, effect on your result) here, the mechanism in chapter 34 or the spec.
- [REPEAT] "BSIM3: what it is" @L17004: "A MOSFET conducts when the gate pulls enough carriers to the surface under it to form a channel between source and drain." repeats the opening of chapter 30; "Choose the model the card was extracted for. A card is a fit: its numbers mean something only inside the equations they were fitted with" @L17012 repeats chapter 24 word for word; "In MSL a card is an `alias`: a name for the module with some of its params bound (chapter 7)." @L17052 is the third telling (24, 28, 31) - one line and a reference each.
- [DRY] "BSIM1 and BSIM2" @L17553: two cards of 12 and 19 lines of numbers to show "BSIM2 is placed the same way, with a longer card" - 45 lines of digits teach nothing - one model, or both cards behind a fold.
- [JUMP] the chapter has three shapes: BSIM3 with section titles prefixed "BSIM3:" and prose numbers; BSIM4 in the house shape with outputs; BSIM1/2 as cards and tables - make it one.
**Verdict:** rewrite in part. Keep the foundry-card workflow, the two use cases and BSIM4; rebuild "The parameters, explained" and the limits; show the outputs; add the host listing; link to Part 4.

### Chapter 32: MOSFETs: silicon on insulator, and HiSIM (`spice-soi`, @L17681)
**Role today:** mixed. SOI teaches (two use cases with a point); HiSIM is a catalogue of default processes.
**Contract today:** Goal yes. An honest statement of what the chapter is for: "A foundry's kit decides for you which one you use. What this chapter gives you is what each is, how its terminals are written, and what to expect from it." Before: no. Close: no. It is the only device chapter that does not end by pointing to the reference chapter.
**Designs and hosts:** a floating body against a tied one (dc), self-heating in STAG with and without `rt` (dc, twice), BSIMSOI 4 leakage (dc), HiSIM2 transfer (dc), HiSIM_HV output at two gate voltages (dc). CLI 7, all with output. Python 0, Rust 0. Figures 0.
**Works and stays:**
- "What it is" @L17704: three consequences of the island, each in a paragraph: "As the drain voltage rises the body charges up, the threshold falls, and the current steps up. On an output curve this is the kink."
- "Use case: a floating body against a tied one" @L17731: "The tied transistor is the bulk transistor you know. The floating one is what an SOI layout gives you unless you spend area on a contact."
- "Use case: self-heating" @L17766: the same sweep with the thermal resistance on and off, and the conclusion a designer needs: "A fast edge sees the cold transistor and a slow one the warm transistor, so a DC curve does not predict a switching waveform."
- "Limits" @L17855 gives a debugging rule: "If a sweep of yours shows a current of amperes in a small transistor, look at the body voltage first."
**Falls short:**
- [CLAIM] "What it is" @L17704: "On an output curve this is the kink. In a transient the body voltage depends on what the transistor did before, the history effect." - the chapter has no figure; the sweep of the use case has six points and shows a higher current, not a kink, and no transient shows history - one figure of the output curve with a fine step, where the kink is visible, would carry the section.
- [TERM] "Use case: self-heating" @L17766: "--param floating.rt=0.0 --param tied.rt=0.0" - `rt` appears first in a command; the text says only "the thermal resistance set to zero" - name `rt` in the sentence before, with `ct` beside it.
- [DRY] "HiSIM" @L17867 and "The high-voltage model" @L17902: "With 5 V on the gate the transistor saturates below 5 V of drain voltage at 0.245 mA and holds that current to 40 V, rising by 2 %." - a default process run to show that it runs; the two things the text says HiSIM_HV is for ("the drift region is a resistance that depends on the bias, and the device heats") are not shown - give HiSIM_HV the on-resistance and self-heating use case that `Vdmos` has in chapter 30, or reduce HiSIM to the choosing table and the `co…` flags.
- [TERM] "The terminals" @L17716: "`Bsim3SoiPdSelfHeating`, `…BodyContactSelfHeating`, `…BodyNodeSelfHeating`" - names with an ellipsis cannot be searched or copied - write them out.
- [LANG] the opening table @L17681 has no "Choose it when" column, which every other family table has - add it (the text has the content: "the most used of the three").
**Verdict:** touch. Keep the SOI half; give it a figure; decide what HiSIM is for a reader.

### Chapter 33: Transmission lines (`spice-lines`, @L17967)
**Role today:** teaching. After it the reader can tell when a wire is a line, choose a line model, place a cable from its datasheet and read reflections and delay.
**Contract today:** Goal yes; before/after no; close no. The last sentence of the last device chapter of the Part is "The two differ by the interpolation error of ngspice's method, which shrinks with the square of the time step."
**Designs and hosts:** an unterminated and a series-terminated cable (transient), a motor on 20 m of cable (transient, and a 2 m variant by `--param`), a lossy matched trace (transient), a distributed RC track against one lump (transient). CLI 4, all with output. Python 0, Rust 0. Figures 3.
**Works and stays:**
- The first two paragraphs @L17967 teach the whole subject before any module is named: "An edge of 50 ns on a wire of 10 cm is everywhere at once, and the wire is a node. The same edge on a cable of 20 m is not".
- "Use case: reflections, and how a series resistor removes them" @L18019: "Every number of the table follows from the two rules." and the remedy in the same listing: "This is series termination, and it costs nothing but a resistor."
- "Use case: overvoltage at a motor on a long cable" @L18116: a real field problem, with the consequence: "it is what ages the insulation of a motor on a long cable."
- The reason for a flag is given where the flag is used @L18019: "A cap of a fiftieth of the delay keeps the steps of this run square."
- "The uniform RC line" @L18244 ends on why the model exists: "A wire modelled as one resistor and one capacitor is too slow by nearly a factor of two".
**Falls short:**
- [CLAIM] "Coupled lines" @L18240: "`CoupledTransmissionLines::<2>([a1, a2], [b1, b2])` is a pair. Its params are four matrices per metre and a length" - the Goal says "choose among the five line models" and the table offers it for "Crosstalk between neighbouring traces"; it is the only model of the chapter with no listing and no run - a two-trace crosstalk listing (aggressor, victim, near-end and far-end noise), which is also the only place the reader would see how the matrices are written.
- [CLAIM] "Use case: overvoltage at a motor on a long cable" @L18116: "the peak is lower, 614 V in the run behind the figure" - the 2 m run is in the figure and not on the page, and the text offers the remedy without running it: "both are a few parts added to this file." - print the three peak rows of the 2 m run; better, add the RC filter at the inverter and show the peak come down.
- [DRY] "Placing it, and its parameters" (lossy line) @L18093: "The remaining params control how the past of the line is stored and read; the defaults are ngspice's, and the reference chapter lists them." - acceptable; noted only because "Limits" then says "A line holds the time step ... so a short line in a long run makes the run slow." without a number - one timing would make the advice concrete.
- [LANG] no "Reading it back" section: the chapter never says whether a line reports anything (its currents, `i(t1)`?) - one sentence.
**Verdict:** keep. Excellent except for the missing coupled-lines use case.

### Chapter 34: Reference: every param of the library (`spice-reference`, @L18350)
**Role today:** reference, generated. 8250 lines of the Book's 31 598 (26 %), 1.2 MB of its 3.2 MB of HTML (37 %), 71 folded tables.
**Contract today:** yes, and exact: "This chapter is for looking things up. It has one table for each module of `std::spice`, with every param the module takes: its name, its type, its default and what it means." It has no close; the next line of the Book is Part 4's title.
**Designs and hosts:** none, by design.
**Works and stays:**
- The provenance statement @L18350: "The tables are not written by hand. A script reads the library's source files and makes one row from each param's declaration and from the text the library gives it, so a table cannot say something the library does not. A test of the Book holds the tables to the library, row for row."
- "How to read a row" @L18350, especially the rule for `Option<f64>`: "leaving it out is not the same as giving a value: the model then computes it from other params or switches the effect off, and the meaning says which."
- Each group opens with its chapter and namespace: "Chapter 27. `std::spice::diode`." and each table with the ngspice element and the count: "ngspice: `D`, level 1. 62 params."
- The differences between releases are tables of their own (the last one: "The 0 params only `Bsim4V5` has, and the 7 whose type or default differs").
**Falls short:**
- [ORDER] the whole chapter: a numbered chapter of a quarter of the Book's lines stands between chapter 33 and Part 4. A reader going from the library to "From a model to a design" passes 8250 lines of tables, and Part 4's chapter numbers (35 to 39) depend on it - make it an appendix after the last Part, or a page of its own that the device chapters link to row by row.
- [VOICE] rows carry the names of ngspice source files: "Given, it also lets `pd_max` be derated when `rth0` is given (`diosoachk.c`)." and "with `dtemp` not zero it is not read, as ngspice's setup drops it (`vdmosset.c`)." - a provenance note for maintainers inside the user's "Meaning" column - the generator can drop a trailing parenthesis that names a `.c` file, or the library text can move it to a `//` comment.
- [DRY] the rows of the older levels keep SPICE's telegraphic text: "`theta` | `f64` | `0.0` | Vgs dependence on mobility [1/V]." beside rows written for a reader: "Quasi saturation resistance fitting parameter [Ω]; with `vq`, the drift resistance grows with the drain voltage." - two registers in one table; the text is the library's doc comments, so the fix is there - a pass over the doc comments of the params the device chapters name in "The parameters that matter" would cover what readers look up most.
- [CLAIM] a generator slip, last table: "The 0 params only `Bsim4V5` has, and the 7 whose type or default differs" - a heading that announces zero items - print "The 7 params of `Bsim4V5` whose type or default differs" when the first count is zero.
- [ORDER] there is no index from a param name to its chapter's explanation: the diode table lists `tt` and `vp` and does not link to "Stored charge: tt, vp" @L15103 - the group header links to the chapter only; a per-group anchor would close the loop both ways.
**Verdict:** move. Keep the content and the generator; take it out of the chapter sequence.

### Chapter 35: One circuit, many points (`exploring`, @L26601)
**Role today:** teaching. The reader writes wishes as margins, sweeps, reads a map, checks corners.
**Contract today:** opens yes, the best opening contract of the Book ("You need that chapter and chapter 10, and nothing after them."); closes no.
**Designs and hosts:** the amplifier stage, carried to chapter 38. CLI 6, Python 0, Rust 0.
**Works and stays:**
- The wishes as a designer writes them (@L26725): "That pull is what makes this a sizing problem and not a formula."
- The three rules of a margin (@L26727).
- "Three things a map tells you that no single run can" (@L27660).
- The deliberate failure (@L27668): "A window narrower than the step is invisible."
**Falls short:**
- [CLAIM] the sweep of `rd` (@L26840) and the map: the figures are drawn from runs whose output is not on the page ("8 cells of 754") - fine as figures; give the command a held output or a CSV the test counts.
- [LANG] no host: the last paragraph sends the reader to "a host program (chapter 23)" for a loop that decides - write that loop here, in Python and Rust.
- [ORDER] it precedes no SPICE device: the stage uses a five-line square-law `Nmos` - say in one sentence that chapter 31's `Bsim` drops in, and make it a Try it.
**Verdict:** keep; add the host box and the hand-over.

### Chapter 36: What moves what: slopes (`slopes`, @L27855)

**Role today:** teaching. The reader can ask a run for the slope of any result along a param, read the table as trades, predict the next run from it, and say which results have no slope.

**Contract today:** opens yes, closes no. It opens from the reader's last result: "The map of chapter 35 took 754 runs to show how four margins depend on two params. Most of the time you do not need the whole map." It ends on a table of error codes and the Try it; the only forward pointer is inside a paragraph: "In a search that follows the slopes (chapter 37, `method = "gradient"`)".

**Designs and hosts:** the divider of chapter 11 (one command), the amplifier stage of chapter 35 (`look`), a new RC-and-comparator delay (`edge`, project of three files). CLI: 6 commands, 4 printed outputs. Python: 0. Rust: 0.

**Works and stays:**
- "Ask a run for its slopes" (@L27866): the hand table comes before the run and the run is then held against it: "Hold it against the table you made by hand."
- Same section, the slope read as a designer's trade: "Ten millivolts more at the gate buy 0.01 of gain margin and cost 0.033 of bias margin and 0.04 of power margin."
- "From slopes to a move" (@L27935): a prediction checked against a run the reader already made: "So 1 kΩ more should give 0.08 more. The sweep of chapter 35 ran that point: at 6 kΩ the gain margin is −0.52."
- The Common mistake (@L27935 section): "1.0 per volt against 8.0 · 10−5 per ohm says nothing about which param is stronger". It is the idea chapter 38 later builds its blame table on.
- "A slope through an event" (@L27948): the explanation of why an event time has a slope needs no formula: "the amount the waveform moved at the crossing, divided by how steeply it was rising there." And it is honest about the non-zero zero: "the run prints −4.9 · 10−7 ... A slope is as exact as the run it comes from".

**Falls short:**
- [CLAIM] "Ask a run for its slopes" (@L27866): "The run is the run you know, and its table has one more column, named after the param by its full path: `d(value)/d(Divider.r2.r)`." - the chapter's first command, `piperine run divider.msl --analysis op --gradients r2.r`, has no printed output; the table under it is "by the divider rule", so the reader's first slope is never seen coming out of the tool - show the two-row output of that command (held by the CLI guard) under the hand table.
- [CLAIM] same section: "The same key works at each point of a `dc` sweep and along a `transient`." - the `dc` case has no listing anywhere in the chapter - one `dc` command with its slope column, or drop the `dc` half of the sentence to the reference table.
- [DRY] "What has no gradient, and why" (@L28096): "E0808 | An event would appear, disappear or change places with another for a tiny change of the param. The diagnostic names the event." - E0807 and E0808 are described in a table with no circuit that produces either, and neither code appears in any other chapter (chapter 14 included); only E0809 is shown happening - make the `edge` bench graze (threshold at the final value, 1 V) and print the E0807 line, as the chapter does for E0809.
- [TERM] same table, E0809 row: "or the run excludes it with `exclude_gradients`" - the key `exclude_gradients` appears nowhere else in the Book, this chapter included - one sentence and a manifest line where `gradients` is introduced, or a row in the CLI/manifest reference that this row can point to.
- [TERM] same table, P0010 row: "through a reaction that runs a firmware; or together with a `set` of a param in the middle of the run" - a reader of Parts 1 and 4 has met neither a firmware (Part 5) nor `set` (chapter 15's REPL, chapter 23) - name the chapters in the row, or move the two cases behind "(Part 5)" and "(chapter 23)".
- [TERM] same table, E0809 row: "it is read by an `if`, a `match` or a generation and by nothing else" - "generation" is chapter 7's word for a `for`/`if` that places hardware; a designer who came by chapters 10, 11 and 35 (the chapter 35 contract says "You need that chapter and chapter 10, and nothing after them") has not needed it - write "a `for` or `if` that places hardware (chapter 7)".
- [JUMP] "A param without a slope" (@L28047): the `piperine info fire` listing prints 36 lines to show one column of one table - the reader is told to look at "its last column" and the page selection (`data-cli-lines="1-10"`) already cuts it; nothing to fix in the page, but the prose should say that the tables after `params` are for chapter 15.
- [CONTRACT] end of chapter: it stops on "the search ends with that diagnostic and not with a made-up answer." - no closing line says what the reader can now do and what chapter 37 does with it - two sentences: one run now tells you which part to move and what it costs; chapter 37 lets a program make the moves, by comparison first and then along these slopes.
- [HOST] whole chapter: no Python or Rust listing - the natural task is here: "Multiply each slope by a change you could really make ... and compare the products" is arithmetic over the `gradients` table, done in the prose by hand - one host box that reads the gradient table and prints slope times one percent of the value for each param and margin.

**Verdict:** touch. The teaching is excellent; it lacks its first output, a shown E0807, a host box and a closing hand-over.

### Chapter 37: Sizing a circuit (`sizing`, @L28122)

**Role today:** teaching, with a short reference table at the end. The reader can pose a sizing problem as objectives and constraints, read every line of a search, say why it stopped, and catch four ways a search ends in the wrong place.

**Contract today:** opens yes, closes no. "Chapter 35 wrote the four wishes of the amplifier stage as margins and found, on a map, where a design can exist. Chapter 36 read the slopes of those margins at one design. This chapter lets a program choose the values". It also states its prerequisites: "You need chapters 10, 11 and 35". It ends on "The entries of optimize" and a Try it, with no line to chapter 38.

**Designs and hosts:** the amplifier stage (eight runs of one bench: `size`, `loose`, `starved`, `frugal`, `forgot`, `both`, `sum`, `steep`) and the `edge` delay of chapter 36 (`delay`). CLI: 12 commands. Python: 2. Rust: 2.

**Works and stays:**
- "What a search needs from you" (@L28133): the chapter is organised by the designer's three jobs, not by the keys of `optimize`: "Before the search, say what is good and what may change. ... During the search, read what it does. ... After the search, check the answer."
- "Check the answer by hand" (@L29329): three tight constraints solved with a pencil, and the residual explained: "Its gain margin is 0.186 and the pencil gives 0.184. The difference is the bench: it measures with a step of 1 mV".
- "A margin smaller than the solver's error" (@L29343): the best passage of Part 4. A wrong answer that looks right, and its cause in one line: "The search then found, with great care, the best place in the solver's rounding."
- "When a fence decides" (@L29447) and "When nothing is feasible" (@L29437): each failure is made to happen and its message read as information: "Read the message as a measurement."
- "Where you start" (@L29507): "It says `converged`, and it is wrong about the circuit and right about what it saw."
- "The two on the same stage" (@L29585): the comparison is one number against another on the reader's own circuit: "The simplex needed 498 candidates to get there. The slopes needed 24."

**Falls short:**
- [CLAIM] "Where you start" (@L29507): "Look at its first candidates in the list, too: the `speed` margin of candidate 0 is 41, and that of candidate 2 is `inf`." - the reader is sent to a list the Book does not print (the two `piperine run size --param …` commands have no output) - print the first three candidate lines of the second start.
- [PRECISION] same passage: "A margin should still mean something when the circuit is broken; this one does not, and a search that had trusted it would have been misled." - the chapter names a defect in its own running bench (a division by a move of zero) and leaves it in every run of chapters 35 to 38 - either guard the `speed` margin in the bench once, here, as a taught step, or make that repair the Try it; a named flaw left standing reads as unfinished.
- [CLAIM] "A candidate that fails" (@L29378): "The same search with this step budget and no limit on its moves ends at `rd` = 9.8 kΩ and says `converged`, far from the answer" - a result with no listing and no run in the manifest - add the run (`starved` without `max_iterations`) and its three-line `piperine test` output, or cut the figure.
- [CLAIM] "When the search stops" (@L29368): "By candidate 92 the search of `size` was within a thousandth of its final gain margin" - the page shows candidates 0 to 5; line 92 is in the held block but not on the page - show that one line, as chapter 38 shows line 103 of its listing.
- [PRECISION] "A candidate that fails" (@L29378), tool output: "(accepted 149, rejected 1, step floor hits 0, smallest dt seen 1.152e-10 s). The timestep has collapsed" - the message says the step collapsed for a run with one rejection that stopped at `dt = 1.000e-8`, and chapter 11 teaches the opposite reading ("Few rejections and steady progress mean the run is simply long"); the prose here is right ("the transient ran out of steps") and the tool's sentence is wrong - a defect of the message, for `GAPS.md` or a fix in the solver's text; the listing then moves with it.
- [REPEAT] "The gradient: follow the slope" (@L29568): "it asks for their gradient: the slope of every margin along every freed param, that is, how much the margin changes for a small change of the param." - chapter 36 defined slope and gradient in the same words one chapter earlier, and this chapter's opening already says the second method "uses the slopes of chapter 36" - "it asks for the gradients of chapter 36".
- [REPEAT] "Free the params, and fence them" and "Ask for the search" against chapter 11, "Let the search choose the values" (@L5791): chapter 11 already said "The search starts from the values the design has, tries others, and keeps what is better. It looks for `r` and `c` only inside their `where` clauses", and showed `vary`, `objectives`, `constraints` and the `best:` and `stopped:` lines - the repeat is light and chapter 37 goes much further, so keep chapter 37 whole; the cut, if any, belongs in chapter 11, which would then only announce the three loops (a matter for chapter 11's task, noted here).
- [TERM] "Ask for the search" (@L28164): "the run prints only the stream `sim`, which is empty here" - `sim` is named in chapter 8 and defined in chapter 13 ("`finish` is the one writer of the reserved stream `sim`"), neither of which this chapter requires - "the reserved stream `sim`, which only `finish` writes (chapter 13)".
- [DRY] "Two ways to search", "The simplex: compare and move" (@L29562): "Take the worst corner of the simplex and try its mirror image through the others. If that is better than everything, try twice as far. If it is worse, try halfway." - the one passage of the chapter that describes the algorithm without the reader's own list in front of them - point at candidates 3 to 8 of the printed list and name which move each one was.
- [CONTRACT] end of chapter: the last prose is the reference paragraph "An `optimize` is written in the manifest and has no flags of its own" - the hand-over to chapter 38 is missing, though the chapter has earned it ("Neither method saves you from the checks of this part: a second start, the margins of the winner, the real parts") - close on that sentence and the question chapter 38 opens with: the winner has two margins at zero; what happens with real parts.

**Verdict:** keep, with light touches. It is already what the rubric should describe: a task, the feature it needs, a run, a hand check, and the ways it goes wrong, each made to happen.

### Chapter 38: Parts that are not exact (`tolerances`, @L29657)

**Role today:** teaching, with a short reference table at the end. The reader can put a number on the yield of a sized design, say how far the number can be trusted, find the limit and the part that cost the yield, and let the search centre the design.

**Contract today:** opens yes, closes no. "The search of chapter 37 answered for one exact circuit: this transistor, this resistor, this load. Nobody builds that circuit." Prerequisites stated: "You need chapters 35 and 37, and the slopes of chapter 36 for one section." It ends on "The forms of a draw"; chapter 39 is named only inside that table's paragraph: "Chapter 39 needs the second, and shows what goes wrong with the first."

**Designs and hosts:** the amplifier stage, at the winner of chapter 37 (`spread`, `center`, `proof`) and with slopes (`look`). CLI: 7 commands. Python: 0. Rust: 0.

**Works and stays:**
- "Will it survive real parts?" (@L29666): the bad result is explained before the reader can doubt the tool: "the design sits on two edges, a random part pushes it over each edge half of the time, and a half of a half is a quarter."
- "Search for the yield" (@L29710): the check people skip is made a step: "The 80 % was counted on the hundred draws the search itself tuned for, and a search will fit whatever it is shown." Then 78.5 % on fresh draws: "a number you can put in a design review."
- "How far to trust a yield" (@L30809): six seeds, one design, and the square-root rule turned into what a count can tell apart: "100 | 4 points | a design that works from one that does not".
- "Which limit fails, and which part does it" (@L30942): the strongest page of Part 4. One run with slopes predicts what 2000 runs measured ("The two columns agree to a few percent"), then gives the decision: "A resistor ten times better, at ten times the price, buys nothing ... You now know where the money goes before you spend it."

**Falls short:**
- [HOST] "Which limit fails, and which part does it" (@L30942): "Write the table to a file with `--csv` and count them, for the two thousand draws of `proof`" - the chapter's main analysis (count the negative entries of each margin column; multiply slopes by spreads and take the root of the sum of squares; the standard deviation of each margin over 2000 draws) is program work, the table it yields is given with no command and no program, and the chapter has no Python or Rust listing at all - one host box (`monte_carlo("proof")`, count per margin, spread per margin) whose output is the first table and the last column of the second; this is the standing rule on host examples, and the place where a program earns it.
- [CLAIM] same section, last table: "all four, with `k` at 2.5 % | 89.3 %" and "all four, with `rd` at 0.1 % | 78.5 %" - seven yields from seven runs, one command shown ("piperine run proof --jobs 4 --vary m1.k=normal,rel=0.05") and no output; the rows "all four, with …" need four `--vary` flags the reader must work out - the same host box can loop over the seven cases and print the table.
- [CLAIM] "How far to trust a yield" (@L30809): the table "Seed | 11 | 12 | 13 | 14 | 15 | 16" - only seed 14's line is printed; five of six numbers have no run on the page - a three-line host loop over the seeds, or say in one clause that the other five are the same command with another seed (and hold them in the inventory as claims).
- [CLAIM] "Search for the yield" (@L29710): "Left to converge, this search runs more than three times as long and gains one unit in a hundred." - a result with no run - give the two numbers (candidates, yield) of the unbudgeted run as a held claim, or cut to "gains almost nothing".
- [REPEAT] opening and first section: "the tool that counts it is the Monte Carlo run of chapter 11" and, eight lines later, "Chapter 11 gave you the tool: a Monte Carlo run." - the same pointer twice - drop the second.
- [REPEAT] "The forms of a draw" (@L31027) against chapter 11, "Parts that are not exact: Monte Carlo" (@L5716): "With `per = "instance"`, the default, each instance gets a draw of its own: two resistors of one reel ... With `per = "global"`, one draw is shared by all of them" restates chapter 11's "`per = "instance"` draws `r1` and `r2` apart, as two parts from a drawer are; `per = "global"` would move both by the same deviate"; the seed sentence ("the same seed gives the same units, whatever the number of jobs") restates chapter 11's "on one core or on eight" - acceptable in a closing reference table; if chapter 11 is thinned to an announcement, this becomes the one home.
- [TERM] "Will it survive real parts?" (@L29666): "a param that an instance gets from another param is set through that one, and a draw of it is refused (E0802)" - chapter 37 used E0802 for something else ("ending in `not simulated: E0802`", a candidate stopped by a `where`); one code with two readings and no place that says what E0802 is - one clause giving the code's meaning the first time it appears (chapter 37), and check chapter 14 lists it.
- [CONTRACT] end of chapter: closes on "Change the seed to get fresh units, and keep it to compare." - nothing says what the reader has after the four chapters or what chapter 39 asks of them - two sentences: the path (margins, map, slopes, search, yield) is complete on a stage a pencil can check; chapter 39 walks it on a converter where the pencil cannot.

**Verdict:** touch. The reasoning is excellent and should not be rewritten; it needs the host box the standing rule asks for, and a run or a held claim behind each table.

### Chapter 39: A design from end to end (`converter`, @L31054)
**Role today:** teaching. The reader takes a converter's controller from requirements to values that ship.
**Contract today:** opens yes ("Nothing new is introduced until late in the chapter. What is new is the order, and the judgment between the steps."); closes with a checklist, not a hand-over.
**Designs and hosts:** the buck of chapter 10 with a PID, two corners, 200 boards. CLI 11, Python 0, Rust 0.
**Works and stays:**
- The requirements table that says where each line goes (@L31063).
- "Tune at one corner, and see why not" (@L31243): "First make the classic mistake, on purpose."
- "A better score is not yet a better design" (@L31498): 92 % against 99 %.
- "A requirement that does not close" (@L31565): "That is a sentence you can take to a meeting".
- "Before you trust a search" (@L31577).
**Falls short:**
- [LANG] no host in the Book's most complete design: the loop of search, boards and a wider band is run by hand, by typing gains from one run into the next - one Python program that runs `wide`, then `wide_boards` with the winner, is what a host is for.
- [REPEAT] the buck: "the buck converter of chapter 10, grown a little" with other values (4.7 µH, 22 µF, 500 kHz against 22 µH, 100 µF, 100 kHz) - declare the family once: one power stage, two sets of values, why.
**Verdict:** keep. This chapter is the measure for the others.

### Chapter 40: A first firmware (`mcu-first`, @L31613)

**Role today:** teaching. The reader can write a firmware in Rust, place it on an MSL board as the program of a chip, run both, and say what a pin is electrically.

**Contract today:** half. The opening says where the reader comes from and the part's path ("Until now every model in this book was written in MSL."; "The five chapters of this part are one path."). The close does not say what comes next: the chapter ends on the param table and a "Try it" box, with no sentence that hands over to chapter 41.

**Designs and hosts:** blink into 1 kΩ; the same with 100 Ω (overcurrent); button and LED (`follow.msl`). Three CLI runs with real output. Python: 0. Rust host program: 0 (Rust appears only as firmware).

**Works and stays:**
- @L31613, the opening question: "You could rewrite the program as an MSL model. Then you would test the copy and ship the original." The reason for the whole part in two sentences.
- "Run it" @L31755 into "What a pad is" @L31787: the output shows 3.22 V, the text asks why, and the next section answers with arithmetic: "The driver's 25 Ω and the board's 1 kΩ are a voltage divider: 3.3 V × 1000 / 1025 is 3.22 V". A number the reader did not expect, then its cause. This is the pattern the Book should copy.
- "Too much current" @L31841: a rule with its reason, "Why wait 1 µs? Because short peaks are normal."
- "Reading a pin" @L31881: "A button with 50 kΩ of dirt on its contacts, against the 45 kΩ pull-up, leaves the pin at 1.7 V: between the thresholds, never low." A board fault a logic simulator cannot show.
- "Three pieces" @L31631: the table of firmware, target and board before any code.

**Falls short:**
- [VOICE] status box @L31613: "This part is a draft, written from the design of the toolkit before its tests ran together." - a note about how the text was produced opens the reader's first page of the part - when the listings are held, reduce it to one line that names the blocks not run, or drop it.
- [LANG] "Run it" @L31755: "Skip them until then." - four `limits` lines head every output of the part (about 40 lines over five chapters) and the reader is told to ignore them for three chapters - show the output without them here (`data-cli-lines`) and show them whole once, in chapter 43.
- [CLAIM] "Reading a pin" @L31881: "A button with 50 kΩ of dirt on its contacts ... leaves the pin at 1.7 V" - a value with no run behind it, in a chapter whose strength is that every number is run - add the run (one param changed) or mark it as hand arithmetic (3.3 × 50 / 95).
- [CLAIM] "The chip and its numbers" @L31934: "refuses the run on the first difference, naming it" - a refusal with no listing of the message - show the diagnostic (the fixtures of `E0373` exist) or cite the chapter that does.
- [TERM] "The board" @L31712: "the pins of a package are the fields of a struct of nets" - chapter 6 calls this a bundle ("A `struct` whose fields are all carriers is a bundle: a cable.") and the word is not used here - say "a bundle (chapter 6)".
- [TERM] "The simulator's target" @L31679: "Every device library that Piperine loads has one entry with that name (chapter 18)" - a forward-in-depth reference to the ABI for a reader who came from Parts 1 and 4 - keep the sentence, say in five words what a device library is.
- [ORDER] end of chapter: no closing line - add one: what the reader can do now, and that chapter 41 closes a loop with it.

**Verdict:** touch. The best first chapter of any part; it needs a close, the status box reduced, and the two unbacked claims given a run.

### Chapter 41: Measure and act (`mcu-measure`, @L31963)

**Role today:** teaching. The reader can read a voltage with the ADC, drive a synchronous buck with a dead-time PWM, close a PI loop in firmware and judge two sets of gains, and trip the stage.

**Contract today:** opening yes ("A blinking pin proves that the pieces fit. The reason to simulate firmware with a circuit is a loop"). Close no: it ends on the ESP32's missing break input and a "Try it" box.

**Designs and hosts:** `adc.msl` (divider on a 6.4 V rail); `SynchronousBuck` (22 µH, 47 µF, 12 V in, 5 Ω, 200 kHz) with `VoltageLoop`; `break.msl`. Two CLI runs with output, three figures from runs of the chapter 44 board. Python: 0. Rust host: 0.

**Works and stays:**
- "Measure: the converter" @L31972: the code is predicted before the run ("The code of 2.0 V is 2.0 / 3.3 × 4095.") and the output is read past the obvious: "Each turn of the loop is the 1 ms of the delay plus 2.5 µs for the conversion and the calls, so the readings slowly drift later."
- "Act: the power PWM" @L32061: "Each line is a decision a power designer makes:" then four config lines read as four design decisions. API taught as engineering.
- "Will it hold? Two sets of gains" @L32195: the question is the reader's, the answer is two runs and a hand model side by side in one table.
- "Switching off: the trip" @L32329: the output is read event by event: "It prints `tripped` three times, and the gates switch again only after the comparator opens at 60 µs."
- "Try it" @L32329 end: testing `VoltageLoop` with no chip.

**Falls short:**
- [CLAIM] "Act: the power PWM" @L32061: "a synchronous buck, the step-down converter of chapter 39, now with a command of its own for each of its two switches" - it is not that converter: chapter 39's is `PowerStage` with `RSwitch` driven by a `Bit`, 4.7 µH, 22 µF, 500 kHz, 3.3 V out; this one is a new module, 22 µH, 47 µF, 200 kHz, 6.4 V, `tanh` gates - either make it the same stage with a gate driver in front, or say exactly what was kept and what changed and why.
- [JUMP] the `SynchronousBuck` listing @L32061: `let upper = enabled * (0.5 + 0.5 * ((v(high, vss) - vth) * 20.0).tanh());` and the `sqrt` body diodes arrive in one 35-line block; the text explains the diodes but never the `tanh` switch or the `sqrt` diode form - two sentences on the smooth switch and the smooth diode, or build on chapter 8's forms and cite them.
- [VOICE]/[CLAIM] "Will it hold?" @L32195: "The cause of the swing is not proven. A likely one: the duty moves in whole counts of the timer" ... "A firmware with a finer duty was not run." ... "the model does not say." - a paragraph of lab notebook in a teaching chapter; the reader is left with an unexplained 40 mV swing in the chapter's main result - run the finer-duty firmware and state the cause, or cut to one sentence that states what is measured and points to an owner in `GAPS.md`.
- [CLAIM] same section: "Output, hand model ... swings from −22 to +33 V" and "By the hand model the low gains hold with one update in one, two or three periods (6.23 to 6.44 V in the worst of the three)." - the hand model is cited for six numbers and is not in the Book or a listing - give it as a short listing (Python, held) or drop the column.
- [CLAIM] "Act: the power PWM": "A timer clocked at 80 MHz has 400 counts in a 200 kHz period" against, later, "In that model a period has 800 counts" - the two numbers disagree and neither is tied to the chip the chapter runs on - state the clock of the chip used and one count.
- [CLAIM] "What the converter does to the pin" @L32036: "Make the divider 2.2 MΩ and 1 MΩ to save power ... the converter reads low" and "so all of this shows in a run, including the small kick each sample gives the pin" - the chapter's most practical board fault has no run - add the run with the large divider (the code falls) and with the 1 nF cure, as chapter 42 does for the pull-up.
- [ORDER] "Both: closing the loop" @L32127: "The whole board and the whole firmware are in chapter 44. Here, look only at what the loop should do." then three figures of that board - the result is shown two chapters before the thing that produced it, and chapter 44 shows the third figure again - give the board here in full (it is this chapter's design) and let chapter 44 only retarget it.
- [LANG] "What the converter does to the pin": the table of four ways to convert (`ProvidesAdcSequence`, `ProvidesTriggeredAdc`, `ProvidesAdcStream`) lists capabilities with no task - keep one line and move the table to the reference end of chapter 44.
- [TERM] "Both: closing the loop": "`chip.spend_us(3)` ... Chapter 43 explains why the firmware has to say it." - acceptable forward pointer, but the reason is one sentence ("code between calls takes no simulated time") and belongs here.

**Verdict:** rewrite in part. Measure, act and trip stay as they are; the loop section needs the board in the chapter, the hand model shown or removed, the swing explained, and the false "of chapter 39" corrected.

### Chapter 42: Talk to other parts (`mcu-buses`, @L32403)

**Role today:** teaching. The reader can put a sensor on I2C, read it with an unmodified community driver, model the sensor in MSL, watch the bus, and recognise a weak pull-up and a timeout.

**Contract today:** opening yes, as a task ("The question of this chapter is the one you ask when a new board arrives: does my driver talk to the part that is on this board?"). Close no: it ends on the list of drivers "Whether the others pass is not known here." and a "Try it".

**Designs and hosts:** thermometer firmware with `sht4x`, `Sht4xModel` on `I2cTarget`, `I2cMonitor`; three runs (4.7 kΩ, 100 kΩ, 100 kΩ with a 10 µs timeout), all with output. Python: 0. Rust host: 0.

**Works and stays:**
- "A sensor on I2C" @L32412: one sentence to carry through the chapter, "Keep that in mind: on I2C a high level is made by a resistor.", and the chapter cashes it twice.
- "The other end of the wires" @L32450: the number is checked by hand end to end: "(41.5 + 45) / 175 × 65535 is 32393, which is 0x7E89, the bytes 126 and 137." then "The two thousandths are the driver's, and now you know your firmware has them."
- "A pull-up that is too weak" @L32522: prediction table (0.57 µs against 12 µs), then the run confirms it: "The first write is complete at 289 µs where it took 60 µs before".
- "A timeout that gives up" @L32558: "an analyser that shows nothing at all does not mean the firmware never tried." A bench lesson from one changed line.
- The close of the three runs: "Both are what the bench shows. Neither exists in a simulation where a bus is a function call."

This is the best chapter of the part and one of the best of the Book: one design, one question, three runs, every number predicted and then read.

**Falls short:**
- [DRY] "The other buses" @L32589: "SPI has a clock, a data wire in each direction, and a select wire per part." / "CAN is the bus of cars and machines: a pair of wires driven by a transceiver." - after three run sections, four buses in a table and a paragraph each with no run - keep the table as a map, cut the paragraphs to what differs from I2C, or give UART a run (chapter 44 uses it).
- [CLAIM] same section: "the `UartEnd` reports each byte whose frame was wrong instead of handing over a silent wrong value" - no listing - show the record of a baud mismatch or cite the test.
- [CLAIM]/[VOICE] same section: "This part ran the first of them, in this chapter. Whether the others pass is not known here." - the Book says it does not know whether its own product works - name only drivers that a test runs, or drop the list.
- [JUMP] same section: "write its behavior in Rust, as a firmware on a second small simulated chip, in target mode" - a whole modelling technique in three sentences with no example - one line and an owner, or a short example.
- [TERM] "The other end of the wires": "`Sht4xFrame::of` is a plain MSL function" - the function is used in the listing and never shown - show its four lines or say where it is.
- [ORDER] end: no closing line to chapter 43.

**Verdict:** touch. Keep the I2C story untouched; tighten "The other buses" and add the close.

### Chapter 43: Time and faults (`mcu-time`, @L32625)

**Role today:** mixed. Half teaching (firmware time, watchdog reset, two tasks) and half catalogue (three waiting styles, isolation, brown-out, limits). The reader knows what the simulated time claims and what happens at a hang, a dip and a memory limit.

**Contract today:** opening yes ("The last three chapters showed firmware that works. This one is about the edges"). Close no: ends on `piperine-mcu size` and a "Try it".

**Designs and hosts:** UART echo in three styles (built, not run), two async tasks (`tasks.msl`, run), watchdog (`watchdog.msl`, run), isolated firmware (MSL fragment), limits table (not run). Two CLI runs with output; one output "Expected, not run yet". Python: 0. Rust host: 0.

**Works and stays:**
- "Whose time is it?" @L32634: three rules, then the honest limit in a box: "It does not tell you how long your code takes to execute, or whether an interrupt handler meets a deadline of a few microseconds. Measure those on the chip."
- "An edge is special" @L32739: the cost model the user needs to debug a slow run: "If a simulation with firmware is slow, look first for an edge interrupt that is enabled and not needed."
- "A firmware that hangs" @L32747: the run is read to the microsecond ("50 ms after the one feed at 10 ms, plus two microseconds") and turned into a board question: "With every pin released, what holds the gate of the power switch low?"
- The two watchdogs told apart: "It has nothing to do with the chip's watchdog."

**Falls short:**
- [ORDER] the chapter is seven topics with no design carrying them: time, waiting styles, async, edges, watchdog, isolation, brown-out, limits - the title "Time and faults" is two chapters' worth and reads as "what was left" - carry it with the bench supply: its loop misses a period, its sensor wire breaks, its rail dips; or split into "Time" (with chapter 41's `spend_us`) and "When it goes wrong".
- [LANG] "Three styles of waiting" @L32653: "Embedded Rust has three styles of doing that, and `embedded-hal` has traits for each." - three listings of the same echo, none run, and the one run of the section admits "Nothing on this board sends a byte, so the echo never echoed" - put a `UartEnd` that sends bytes on the board and show one echo; make the three styles one table plus the one the reader will use.
- [CLAIM] "The supply dips" @L32812: "when the supply falls under the brown-out level (2.4 V by default), it holds the firmware in reset" and the motor story - no listing, no run; the section itself says "Here it needs only that the regulator and the load are in the circuit." - run it: a `Supply` that dips, the `reset` record with cause "brown-out".
- [CLAIM] "A firmware in its own process" @L32799: "The results of a run are meant to be the same either way, to the last bit." / "neither was run." - "meant to be" is not a claim a Book can hold - run the isolated blink and compare, or state it as the design with a test as owner.
- [VOICE] "Will it fit?" @L32820: "Expected, not run yet. The program was not run for this draft. This is the form of its table, from its source, with the numbers left out:" - a table of `...` is not a listing - run `piperine-mcu limits` or remove the block until it runs.
- [DRY] "Will it fit?": "No factor has been fitted yet. So the column `estimate` is empty, the state says `not calibrated`, and the margin is judged on the host's raw bytes." - a long section on a feature whose result is, today, empty - shorten to what the reader can use ("3 MB of 4 MB is a worry, 40 kB is not") and the exact tool, `piperine-mcu size`.
- [CLAIM] "A firmware in its own process": "it can start about 1,000 times in one process before a start is refused by name" - an implementation limit with no reference and no use to the reader of this chapter - move to reference.
- [TERM] "Tasks: async" @L32691: "A firmware written for Embassy ... runs on the crate `piperine-mcu-embassy`" - a crate named once with no example - one listing or one line in the reference list.

**Verdict:** rewrite. The content is right and the honesty is right; the shape is a list. Give it one design to break (the bench supply) and run what it claims.

### Chapter 44: One firmware, two targets (`mcu-targets`, @L32866)

**Role today:** teaching (a capstone) with a reference tail. The reader can lay out a project whose one firmware builds for the simulator and for a chip, and has read the whole bench supply.

**Contract today:** opening yes, as a question ("can the firmware I simulated be the firmware I flash?"). Close: partly. "What this part does not claim" closes the part honestly, but nothing says what the reader can now do or where the Book goes from here; the Book ends on a "Try it".

**Designs and hosts:** the bench supply (ESP32-WROOM-32E package, `SynchronousBuck`, `Sht4xModel`, `UartEnd`), one firmware, two targets; one CLI run with output, two figures (steady load, load step). ESP32 half: never compiled. Python: 0. Rust host: 0.

**Works and stays:**
- "The two targets" @L33049: "The line `Supply::run(chip, &Wiring::BENCH_SUPPLY)` is the same in both files, letter for letter. That is the claim of this chapter, made in code."
- "The wiring, as data" @L32896: "If you write `CHIP.adc_pin(18)`, the build fails, because pin 18 is not. A wrong pin is the most common mistake on a new board, and here the compiler finds it."
- "The firmware" @L32937: "Three honest remarks about this firmware, since it is an example people copy." The limits of the example said as engineering, not as apology.
- "The simulator's command line" @L33158: the load step read in numbers and bounded: "That is the answer for this stage and this step of the load, and not a rule."
- "Try it" at the end: the broken sensor wire, which joins chapters 42, 43 and 44 in one question.

**Falls short:**
- [CLAIM] "The two targets" @L33049: "this file and that half of the support crate have not been compiled here. Two things are known to be missing from the program as it stands: a panic handler and the application descriptor" - the chapter's title claim, two targets, has one target; a listing known not to build is printed as code - the chapter cannot earn "excellent" until the ESP32 half is built (in CI or by the user) or the chapter is retitled to what it shows.
- [VOICE] the "not run" refrain: "Say it before the code." / "Once more: these three lines are what the code was written for, and they were not run here." / "the chip's has no tool version to give, because it was not run" / "Here too, the simulated half is written and the board half waits for a bench." - said six times in one chapter, then again as a list - say it once, in the status box, and mark the blocks.
- [REPEAT] "The simulator's command line": the millivolt figure and its caption ("The same output from 5 ms on, on a scale of millivolts: at rest while the loop works ...") are chapter 41's third figure, word for word, and the paragraph after it retells chapter 41's reading - show it in one place (here, with the board), and let chapter 41 refer forward or, better, own the board.
- [CLAIM] "The simulator's command line": "This run is on a copy of the board with one more module, which is not in the example" - the chapter's most instructive run comes from a file the reader does not have - put the second load in the example, behind a param or a second run entry.
- [CLAIM] "When a chip lacks something" @L33276: "The compiler's message names the missing trait, in words close to these:" with an `Esp32C3` that "has no support crate yet" - an invented diagnostic - use a real one: ask the ESP32 for `ProvidesBreakInput`, which chapter 41 already says it lacks, and paste the build's message.
- [CLAIM] "Is the support crate right?" @L33289: the conformance suite is described ("prints one line per check, `PASS` or `FAIL` with a reason") with no listing and no run, though "In the simulator ... the suite runs as a test" - show ten lines of its output.
- [JUMP] the 97-line firmware @L32937 of which 67 lines are cut on the page: "You have seen its parts. Here they are together, complete:" - the `where` clause with six capabilities, the report timing and the over-temperature path were never seen - walk the three unseen parts with `data-host-lines`, as Part 1 does for host programs.
- [LANG] no host program anywhere in the part: the figures of chapters 41 and 44 come from "`--csv supply.csv`" and an unnamed plotting step - a reader of Part 4 expects to ask the board a question from Python (settling time, the worst dip of the load step, a sweep of the gains) - add one Python listing that turns the two-gain comparison into a measured table; it also ties Part 5 to Part 4's method.

**Verdict:** rewrite the frame, keep the core. The project layout, the wiring as data and the load-step reading stay; the chapter waits for the ESP32 build, and the status language collapses to one box.

---

## Across the groups: what each reader found

### The reader of chapters 3-7 and 12-14

#### Across these chapters

**The five strongest findings**

1. **The path to a circuit is blocked by three language chapters.** After chapter 1 runs an RC filter, chapters 2, 3 and 4 build no circuit (chapter 3: three scaffold runs, chapter 4: one), although chapter 1 says "Each chapter of the language builds one or two small circuits". Chapter 5 ("Values in hardware") is where hardware starts again, and it is the best teaching chapter of the group; it is hidden under a title about values.
2. **Terms run ahead of their chapters.** The "eleven concepts" table (@L1718) uses carrier, elaboration, Newton iteration and microstep before chapters 6, 7, 8 and 9 define them; record tables print "(0.5 µs, 0)" from chapter 5 on; chapter 6's tables use `Sda`, bundles, `flip`, operands, `prev()` and `init()` before they exist; chapter 13 uses `?`.
3. **Precision defects a verifier can check by line.** Chapter 14's symptom table has five stale chapter numbers; chapter 13 does not hold the method lists that chapters 2 and 3 send the reader to; chapter 7 names "the `Step` of chapter 1" (it is `StepSource`); chapter 3's status contradicts chapter 4's; chapter 14 shows two diagnostics in a format the tool does not print; chapter 5 says values are "near" where the output shows them exact. Against the spec: "Arithmetic and ordering have no trait" (ch. 4), `bool` and `PartialOrd` (ch. 4), "`include_str` ... only in a `const` initializer" (ch. 12).
4. **Claims without a run cluster in the designs a reader most wants.** The DC motor ("133.3 rad/s ... 2.67 A"), the self-heating resistor, the valid/ready slice, the low-pass with memory, the PI controller, the switched-capacitor integrator, the templates and every fragment of chapter 13 are printed with no output; the ladder's one interesting result is withheld ("The times are left for you").
5. **The audience assumed is a Rust programmer.** "What a model may not do" (ch. 3), the mistakes tables of chapters 3, 4 and 5 (`&dyn`, lifetimes, `Vec::new()`, `println!`, `#[derive(Clone, Copy)]`) and "exactly like `name.rs`" (ch. 12) explain MSL by what Rust has and MSL lacks. For the analog or digital engineer these are dry lists; collected in one appendix they would serve the Rust reader better too.

What is already excellent and should be the model for the rest: chapter 12's dependency story, chapter 5's "a familiar form means something new" list and host tabs, chapter 6's alarm line ("Three records, not four"), chapter 7's ladder paths and `lowpass`, chapter 14's symptom table.

**Do chapters 3-7 come too early?**

Partly. Chapters 5 and 6 and the first half of 7 are needed before chapters 8-11 and should come sooner, not later. Chapters 3 and 4 and the second half of 7 are mostly not needed.

Needed before analog, digital, mixed and simulation (chapters 8-11):
- from chapter 3: `Option` with `unwrap_or` and `match` (optional params, `idt(x, ic)`, absent inputs); a field-less enum with `#[derive(PartialEq, Repr)]` and an exhaustive `match` (state machines); struct basics (for bundles). About a third of the chapter.
- from chapter 4: how to *read* `Bit<u8>`, `Option<f64>`, `Ladder::<3>`, `T: Repr`; that `#[derive]` names traits. Two pages.
- from chapter 5: all of blinky, `emit`, the host tabs, `Repr` on a wire, first values, `Option`/`Logic` on wires.
- from chapter 6: the four kinds of wire, signals, ports and directions, `gnd`, "analog and digital never touch directly"; the alarm line can wait for the resolved-net part of chapter 9 that reuses it.
- from chapter 7: the netlist body, placement and params, generation, `pub` and paths, modules with a result (`idt`, `lowpass`).

Can come later, when a design asks for it:
- chapter 3: tuples and arrays in depth, the full pattern table, enums with fields, `impl` methods, record variadics, "may not do".
- chapter 4: declaring traits, generic functions and types, const-generic arithmetic, `where` on functions, closures and `Fn` bounds (first real uses: `impl Resolve`, `Dff<T>`, `Ladder<N>`, `limit`, templates).
- chapter 6: declaring a nature (the `impl Potential` block), `Resolve` theory, a nature of your own, bundles.
- chapter 7: templates, the alias chain and alias as a value, host metadata, multiplicity.
- chapters 12-14 sit well where they are as a group; within them, chapter 13 is reference, and chapter 14's debugging method deserves to be stated near chapter 5.

A possible order that keeps every listing: 1 Welcome (RC) → blinky, `emit` and hosts (from 5) → wires and ports (from 6) → building from parts (first half of 7) → just enough types (from 3, plus the reading part of 4) → analog → digital (with `Logic`, resolved nets) → mixed → simulation; then "writing reusable models" (rest of 3, 4, 6, 7) before packages.

### The reader of chapters 15-17 and 21-23

#### Answers to the special questions

**(a) Chapter 15: tutorial versus reference.**

Tutorial a reader needed earlier, with the chapter it belongs to:

| Section of chapter 15 | Belongs in |
| --- | --- |
| "What a run prints": `--print 'i(r1)'`, the current of any part | 8 (analog behavior) |
| "Describing a design": operating-point variables (a named `let` is printable) | 8 |
| "Tables and plots as files": `--plot file.svg`, `--plot -`, `--csv` with the host tabs | 1 (first run) or 8 (first waveform) |
| "The solver's options": `--nodeset`, tolerances on `lowpass.msl` | 11 (inside a simulation) |
| "Five more analyses": `tf`, `pz`, `sens` | 11, or Part 4 chapter 36 (slopes) for `sens` |
| "Five more analyses": `pss`, `--fourier`, distortion | 11, used again in 39 (converter ripple) |
| "Five more analyses": `sp` | Part 3 chapter 33 (transmission lines) |
| "A raw file for ngspice" | Part 3 chapter 24 (using the SPICE library), where the ngspice user arrives |
| "A shell on a run: piperine repl" | 11 (set a param, run, continue) |
| "What a run prints": unnamed instances `Watched#[0]` | 7 (modules and hierarchy) |
| "A bigger project: the buck converter" | 10 (mixed) as its closing, or 39 |

Reference that stays: the command table, "A project, its benches and its runs" (without the repeated
files), "The run table" (the table, not the 44-key listing), "Three ways to ask for a run", the table of
shapes and "How values are written", the stream filter table and the JSON Lines format, the vector naming
rules of the raw file, "Params for one run", "Always compiled", "The other commands", "Commands of your
own", "The same, from a program", "Output, errors and exit codes" with the mistakes table.

**(b) Chapter 23: only detail?** No. About two thirds is the detail it promises. It still teaches, for the
first and only time in the Book: a param set at a time during a transient; the whole interactive
transient (`run_until`, `Wait`, `read`, `force`/`release`/`forceable`, `continue_to`, `analyze_here`);
reading Fourier results from a program (`outcome`); and cancelling a run. `source` and `drive` are
defined and never shown at all. The teaching is good; it is in the wrong chapter by the user's rule.

**(c) Chapters 16, 17, 21, 22.** Yes, all four are reference. 16 is an appendix by nature (and today it
is the last page of Part 1, after the command reference). 22 is one page of contributor map with no
listing; it repeats 21's stages and should merge into 21 or become an appendix. 17 and 21 are short
reference chapters with one good idea each ("who drives this signal?", "the generated Rust is meant to be
read") and fit a "how it works" reference part or appendices equally well; neither is on the path of a
reader who builds circuits.

#### Across these chapters

1. **The command-line chapter hides six tutorials.** `pss`, `sp`, the Fourier table, the raw file,
   `repl`, `info`/operating-point variables and `i(part)` are taught only in chapter 15, a reference at
   the end of Part 1 ("Beyond `op`, `dc`, `ac` and `transient`, a run can ask for…"). They are written
   well and task-first already; they need to move, not to be rewritten.
2. **The host reference still teaches.** The interactive transient ("So you let the transient run until
   the event, and there it stands still.") exists only in chapter 23, against the standing rule that the
   host chapter holds detail only. It is the best section of the chapter and belongs in a teaching chapter.
3. **No chapter of the six says what comes next.** Four open with a clear "where you come from" line;
   none closes with where the reader goes. Chapter 21's "What comes next" is a project roadmap, not a
   reader's path.
4. **Project status talk inside the Book.** Chapter 21's `Status` callout ("Resistors, capacitors,
   voltage and current sources and a diode with junction limiting run end to end") is stale against Part
   3, and "Twenty-two deliberate faults were planted" is a campaign count. Status callouts also sit in
   chapters 1, 2, 3, 4, 10, 12, 18, 19, 20.
5. **Small precision defects that a numbered cross-reference check would catch:** the cheat sheet's
   "chapters 11 and 26" (the chapter is 35); `gradient` printed by `info` and never explained in
   chapter 15; the crate table without `piperine-python`; `source`/`drive` with no listing and a sentence
   in chapter 15 ("A top with an analog port is refused") that reads against `source(port, …)` on "a node
   port of the top"; the POM tour listing `shown`, not run, and missing the lines that build `design`.

Note on the text files: where a listing in `r5-*.txt` looks broken (`piperine repl step Read it line by
line`, `let level = if ph  amp * level;`, `q` cut on the cheat sheet), the converter ate a `<`; the Book
itself is whole at those places (checked at @L10625).

### The reader of chapters 18-20

#### Special questions

**(a) Chapter 18 against `docs/abi/`.** About half of the chapter by length restates the document of
record: "The data types" (@L10985-11445) is ABI §1-§8 as Rust structs plus a prose reading of each
field; "Reference" (@L11447-11620) is ABI §3.4, §5, §7.1, §7.3, §8 and §10 as the same tables; the
nine-kinds table is `docs/abi/index.md` verbatim; "Where does X go?" is Annex A.3; the solver-keeps table
is Annex C; "How the solver uses a shape" follows Annex D phase by phase. What the Book adds, and a
reader would lose if the chapter became only a pointer: the "no memory" argument with its six
consequences, the two devices with their printed shapes, the divider and the flip-flop walked through
the phases with numbers (Annex D has the phases and no example), "What your MSL becomes" (in no ABI
file), the nine refusals as real output, Common mistakes and the Try-it. As a short guide of those
parts, citing `ABI §n` for every structure and catalogue, the reader loses nothing they can use and
gains a chapter that is all teaching. Side note for the ABI's owner: `docs/abi/index.md` still says 28
aspects (20 + 7 + 1) while ABI §7.1 and the Book list 29.

**(b) Chapter 19.** Yes. It is task-first already: a reason to write a device, six devices each adding
one idea, the mistake that motivates each tool, tests, and a conformance check. It lacks only the last
step of the task: a hand-written device placed in a design and run.

**(c) Chapter 20 against chapter 11.** Repeated: the three parts and the owner loop, Newton and its two
convergence tests, gmin and source stepping, TR-BDF2 and the step control, landings, crossings,
microsteps, and the advice on `reltol` / `max_step` / `print_step`. Chapter 11 is better on every one of
them. For a run that does not converge, a designer needs from chapter 20 only: `nodeset` and the
initial-value paragraph (@L13098), the `max_steps` message and how to read it (@L13073), `dt_min` with
E0508 / E0504, `maxrounds` with E0506, `maxmicro` with E0501, the relaxed-loop rule with E0511, and
"What is fixed" (gmin and the rescues are not options). The diagnosis itself ("Reading a failure",
@L6857) is in chapter 11; chapter 20 has no section that starts from the symptom.

#### Across these chapters

1. **Chapters 18 and 20 are each two chapters in one.** 18 = an excellent teaching half + a restatement of `docs/abi/`; 20 = a precise run reference + a compressed copy of chapter 11. Splitting them along that line removes most of the repetition in Part 2 without rewriting the good text.
2. **No device of chapters 18-19 is ever run in a circuit.** "Run the operating point and the middle node sits at 2 V" (@L10927) and "Place two of these in a divider across 3 V" (@L11838) are instructions without a command or an output; these are the only chapters of the three where a stated result has no listing beside it.
3. **Chapter 18 contradicts itself and the ABI on internal nodes**: "Internal nodes and state are private" (@L10848) against "an internal node | a continuous pin whose linkage is `PORT`" (@L11622, ABI §4.1). A precision defect, independent of any rewrite.
4. **Chapter 19 is the model for the rest of Part 2**: a need, then the tool; a growing example; the reader's question asked in the text. Keep it and repair three places (the missing run, the hidden `limit_junction`, the lint talk).
5. **"How do I run analysis X with option Y" has three homes** (chapter 11's knobs, chapter 15's command, chapter 20's tables) and "my run does not converge" has two (11's "Reading a failure", 20's options). The arc should give each question one home and make the others cite it. Maintainer notes in the Status callouts ("feature `device-abi-simplification`", "bit-for-bit equal to the solver it replaced") should leave the reader's page.

### The reader of Part 3, chapters 24-34

#### Part 3: The SPICE library (chapters 24 to 34)

Read in full: chapters 24 to 33 (text of `origin/all-join-round-5`). Sampled: chapter 34 (its opening, the tables of `Resistor`, `SemiconductorResistor`, `Diode`, `Vdmos`, and its last table). Places are `@L<line>` of `docs/book/content.html`. Listings longer than 45 lines were read cut.

Counts used below (from the text): CLI run commands per chapter 24..33 = 6, 5, 5, 5, 11, 3, 9, 10, 7, 4. Python and Rust host listings in the whole Part = 0. `--analysis noise` runs = 0. `--analysis ac` runs = 2 (25, 28). `--stream` runs = 1 (31). "Common mistakes" callouts = 1 (24). Run commands with no printed output under them: chapter 28 = 6 of 11, chapter 31 = 5 of 10, all others 0. Every block and every stated number I checked in `tests/book/inventory.tsv` has a row (`run`/`holds` with a `piperine/book::spice_*` test), so the proofs exist; what is missing in places is what the reader sees.

#### Across these chapters

**(a) One shape?** Almost. Seven chapters (25, 26, 27, 29, 30, 33, and the SOI half of 32) share one shape per device: an opening table "module / ngspice / what it is / choose it when", then "What it is", "Placing it, and a card", "The parameters that matter", one to four "Use case: …" sections each with listing, command, printed output and usually a figure, then "Reading it back, and limits". That shape is task-first where it counts: the use cases are named for what a designer does ("a shunt that warms up", "a Zener regulator", "reverse recovery", "switching a clamped inductive load", "overvoltage at a motor on a long cable") and every number is explained from the circuit. It is catalogue-first in three places: the VBIC and HICUM sections of chapter 28, most of chapter 31 after the foundry-card workflow, and the HiSIM and GaAs sections (32, 29), where the "use case" is a default process shown to conduct. Those three were written in a different pass: other section titles, numbers in prose with no output block, `dc: Some(0.7)` in the listings.

**(b) Chapter 34.** It should leave the chapter sequence. It is 26 % of the Book's lines and stands between the library and Part 4; its own Goal says it "is for looking things up". An appendix after the last Part (or a separate page) keeps the generator, the test that holds it to the library and every link from the device chapters ("the reference chapter at the end of this part" becomes "the reference"), and Part 4 then follows chapter 33 directly. The 46-row netlist-to-module table of chapter 24 belongs at its head.

**(c) Numbers and ngspice.** No number in chapters 24 to 33 is marked as checked against ngspice. Tables and figures are marked "from the run" (Piperine's own run), and many numbers are checked by hand in the text against a formula. Parity is stated once, globally, in chapter 24 ("each is compared with ngspice on a set of small circuits ... within one part in a thousand plus a microvolt"), and then only negatively, model by model, in each "Limits" list ("differs from ngspice's on purpose"). So a reader knows where the library departs from ngspice by intent, and cannot tell whether the circuit in front of them, or its region of operation, is one that was compared. The tolerance quoted does match the `ToleranceContract`.

**The five strongest findings**

1. **Part 3 has no host program.** Ten chapters, 65 CLI runs, 0 Python and 0 Rust listings, while three places hand the real task to "a host program" with nothing shown: switching loss (30, "which a host program computes from the columns of the same run (chapter 23)"), the transit-frequency curve (28, "Form the transit frequency from the columns at each row."), and gm/id (31, "Divide the two columns."). The standing rule (host examples spread through the teaching chapters) is not met in this Part; these three are where to meet it.
2. **Part 3 and Part 4 do not know each other.** Chapter 31 sets up corners and mismatch and points to chapter 23 for Monte Carlo; the Book's own chapters for that are 35 and 38, and chapters 35 to 39 contain no `std::spice`, `Bsim`, `delvto` or "mismatch". The buck stage that opens chapter 24 is not said to be, or made to be, the converter of chapter 39. The arc breaks exactly where the library should feed the design path.
3. **Two chapters were written in another pass and show it.** Chapter 28 from VBIC on and chapter 31 for BSIM3: 11 of 21 runs print no output (the numbers are in prose, held by tests the reader cannot see), the parameter sections are lists of names ("`xis`, `xii`, `xin`, `xisr`, `xikf`, `xre`, ..."), the listings write `Some(…)` where the rest of the Part does not, and the limits read as porting notes ("ngspice 3.0's setter stores `ldvt0w` but sets the given-flag of `ldvt0`"). Chapters 27 and 30 are the pattern to rewrite them to.
4. **Chapter 34 is in the wrong place** (see b): a quarter of the Book's lines, numbered as a chapter, between the library and the design Part.
5. **Three features are announced in every chapter and never shown:** noise (source names listed in 25, 27, 28, 31; no `--analysis noise` run in the Part), the safe-operating-area records (`bv_max`, `id_max`, `vce_max`, ...; no stream read), and the comparison with ngspice itself (no listing of one comparison). One small run of each, once, in the first chapter where it comes up, turns three repeated claims into three things the reader can do.

**Smaller, across the Part:** no chapter says what the reader already has or closes with what comes next (27 and 30 each have one forward sentence); "the first chapter" twice means chapter 24 (26 @L14822, 27 @L15107); "a card is an alias (chapter 7)" is told three times (24, 28, 31); only chapter 24 has a "Common mistakes" callout, though the Part states several (`cd` is a current in one family and a capacitance in another; `1M`; `is_`/`ic_`; `floating.device.ids`); chapter 32 has no figure.

**Already excellent, change nothing but the small corrections:** chapter 27 (diodes), the power-MOSFET half of chapter 30, chapter 33 (lines), and the first half of chapter 24.

### The reader of chapters 36-38

#### Part 4, chapters 36 to 38 (read after chapter 35 and chapter 11's "Many points from one run")

These three chapters are the best-shaped teaching chapters of the Book. The findings below are small beside what works; none of the three needs a rewrite.

#### What Part 1 should copy from Part 4

1. **Open from the reader's last result, as a question.** Chapter 36: "The map of chapter 35 took 754 runs to show how four margins depend on two params. Most of the time you do not need the whole map. You stand at one design and ask a smaller question: if this resistor grows a little, which wishes gain and which lose?" Chapter 2 opens instead with "MSL has two layers."
2. **State the prerequisites by chapter.** Chapter 37: "You need chapters 10, 11 and 35; the second search method also uses the slopes of chapter 36." A reader can enter Part 4 without reading everything before it; no Part 1 chapter says what it needs.
3. **One circuit carried across chapters, with the next chapter's hooks already in it.** Chapter 35: "The signals `stepped`, `rest` and `early` are for the next section, and the `where` clauses for chapter 37." Part 1 builds a new scaffold per rule (`Literals`, `Arith`, `Flow`, `Functions`).
4. **The task leads, the key follows.** Chapter 37 gives the designer's decision first ("Free the ones you would turn yourself at the bench, and only those"), then the syntax that states it ("The `where` clause of a param is its fence"). Chapter 2 gives the rule first and a run to confirm it.
5. **Pencil before the run, then hold the run against it, and explain the residue.** Chapter 36: "You can say when the edge comes before any run ... 693 µs" then "Both are the hand values." Chapter 37: "The search found the same two values to four digits ... The difference is the bench". (Chapter 1 already does this with the 693.1 ns crossing; chapters 2 to 7 do not have a quantity worth predicting.)
6. **Make the failure happen, and read its message as information.** Chapter 37 has five on-purpose wrong runs (`loose`, `starved`, `forgot`, goal 15, the third start): "Read the message as a measurement." Part 1's "Common mistakes" are tables of code, cause and fix, with no run.
7. **End a section on what the designer now decides.** Chapter 38: "You now know where the money goes before you spend it." Chapter 36: "So `rd` is the param to move, the resting voltage is what it will cost".
8. **Say what a tool is not, where it is introduced.** Chapter 35: "Two things a sweep is not." Chapter 37: "Sizing by search refines a design; it does not replace having one."

What Part 4 should not export: none of the three chapters closes by handing over to the next (the hand-over is always at the next chapter's opening), and chapters 35, 36 and 38 have no host program.

#### Across these chapters

1. **These chapters are the model for the rubric, and they stay.** Task first, a pencil estimate, a held run, the residue explained, and each failure made to happen: "The search then found, with great care, the best place in the solver's rounding" (chapter 37, @L29343). Verdicts: 36 touch, 37 keep, 38 touch; no rewrite.
2. **Chapters 36 and 38 have no host program (and neither has 35); only chapter 37 has (2 Python, 2 Rust).** Chapter 38's central analysis is program work done off the page: "Write the table to a file with `--csv` and count them" (@L30942). This breaks the standing rule on host examples exactly where a program is the right tool.
3. **Tables of results with one command, or none, behind them.** Chapter 38: seven yields with one command shown, six seeds with one line shown, and the failure counts with no command; chapter 37: "the `speed` margin of candidate 0 is 41, and that of candidate 2 is `inf`" in a list the Book does not print, and "ends at `rd` = 9.8 kΩ and says `converged`" with no run; chapter 36: the first `--gradients` command has no output. Each needs a listing or a held claim row.
4. **The running bench carries a flaw the Book names and leaves.** "A margin should still mean something when the circuit is broken; this one does not" (chapter 37, @L29507). Fix it as a taught step or make it the exercise.
5. **No chapter of Part 4 closes its own contract.** Every one opens well from the chapter before and ends on a reference table and a Try it. Two closing sentences each (what you can do now, what the next chapter asks) complete the arc without touching the teaching.
6. **Chapter 36's refusal table is the one dry page:** E0807 and E0808 are described and never shown, appear in no other chapter, and the row for E0809 uses `exclude_gradients`, a key that exists nowhere else in the Book.
7. **For chapter 11's task, not these:** its "Many points from one run" (@L5619) teaches the grid, Monte Carlo and the search with all three hosts on a divider, and Part 4 then re-teaches each on the stage. Part 4's version is the better one. The repeat is light on Part 4's side; any cut belongs in chapter 11.
8. **A tool defect seen in a held listing (not a Book defect):** the step-budget message says "The timestep has collapsed" for a run with "accepted 149, rejected 1" at the maximum step (chapter 37, @L29378), against chapter 11's own reading rule.

### The reader of Part 5, chapters 40-44

#### Across these chapters

**(a) Does Part 5 continue a design the reader knows?** No, though it says it does. Chapter 41 writes "the step-down converter of chapter 39" and then lists a new module: `SynchronousBuck`, 22 µH and 47 µF, 12 V to 6.4 V at 200 kHz, with `tanh` gates and `sqrt` body diodes. The buck of chapters 10 and 39 is `PowerStage` with `RSwitch` on a `Bit`, 3.3 V out, 500 kHz in chapter 39, with a `PidControl` in MSL. The natural bridge is not built: chapter 39 ends with shipped gains `kp`, `ki`, `kd` for an MSL controller, and Part 5 could open with "now the controller is firmware" on that same stage, 3.3 V and all, then compare the MSL controller's start-up with the firmware's. Today the reader meets a third buck with a third set of values, and the gains found in Part 4 are never used again.

**(b) Is Part 5 the best-shaped part for "what you can do with the tool"?** Yes for chapters 40 to 42, no for 43. What the other parts should copy:
1. Each chapter opens with the reader's own question in one sentence ("does my driver talk to the part that is on this board?"; "will my loop hold the output where I want it?").
2. Predict, run, read: a number is worked out by hand, the run is shown, and the difference is explained (3.3 V against 3.22 V; 0.57 µs against 12 µs; 41.5 against 41498).
3. One deliberate mistake per chapter, run, with its symptom as the bench shows it (100 Ω on a pin, 100 kΩ pull-ups, a 10 µs timeout).
4. Language and API enter when the task needs them and are read as design decisions ("Each line is a decision a power designer makes").
5. A part-level path stated once ("The five chapters of this part are one path.") and a capstone that reuses the earlier pieces.
What Part 5 should take from the others: chapter closings that hand over; host programs (it has no Python and no Rust host listing at all); and Part 4's habit of asking a measured question from a program.

**Strongest findings**
1. The part's main result is not closed. Chapter 41's low-gain run swings 40 mV and the text says "The cause of the swing is not proven." with a hand model that is cited for six numbers and never shown. An excellent chapter cannot leave its headline figure unexplained.
2. Draft language runs through the part: one status box per chapter is right, but "not run" is said about fifteen times (six in chapter 44), there are two "Expected, not run yet" blocks, one invented compiler message, and a sentence "Whether the others pass is not known here." The rubric needs a yes/no item: no block without a run behind it, no sentence about the text's own history.
3. "Two targets" has one. The ESP32 half was never compiled and is known not to link. This is a gate on code (toolchain in CI or a run by the user), not on prose, and the task for chapter 44 must wait for it.
4. The buck is a third buck. See (a). One sentence is false today ("the step-down converter of chapter 39").
5. The board of the loop lives in chapter 44, its figures in chapter 41, and one figure is printed in both. Chapter 41 should own the board; chapter 44 should only retarget it.
6. Chapter 43 is a list of seven topics; three of its claims (brown-out, isolation, `limits` table) have no run. It is the one chapter of the part that explains the toolkit instead of doing a task.
7. No chapter of the part ends by saying what comes next. All five open well and stop on a "Try it".
8. The `limits` lines head every output and are explained three chapters late ("Skip them until then.").
9. Chapter 42's I2C story (three runs of one sensor) is already excellent and should be the model chapter for the rubric.

