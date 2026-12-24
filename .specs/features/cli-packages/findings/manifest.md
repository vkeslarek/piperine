# Lane manifest (T9 to T11)

`cargo test -p piperine-project --test project -- manifest_edit tree` ran; the rest of the crate, the guards and clippy did not.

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
   (the new entry is `dependencies.<name> = { .. }`) and `dependencies = { .. }` (the new entry goes inside the braces),
   dotted keys inside it included: `remove a` drops every `a.*` entry. `add` of a name present stays refused (CLP-01
   AC 3), so it never rewrites the dotted keys of one dependency into one entry.
5. A new `[dependencies]` table goes at the end of the file, after any trailing comment, with one blank line before it.
6. An entry added to a body goes right after the last entry's line, before any comment that follows it; in an empty body
   it goes right after the header. It takes the newline of the line above it.
7. `write` and `restore` write a file beside the manifest and rename it over: a failure half way leaves the old one
   whole. A linked manifest stays a link and the mode is kept. A manifest made read-only is refused as a direct write
   would refuse it.
8. `add` and `remove` keep a new text only when `ProjectManifest::parse` accepts it.
