# Lane manifest (T9 to T11)

Written without cargo: nothing here was compiled or run. `rustfmt --emit stdout` parses the four files.

## PARA REVISÃO

1. **`ManifestEdit` splices the text; it does not print a `toml_edit::DocumentMut` (design §1, T9).** `toml_edit`
   0.25.21 writes its own `\n` after every line (`encode.rs`, `visit_table`), so a CRLF line comes back as LF and a file
   without a final newline gains one: CLP-01 AC 7 would fail. `toml_edit::Document` (the spanned reader) locates the
   keys and values, and the edit is a splice of the original bytes. The signatures of the design are unchanged; only the
   private field `document` became `text`. `toml_edit` is still named by `manifest_edit.rs` alone (P1 holds).
2. `open` refuses a manifest the reader refuses (`E0171`), not only one that is not TOML: an edit works on a valid
   manifest, and the resolution would refuse it anyway. So `remove` cannot take out a faulty entry.
3. `add` validates the new text with `ProjectManifest::parse` before it keeps it: a name or a source the reader refuses
   is `Package([E0171])` and changes nothing.
4. All the forms the reader accepts are edited: a `[dependencies]` header, `[dependencies.<name>]` tables, dotted keys
   (the new entry is `dependencies.<name> = { .. }`) and `dependencies = { .. }` (the new entry goes inside the braces).
5. A new `[dependencies]` table goes at the end of the file, after any trailing comment, with one blank line before it.
6. An entry added to a body goes right after the last entry's line, before any comment that follows it; in an empty body
   it goes right after the header. It takes the newline of the line above it.
7. `unplaced` (`P0001`) answers a span `toml_edit` does not give. No form known to the lane reaches it, so it has no
   test and no `GAPS.md` row.

## Not covered

- Comment lines inside a multi-line `dependencies = { .. }` inline table are not treated as "directly above" an entry:
  the removal there runs from one key to the next and takes what is between them.
