# Source Edits Specification

**Approved**: yes, by the user's answers to the three questions (2026-12-29); the answers, in the user's words, are
at the end. The reading of the third answer is the coordinator's and is marked there. A criterion that an answer
shaped names its question: (Q1).

For v0.6. Nothing of v0.5.0 changes. The tasks are in `tasks.md`.

## Problem Statement

Today the road goes one way: source text is read into the POM, and nothing goes back. A tool that changes a design
has two choices, both bad. It keeps its own copy of the circuit and writes MSL as output (Volterine today: a
`design.json`, and a `lib.msl` whose first line says "A change made here is lost at the next save"), or it prints
the whole tree again and loses the person's layout.

The user's direction (2026-12-29): the MSL is the truth, changed from the drawing and from the text alike; "a ponte
POM -> Code, sendo que hoje só existe Code -> POM".

The unbreakable rule stands: the POM mirrors the source and nobody writes it. So the bridge is not a POM that can be
changed. **An edit is asked in the terms of the model and answered as the smallest change of the text; a new POM is
read from the new text.**

## What exists (read for this draft)

| Fact | Where |
| ---- | ----- |
| Every declaration, expression, type and path of the POM holds the byte range it was read from | `docs/pom/model.md` (`span` on each node) |
| Generation is held as written: one `let` inside a `for` is one declaration for a thousand copies | `docs/pom/reflection.md`, `Generation` |
| An alias is stored as written; the chain to its module is a walk | CLAUDE.md, `ReflectedInstance::alias`, `core_module` |
| Plain comments are listed beside the tokens, each with its anchor (before a node, after it on its line, inside a container) | `msl/comments.rs` |
| The printer lays out one node; the formatter runs it with hooks and refuses its own output unless every comment is there once and the tree is the same | `msl/print.rs`, `msl/format.rs` (`P0004`) |
| Ids of the POM (`DeclarationId`, …) are places in the arenas of one reading; a second reading gives other ids | `pom/ids.rs` |
| The formatter puts one blank line between every two items of a file, two `use` lines included, and keeps the blank lines of a module's body as written | checked with `piperine fmt`, 2026-12-29 |

## Goals

- [ ] A tool changes a design through eight kinds of place and four verbs, with no text handling of its own.
- [ ] Every byte the edit does not name stays: comments, blank lines, spacing, the order of members, line endings.
- [ ] New text is laid out as the formatter would lay it out, and only the new text.
- [ ] What was not asked does not change meaning: every other name still points at what it pointed at.
- [ ] An edit that cannot be made is refused by name, with the place in the source that says why.
- [ ] After any change of the text, by an edit or by hand, a tool finds which declaration is which.
- [ ] Several edits are one change with one undo, and the undo gives back the bytes.

## Out of Scope

| Item | Reason |
| ---- | ------ |
| A POM that can be changed in place | The unbreakable rule |
| Edits of statements inside `analog` and `digital` blocks, of functions, structs, enums, traits and impls | A person writes behaviour in a text editor; a schematic never does. `Rename` still reaches the names used there |
| Changing one copy of a loop, or one use of a module | Not something the source says; see SED-08 |
| Positions, wire shapes, sheet sizes, symbols chosen | The application's own file (`volterine-futuro.md`: "um arquivo ao lado com apenas posições e fios") |
| What an attribute means, and who may mark what | `design-attributes`. Here an attribute is a member of a list like any other |
| Formatting text that exists | `piperine fmt`. An edit never formats a line it did not write |
| Moving an item to another file, extracting a module from a selection, inlining | Refactors of a code editor; `lang-server` may build them from these edits later |
| Writing files, watching the disk, merging two people's changes | The language gives text changes; `piperine-api` writes them (SED-13); merging is the version control's |
| A CLI verb (`piperine edit`) | No user for it; the hosts are Rust and Python |

---

## The vocabulary (a)

### Places

An edit names a place of **one reading** of the design: a handle of the POM's reflection. Two forms of place exist.

A **list** is an ordered run of members the grammar writes between two delimiters. Eight lists are in the vocabulary:

| List | Its members | Example |
| ---- | ----------- | ------- |
| the items of a file | modules, aliases, constants, `use` lines, `mod` lines | `lib.msl` |
| the ports of a module | ports | `(p: Electrical, n: Electrical)` |
| the body of a module | params, signals, instances, generations | `{ signal a: Electrical; let R1 = …; }` |
| the body of a generation | the same as a module's body | `for k in 0..n { … }` |
| the connections of an instance | expressions, by position | `(vin, vout)` |
| the bindings of an instance or an alias | `param: value` pairs | `{ r: 1k }` |
| the attributes of a declaration | attributes | `#[…]` lines above it |
| the group of a `use` | leaves | `{Capacitor, Resistor}` |

A **slot** is one expression, one type or one name that a declaration holds: the value of a binding, the expression
at a connection, the default of a param or a port, the type of a signal, a port or a param, the module an instance
names, the arguments of an attribute, the bound of a `for`.

Any other list or slot of the grammar is outside the vocabulary and is refused by name (SED-07). The rule is one;
the table is the measure of what is proven.

### Verbs

| Verb | Asks | Text answer |
| ---- | ---- | ----------- |
| `Insert` | a new member in a list, after a named sibling or at the list's natural place | the new member's text and its separator, nothing else |
| `Remove` | a member out of its list | its bytes and its separator out (comments: SED-23) |
| `Set` | a new content for a slot; for a slot that may be left out, `Set` writes it and `Clear` takes it out | the bytes of that slot replaced |
| `Rename` | a new name for a declaration | the name at its declaration and at every place of this package that resolves to it |

Two things follow from the four and need no verb of their own:

- **A new file** is `Insert` of a `mod name;` line; the answer then also holds the new file (empty, or with the
  members the same batch inserts in it). **Removing** a `mod` line names its file as one to delete.
- **A mark** is `Insert`, `Set` or `Remove` in the attribute list of a declaration.

### What is given

A new member is given in the terms of the model, never as a line of text:

| Member | Given as |
| ------ | -------- |
| signal | name, type |
| instance | name, module (a path), connections, bindings |
| port | name, direction when the grammar wants one, type, default |
| param | name, type, default, `where` condition |
| module, alias | name, visibility, and its own lists |
| generation | `for` with pattern and range, or `if` with its condition; its body list |
| `use` leaf | a path |
| attribute | the attribute (a path), its arguments |
| connection, binding | an expression; a binding also names its param |

An **expression**, a **type** or a **path** is given as MSL text of exactly one expression, type or path (`2.2k`,
`vout`, `pulse { v1: 0.0, v2: 1.0 }`, `Resistor`). It is parsed alone; text that is not exactly one is refused. Its bytes are written as
given: the language does not choose how a number is spelled.

A **name** is given as the name; a reserved word is written raw (`out` becomes `r#out`) by the edit, not by the
application.

**An edit never writes a `use` by itself** (Q3). The module of an instance is written as the path given. A name
the batch writes that is not found in the new text is an error, and the batch is refused (SED-06). An application
that wants `Resistor` in scope puts the `use` in the same batch, as an `Insert` of its own; a batch is judged as a
whole, so the order of the two inside it does not matter.

### Why this is enough

| What a schematic editor does | Edits |
| ---------------------------- | ----- |
| place a part | `Insert` instance (and its nets) |
| delete a part | `Remove` instance |
| change a value | `Set` the binding's value; `Clear` gives the default back |
| draw a wire between two pins | `Set` the two connections to one signal; `Remove` the signal left without use |
| delete a wire | `Insert` a signal; `Set` one connection to it |
| name a net, a part | `Rename` |
| swap a part for another of the same pins | `Set` the module the instance names |
| make a block, give it a pin | `Insert` module; `Insert` port, and one `Insert` connection in each instance of it |
| repeat a part N times | `Insert` generation; `Insert` instance in its body |
| choose a symbol | attribute edits |
| new sheet as a file | `Insert` `mod` |

| What a code editor does | Edits |
| ----------------------- | ----- |
| rename a symbol | `Rename` |
| add the missing import | `Insert` `use` leaf (asked by the tool, never added by an edit) |
| remove an unused import | `Remove` `use` leaf |

---

## Requirements

### What is promised of the text (b)

- **SED-01 Bytes outside stay.** The answer to a batch is, per file, a list of changes `(byte range, new bytes)`,
  not overlapping, in order. WHEN the changes are applied THEN every byte outside the ranges SHALL be the byte it
  was. No range is wider than the change needs: a `Set` covers the slot's bytes; a `Rename` covers each name's
  bytes; an `Insert` has an empty range.
- **SED-02 New text as the formatter writes it.** The text of a new member SHALL be the printer's text of that
  member, at the indentation of the list it enters (the indentation its siblings have; with no sibling, the
  container's plus the formatter's step), with the file's own line ending.
- **SED-03 Separated as its neighbours are.** A new member takes the separation of the list it enters: where the
  two members before its place stand on one line, it is added on that line (`{ r: 1k }` becomes
  `{ r: 1k, tc1: 0.0 }`); where they stand on lines of their own, it gets a line; where a blank line stands between
  them, one stands before it. With fewer than two members, the formatter's separation is used. A list written
  closed on one line (`pub module Top() {}`) is opened only when the member needs lines.
- **SED-04 Natural place.** With no sibling named, a new member goes after the last member of its own kind in the
  list (a signal after the last signal, a `use` after the last `use`), and with none of its kind, where the
  formatter's order of kinds puts it. The order of the members that exist never changes.
- **SED-05 A formatted file stays formatted.** IF a file was unchanged by `piperine fmt` before an edit THEN it
  SHALL be unchanged by `piperine fmt` after it.
- **SED-23 The comments of a removed member.** (Q2) WHEN a member is removed THEN its doc comment and the plain
  comment at the end of its last line go with it; a plain comment on a line of its own stays, above or below. The
  answer lists the comments taken, and the inverse brings them back.
- **SED-06 What was not asked keeps its meaning.** The edit reads the new text again before it answers. Every
  declaration that the batch did not remove SHALL be there, and every name that the batch did not touch SHALL
  resolve to the declaration it resolved to (or to nothing, as before). IF it does not THEN the batch is refused
  and each place that would change is listed. This is the one rule behind three refusals: removing a signal still
  in use, renaming onto a name that would capture another, inserting a name that hides one in use.

  **Every name the batch writes SHALL be found** (Q3): the module of a new instance, a net in a connection, a
  param in a binding, a type, a `use` leaf. IF one is not found in the new text THEN the batch is refused with the
  checker's own diagnostic for a name not found (`E0161`) and its help line, which names the `use` to add when a
  module of that name exists in a package the design can reach. The batch is judged after all its edits, so a `use`
  and the instance that needs it may stand in any order.

  Errors of type are not part of this rule. A batch that connects a `Bit` signal to an `Electrical` port is
  applied, and the diagnostics of the new reading come with the answer: a drawing passes through wrong states, and
  the checker already says them. A name that was not found before the batch, in text the batch does not touch, does
  not stop it either.

### What cannot be edited (c)

- **SED-07 Refused by name.** Each refusal has a code of its own (a new family, numbers given in the tasks), a
  primary span in the source, and a help line that says what to do instead.

  | Refusal | When | Where it points; what it says to do |
  | ------- | ---- | ----------------------------------- |
  | not of this package | the place is in `std` or in a dependency | the declaration; "make an alias or a copy in this package, or open that package" |
  | outside the vocabulary | a list or slot that is not in the tables above | the place; "edit the text" |
  | the reading is old | a file's text is not the text the reading was made from (SED-11) | the file; "read the design again" |
  | the file does not parse | a file the batch touches has a syntax error | the first error; "repair the text first" |
  | not one expression, not one type, not a name | the text given is something else | the offending part of the given text |
  | name taken | the list's scope already declares that name | the other declaration |
  | meaning would change | SED-06 | each use that would change |
  | name not found | SED-06: a name the batch writes resolves to nothing in the new text | where the name would stand, as `E0161` shows it; its help line (the `use` to add) |
  | no such member | a connection past the module's ports, a binding of a param the module does not have, a second binding of one param | the module's declaration |
  | two edits on one place | a batch sets one slot twice, or edits inside something it removes | both |
  | internal | the guard of SED-06 finds text that does not hold what was asked | `P0004`, as the formatter does; nothing is answered |

- **SED-08 Copies are not places.** An edit names what the source wrote. An instance written inside a `for` or an
  `if` is one declaration: `Set` on its binding changes the one line, and so every copy. The same holds for a
  member of a module used in ten places, and for a binding written in an alias. No edit names "the third copy" or
  "this use only", because no text says it.

  For a tool that shows the elaborated design, the reading answers, for a path of the elaborated tree
  (`top.stage[3].R1`): the declaration it comes from, and the chain of what stands between (each generation, each
  instance, each alias, with its span and its package). The tool then knows before it asks whether a change is
  local, shared, or in another package, and says so to the person in its own words.

- **SED-09 An alias is edited where it is written.** `Set` on a binding the instance writes changes the instance.
  `Set` on a param the instance does not write inserts the binding at the instance; the alias is not touched.
  To change the alias, the tool names the alias's binding; when the alias is of another package that is "not of
  this package".

- **SED-10 Text made by a tool.** The language knows no mark for "generated". A file of this package is editable;
  a file of another package is not. A tool that carries files it does not want changed keeps them in a package of
  their own.

### Several edits, undo, and a text that moved (e)

- **SED-11 One reading, one batch.** A batch is an ordered list of edits against one reading. Each edit may name
  places of the reading, and members that an earlier edit of the same batch inserts (by the number of that edit).
  The batch is applied whole or not at all; the first refusal stops it and nothing is answered but the refusals.
  A reading knows the text of each file it was made from; a batch against a reading whose text is not the text
  given is refused ("the reading is old").
- **SED-12 The answer.** A batch answers with: the changes per file (SED-01), files to create and to delete, the
  new reading, the diagnostics of the new reading, the map from each declaration of the old reading to the same
  declaration of the new one (SED-14), and **the inverse**: the changes that give back the old bytes.
- **SED-13 Undo is the inverse.** WHEN the inverse is applied to the text the batch produced THEN the text SHALL
  be, byte for byte, the text before the batch. An inverse given a text that is not the one the batch produced is
  refused ("the reading is old"); it is never applied by guess. The application keeps the inverses as its undo
  stack; a text changed by hand ends the stack, as in any editor.
- **SED-14 A text with errors.** Errors of names and types that the text already has do not stop an edit: a design
  half written is edited like any other. A syntax error stops edits of that file only; the other files of the package are still edited.
  An edit never leaves a file that does not parse.

### Identity across versions (d)

- **SED-15 Through an edit: exact.** The answer of a batch maps every declaration of the old reading to its
  declaration in the new one, or to "removed", and lists the new ones. A `Rename` done through an edit never loses
  anything a tool keeps beside the source.
- **SED-16 By hand: the language pairs two readings.** (Q1) Given two readings of a package, the language gives a
  pairing of their declarations, in three steps, each one only over what the step before left:
  1. **Same path.** `crate::Top::R1` in both, of the same kind: the same declaration. (A member of a generation is
     in the path of its module; two members with one name in two arms are told apart by their order.)
  2. **Everything the same, one candidate.** A declaration that is gone and one that is new are paired only when
     all of it matches: the same kind, the same module named, every connection, every binding, every attribute, the
     same type and default for a signal, a port or a param. Either the name alone differs, in the same module (a
     rename by hand), or the place alone differs, with the same name (a move by hand). And only when exactly one
     gone and exactly one new declaration match so: with two candidates on either side, nothing is paired. Layout
     and plain comments are not compared. Whatever differs in anything else is **not** a pair: the old one is gone
     and the new one is new, placed anew by the application (the user: "só troca se tudo bater certinho, senão faz
     dele e placements novos").
  3. **The rest** is listed: gone, and new.

  The pairing is a function of the two texts alone: the same two texts always give the same pairing.
- **SED-17 What stays the application's.** The key under which it stores positions (the path is the natural one),
  the file it stores them in, what it does with a declaration that is new (place it by itself) or gone (drop its
  position), and whether it asks the person about one the pairing left alone.
- **SED-18 Parts of a declaration.** A port is known by its name within its module; a connection by the name of
  the port it reaches, never by its number, so that a port added in the middle of a module moves no wire of the
  drawing.

### Where it lives (f)

- **SED-19 `piperine-language`.** The edits are a fourth part of the front end beside `msl/`, `pom/` and `types/`.
  It reads the POM and the text and never writes the POM. No other crate holds a rule of how MSL text is changed.
- **SED-20 `piperine-api` and Python.** `Project` gives the reading, takes a batch, writes the files (each file
  whole, by rename, all or none) and gives the answer of SED-12. A project open in a `Session` sees the new text
  at its next run; nothing running is changed. The Python host has the same surface, held to the Rust one by
  `host_surface.tsv`.
- **SED-21 `piperine fmt` does not stand on it.** `fmt` formats text that exists; an edit lays out text that is
  new. They share one thing, the printer's layout of a node, which is already one type. `fmt` is not rebuilt.
- **SED-22 The language server stands on it.** Rename, "add the import" and "remove the import" of `lang-server`
  are these edits, and their answer is already the form an editor takes (changes per file). `lang-server` writes
  no text change of its own for anything in the vocabulary.

---

## A full example

A person opens Volterine on a new project. The text is what stands in `src/lib.msl` after each step; every listing
was checked with `piperine check` (2026-12-29). The side file with positions is Volterine's and is not shown.

**1. The empty sheet.** One batch: `Insert` module `Top`, public, in the items of `lib.msl`.

```
pub module Top() {}
```

**2. A resistor is dropped on the sheet.** Its pins touch nothing yet, so Volterine gives each a net of its own.
One batch: `Insert` signal `n1`, `Insert` signal `n2`, `Insert` instance `R1` of `std::spice::passive::Resistor`
with connections `n1`, `n2` and binding `r: 1k`, and `Insert` `use` leaf `std::spice::passive::Resistor`. Volterine
knows the path from its catalogue of parts and sends the `use` because the reading says `Resistor` is not in scope
here; without it the batch is refused (Q3; step 9). The body needed lines, so the braces were opened.

```
use std::spice::passive::Resistor;

pub module Top() {
    signal n1: Electrical;
    signal n2: Electrical;
    let R1 = Resistor(n1, n2) { r: 1k };
}
```

**3. The capacitor and the source are dropped, the wires drawn, the nets named.** Each drop is a batch like step 2,
with its `use`; a second resistor would need none.
A wire from `R1`'s second pin to `C1`'s first is: `Set` both connections to one signal, `Remove` the other signal.
A pin taken to the ground symbol is `Set` to `gnd`. Naming a net is `Rename`. After all of it:

```
use std::spice::passive::Resistor;

use std::spice::passive::Capacitor;

use std::spice::source::VoltageSource;

pub module Top() {
    signal vin: Electrical;
    signal vout: Electrical;
    let R1 = Resistor(vin, vout) { r: 1k };
    let C1 = Capacitor(vout, gnd) { c: 1n };
    let V1 = VoltageSource(vin, gnd) { dc: 1.0 };
}
```

The members stand in the order they were drawn. The blank lines between the `use` lines are the formatter's rule
for the items of a file (SED-02, SED-05); see the note at the end.

**4. The person opens the code tab and writes two lines by hand,** with a comment above, a comment at the end of
the line, and no space after the comma. Nothing of the language runs; this is typing.

```
use std::spice::passive::Resistor;

use std::spice::passive::Capacitor;

use std::spice::source::VoltageSource;

pub module Top() {
    signal vin: Electrical;
    signal vout: Electrical;
    let R1 = Resistor(vin, vout) { r: 1k };
    let C1 = Capacitor(vout, gnd) { c: 1n };
    let V1 = VoltageSource(vin, gnd) { dc: 1.0 };

    // the probe of the scope: 10 megohm to ground
    let Rprobe = Resistor(vout,gnd) { r: 10M };   // by hand
}
```

**5. Back to the drawing.** Volterine reads the design again and asks for the pairing of the reading it had and
the new one (SED-16). `R1`, `C1`, `V1`, `vin`, `vout` are paired by path and keep their positions. `Rprobe` is
"new": Volterine places it by itself, next to `vout`. The text does not change.

**6. The value of `R1` becomes 2.2k.** One edit: `Set` the value of `R1`'s binding `r` to `2.2k`. The answer is
one change: two bytes, `1k`, replaced by four.

```
    let R1 = Resistor(vin, vout) { r: 2.2k };
```

Every other line is the line of step 4, the hand-written one included, with its comments, its missing space and
its three spaces before `// by hand`.

**7. The wire between `R1` and `vout` is deleted.** `R1`'s second pin needs a net of its own again. One batch:
`Insert` signal `n1`; `Set` `R1`'s connection at port `n` to `n1`. Two changes: one new line after the last
signal, and `vout` replaced by `n1` in one place.

```
use std::spice::passive::Resistor;

use std::spice::passive::Capacitor;

use std::spice::source::VoltageSource;

pub module Top() {
    signal vin: Electrical;
    signal vout: Electrical;
    signal n1: Electrical;
    let R1 = Resistor(vin, n1) { r: 2.2k };
    let C1 = Capacitor(vout, gnd) { c: 1n };
    let V1 = VoltageSource(vin, gnd) { dc: 1.0 };

    // the probe of the scope: 10 megohm to ground
    let Rprobe = Resistor(vout,gnd) { r: 10M };   // by hand
}
```

**8. Undo, once.** Volterine applies the inverse of the batch of step 7. The text is, byte for byte, the text
after step 6: one undo for the two edits.

**9. Four things that are refused, or not.**

- The person selects the net `vout` and presses delete. Volterine asks `Remove` signal `vout`. Refused, "meaning
  would change", pointing at `vout` in the lines of `R1`, `C1` and `Rprobe`. Volterine instead sends the batch a
  schematic means by it: a fresh net for each of the three pins, then the `Remove`.
- The person double-clicks `Resistor` and changes its default `r`. Refused, "not of this package", pointing at
  `std::spice::passive::Resistor`: "make an alias or a copy in this package".
- A tool drops an inductor and forgets the `use`: `Insert` instance `L1` of `Inductor`. Refused, "name not found":
  `E0161`, cannot find `Inductor` in this scope, with the help line `use std::spice::passive::Inductor;`. Nothing is
  written. The same batch with that `use` inserted is applied.
- The person deletes `Rprobe` on the drawing. `Remove` instance `Rprobe` takes its line out. The comment at the
  end of that line goes with the line, and the comment on the line above stays (SED-23).

**Note, found while writing this.** `piperine fmt` puts a blank line between two `use` lines. This draft follows
the formatter, because one layout rule is better than two. If the user prefers `use` lines together, the change
belongs to the formatter (one rule: no blank line between two items of the same one-line kind that the source
wrote together), and the edits follow it with no change of their own.

---

## Proof (g)

Few tests, each over many cases; all of them read text and compare text, none builds a device, so the whole target
runs in seconds.

| # | Property | How |
| - | -------- | --- |
| P1 | **Edit, then read, gives the model asked** (SED-06, SED-12) | For each verb on each list and slot of the tables: the new reading holds exactly the old declarations, minus the removed, plus the inserted, with the asked content, and every untouched name resolves as before |
| P2 | **Bytes outside stay** (SED-01) | The answer is applied by one splice routine; the test compares every byte outside the ranges, on sources full of comments, blank lines, tabs, `\r\n` and one-line bodies |
| P3 | **An edit and its inverse give the same bytes** (SED-13) | For every batch of P1 and P4: apply, apply the inverse, compare the whole text. And the model pairs: `Insert` then `Remove` of the same member, `Set` there and back, `Rename` there and back, each give the first bytes |
| P4 | **Random edits over the corpus** | A fixed-seed generator draws batches (every verb, every list) over every MSL file the repository already holds: `std`, the spec corpus, the Book's listings, the conformance cases, the designs of Volterine's tests. For each batch: either a refusal of SED-07, or P1, P2, P3 hold, the plain comments are each there once and in order, and a file that was formatted is formatted (SED-05) |
| P5 | **The pairing** (SED-15, SED-16) | Through an edit the map is exact for every batch of P4; by hand: a table of two-text cases (rename, move, rename with two candidates, swap of two names) with the pairing expected |
| P6 | **The example of this file** | Steps 1 to 9, text for text |
| P7 | **Each refusal** (SED-07) | One case per row: the code, the span, the help line |

## Edge cases

- WHEN a `Rename` meets a use in a file with a syntax error THEN the batch is refused ("the file does not parse"):
  a rename that reaches only some uses is worse than none.
- WHEN a declaration is `pub` and renamed THEN the edit changes this package only; the answer says that the
  declaration is visible outside, and other packages are the person's to rebuild.
- WHEN the last use of an import is removed THEN the `use` line stays; the application may ask the reading for
  imports without use and send a `Remove`. An edit takes out only what it was asked to.
- WHEN a list's last member is removed THEN the container keeps its lines as they are (`{` and `}` on two lines
  stay on two lines); only `piperine fmt` closes them.
- WHEN an inserted member has a doc comment THEN it is given as a field of the member and written as `///` lines.
- WHEN the text has a byte order mark, tabs or `\r\n` THEN new lines use the file's line ending and the
  indentation bytes of the siblings.
- WHEN a name is used through a glob (`use a::*`) or through `r#` THEN `Rename` follows the resolution, never the
  spelling.
- WHEN two tools edit one package at once THEN the second batch meets "the reading is old" and reads again.

## Dependencies

| On | Why |
| -- | --- |
| nothing, for the edits themselves | The spans, the comments, the printer and the resolution are on `main` |
| the help line of `E0161` (the `use` to add) | Finding 1 of the polish survey of v0.5.0. If the base does not have it, task T6 adds it to the checker, for every reader, not for edits alone |
| `design-attributes` | Only for attribute edits to mean anything; until it lands, an attribute outside Appendix A.1 is `E0904` in the new reading, as it is when typed by hand |
| `lang-server` | Stands on this (SED-22), comes after |
| Volterine | Uses SED-12, SED-16 and the elaborated-path answer of SED-08; its `design.json` then holds positions only |

## Success Criteria

- [ ] Volterine can drop its generator of whole files: every change of a drawing is a batch, and the file is never written whole.
- [ ] A file a person formatted, commented and ordered comes back from any number of drawing edits with every byte of theirs in place.
- [ ] P1 to P7 pass and run together in under ten seconds.
- [ ] No rule of how MSL text is written lives outside `piperine-language`.

---

## The user's answers (2026-12-29)

| Q | Asked | Answer, in the user's words | Where it is now |
| - | ----- | --------------------------- | --------------- |
| Q1 | After a change typed by hand, who finds which declaration is which? (a) the path only; (b) the language pairs two readings; (c) an id written in the source | (b): "Aceito sua recomendação, só troca se tudo bater certinho, senão faz dele e placements novos" | SED-16: a pair only when everything matches and there is one candidate; otherwise gone and new |
| Q2 | What happens to the comments beside a removed member? (a) all stay; (b) all anchored go; (c) the doc comment and the end-of-line comment go, comments on their own lines stay | (c): "Ok!" | SED-23 |
| Q3 | An instance names a module that is not in scope: (a) a new `use` line; (b) joined into a group; (c) the full path | None of the three: "Módulo não encontrado é erro!" | SED-06, SED-07 "name not found", the example's steps 2 and 9 |

**The reading of Q3 is the coordinator's, not the user's words:** an edit never writes a `use` by itself; a name the
batch writes that is not found refuses the batch with the ordinary not-found error and its help line; an
application that wants the module inserts the `use` in the same batch, and the batch is judged as a whole. The
coordinator tells the user so. If the user meant otherwise, SED-06's second paragraph and one row of SED-07 change,
and nothing else.
