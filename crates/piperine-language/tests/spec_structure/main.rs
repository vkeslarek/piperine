//! The structural guards over the specification and the Book's source: the pages of `docs/spec/` and `mkdocs.yml`, the error-code tables against the sources that raise them, and the MSL Book's source in `docs/book/`. Each former target is a module of this one.


mod book;
mod codes;
mod complete_examples;
mod compatibility;
mod compatibility_programs;
mod exceptions;
mod history;
mod new_codes;
mod structure;
mod text_decisions;
