//! The IR names of the functions of an `impl`: the one place that spells them, so the front end and a test that builds IR by
//! hand write the same name for the same item.

/// The name of a function an `impl` gives its type.
pub struct FunctionName;

impl FunctionName {
    /// The name of `item` of an `impl` for `owner`, the path of the type with its generic arguments (`a::S`, `W<T>`, `a::Pair<b::S>`), so
    /// two types of one name in two modules are two owners: `owner.item` for an inherent `impl`, and for an `impl` of a trait the path of
    /// the trait between the two, `owner.path::Trait.item`, so two traits that give one type an item of one name give two
    /// functions, and so do two traits of one name in two modules. `trait_arguments` is the written arguments of the trait,
    /// empty or `::<..>`, which tell two `impl`s of one trait apart.
    pub fn of(owner: &str, trait_path: Option<&str>, item: &str, trait_arguments: &str) -> String {
        match trait_path {
            Some(path) => format!("{owner}.{path}.{item}{trait_arguments}"),
            None => format!("{owner}.{item}{trait_arguments}"),
        }
    }
}
