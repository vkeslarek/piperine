//! The type checker over generics: generic items and their bounds, generic modules, generation, templates as values, and traits with their `impl`s. Each former target is a module of this one.


mod generation;
mod generic_modules;
mod coherence;
mod generics;
mod lookup;
mod templates;
mod traits;
