# Source Edits Design

Short, and before the user's answers: the shape, the reuse, and the risks. No tasks yet. Names are proposals.

## Shape

```
application ── EditBatch (places of one reading + what is asked) ──┐
                                                                    ▼
        Design (reading A) + file texts ──► SourceEditor ──► per edit: TextChange(s)
                                                                    │ splice
                                                                    ▼
                                                 new texts ──► Design (reading B)
                                                                    │ guard (SED-06)
                                                                    ▼
                    EditAnswer { changes, inverse, reading B, diagnostics, pairing A→B }   or   Vec<EditRefusal>
```

The POM is read twice and written never. Reading B is an ordinary `Design::builder()` build over `MemorySources`
holding the new texts.

## Where

`crates/piperine-language/src/edit/`, a fourth part beside `msl/`, `pom/`, `types/`. It depends on `msl` (spans,
comments, printer, parser) and `pom` (reflection, resolution). Nothing depends on it inside the crate.

| Type | One purpose |
| ---- | ----------- |
| `EditBatch`, `Edit` (`Insert`, `Remove`, `Set`, `Clear`, `Rename`) | What is asked; plain data, serializable, so the Python host passes it through |
| `Place` (`List`, `Slot`), `NewMember` | The tables of the spec as data: which reflection handle, which list of it |
| `ListLayout` | Reads how a list is written in the text: delimiters, separator, one line or many, indentation, blank lines between the last two members (SED-03, SED-04) |
| `MemberText` | The printer's text of one new member (`SyntaxPrinter` on a node built for it), re-indented |
| `TextChange`, `FileChanges` | `(range, bytes)`; the one splice routine; the inverse is computed here, from the bytes replaced |
| `SourceEditor` | Runs a batch: each edit to changes, checks for overlap, splices, reads again, guards |
| `EditGuard` | SED-06: compares reading A and reading B through the pairing; refuses with the places |
| `ReadingPairing` | SED-15 and SED-16: by edit (exact, from the changes' ranges), and of any two readings (path, then content) |
| `EditRefusal` | The rows of SED-07 as diagnostics of a new family |
| `AuthoredOrigin` | SED-08: for an elaborated path, the declaration and the chain between |

`piperine-api`: `Project::edit(batch) -> EditAnswer` writes the files and holds nothing else. Python: the same call,
one row per item in `host_surface.tsv`.

## Reuse, and what is new

| Need | Exists | New |
| ---- | ------ | --- |
| Where a declaration, expression, type, path is in the text | `span` on every POM node | The span of a list's delimiters and of each separator: read by `ListLayout` from the tokens between two known spans, not stored in the POM |
| Text of a new node | `SyntaxPrinter`, `SyntaxShape` | Building the syntax node of a `NewMember` |
| Which comments belong to a member | `Comments::attach`, `Anchor` | Only the choice of Q2 |
| Every use of a declaration | resolution links of the POM | A reverse walk (uses of a declaration) if reflection has none for a kind |
| "Parses to what was meant" check | the formatter's guard (`P0004`) | The same idea over the model, not the tree: `EditGuard` |
| Shortest path that resolves at a place | scopes of the resolver | A query "what name reaches this declaration from here" |
| Raw names | the lexer's word table (`SourceWord`) | none |

## How each verb finds its bytes

- `Set`: the slot's node span. A slot left out (`Clear`, or `Set` on a missing default) is the member of a small
  list (`= value`, `{ … }`) and goes through `ListLayout` like an `Insert`.
- `Insert`: `ListLayout` gives the byte after the sibling (after its end-of-line comment, if any) and the
  separation; `MemberText` gives the text. An instance with no `{}` that gets its first binding gets ` { r: 1k }`
  before its `;`.
- `Remove`: from the start of the member's first line (or of its doc comment) to the end of its last line when it
  stands on lines of its own; else the member and one separator. Comments per Q2.
- `Rename`: the name's span at the declaration and at each path segment that resolves to it; a segment written
  `r#x` or reached through a glob is found by the link, not by the spelling.

## The guard is the specification of correctness

Reading B is built anyway (the answer returns it), so the guard costs a comparison, not a second parse. It checks
three things: the asked members are there with the asked content (their printed text equals the text given); the
pairing by edit covers every declaration of A that was not removed; every path of A outside the changed ranges
resolves in B to the pair of what it resolved to in A. A failure with a cause the request explains (a signal still
in use) is a refusal of SED-07; a failure without one is `P0004`, a bug that fails loud.

## Costs

A batch reads the package again. The front end reads the user's large designs in milliseconds to tens of
milliseconds (the `front-end-scaling` work); `std` is read once and shared. If a drag that sends a batch per frame
is ever too slow, the answer is to send the batch at the end of the drag, which is the application's; an
incremental reading is not part of this feature.

## Risks

| Risk | Answer |
| ---- | ------ |
| Reflection does not reach a span the edit needs (a separator, a brace) | `ListLayout` reads tokens between two spans it has; nothing is added to the POM for layout |
| The elaborated-path answer (SED-08) needs origins the IR does not carry up to the POM declaration | The IR has `IrOrigin` on its nodes; the first task measures what it holds. If it is short, the answer is built by walking the POM along the path (module, instance name, generation), which needs no IR |
| The pairing by content (SED-16) pairs wrongly | It pairs only on one candidate and equal text; P5 holds the table of traps |
| Attribute edits land before `design-attributes` | They are syntactic and proven as such; meaning arrives with that feature |
| The formatter's blank line between `use` lines makes edited files look odd | Noted in the spec; a formatter change, one rule, outside this feature unless the user asks |

## Order (for the tasks, after the answers)

1. `TextChange`, splice, inverse, `ListLayout`, with P2 and P3 on hand-made changes.
2. `Set` and `Insert`/`Remove` in a module's body, the guard, P1; the example's steps 1 to 8.
3. The other lists; `Rename`; the refusals (P7).
4. The pairing (P5); the elaborated-path answer.
5. The random run over the corpus (P4).
6. `piperine-api`, Python, the POM guide (`docs/pom/`), a Book section.

Implementation by Sonnet, verification by Opus, Book text by Fable, as the project's rule says.
