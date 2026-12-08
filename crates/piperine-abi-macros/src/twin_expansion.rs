//! Test support and tests for the expansion of the six twins (`tests/twins/*.rs`): each twin's source is read from its
//! file, its `#[shape_tables]` struct and `#[device_code]` impl are expanded by the expanders themselves, and the
//! result is held to a golden file in `tests/expansion` and to the audit. The expanders are reachable only inside
//! this crate (a proc-macro crate exports no function), so these tests are inline, and read the twins as text.

use std::path::PathBuf;

use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::{Attribute, Item, Meta};

use crate::device_code::DeviceCodeExpansion;
use crate::expansion_golden::{ExpansionAudit, ExpansionGolden};
use crate::shape_tables::ShapeTablesExpansion;

/// One twin's source file: which attribute items it holds, what they were written as and what they expand to.
struct TwinSource {
    /// The twin's file name in `tests/twins`, without the extension.
    file: &'static str,
}

impl TwinSource {
    /// The six twins, in the order of the tasks that wrote them.
    const ALL: [TwinSource; 6] = [
        TwinSource { file: "resistor" },
        TwinSource { file: "capacitor" },
        TwinSource { file: "diode" },
        TwinSource { file: "flip_flop" },
        TwinSource { file: "comparator" },
        TwinSource { file: "converter" },
    ];

    /// The names of the structs the file declares: the author's types.
    fn authored_types(&self) -> Vec<String> {
        self.file_items().iter().filter_map(|item| match item { Item::Struct(declared) => Some(declared.ident.to_string()), _ => None }).collect()
    }

    /// The structs of the file that carry no entry attribute: the device types, which an expansion leaves as written and
    /// which its golden holds so that each impl is beside its type.
    fn plain_structs(&self) -> Vec<Item> {
        self.file_items().into_iter().filter(|item| matches!(item, Item::Struct(_)) && Self::entry_attribute(item).is_none()).collect()
    }

    /// Every item of the file.
    fn file_items(&self) -> Vec<Item> {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/twins").join(format!("{}.rs", self.file));
        let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{} is unreadable: {error}", path.display()));
        let file: syn::File = syn::parse_str(&text).unwrap_or_else(|error| panic!("{} is not Rust: {error}", path.display()));
        file.items
    }

    /// The items of the file that carry `#[shape_tables]` or `#[device_code]`, as written (their attribute included).
    fn items(&self) -> Vec<Item> {
        self.file_items().into_iter().filter(|item| Self::entry_attribute(item).is_some()).collect()
    }

    /// The attributes of an item.
    fn attributes(item: &Item) -> &[Attribute] {
        match item {
            Item::Struct(declared) => &declared.attrs,
            Item::Impl(implementation) => &implementation.attrs,
            _ => &[],
        }
    }

    /// The position in the item's attributes of `#[shape_tables]` or `#[device_code]`.
    fn entry_attribute(item: &Item) -> Option<usize> {
        Self::attributes(item).iter().position(|attribute| attribute.path().is_ident("shape_tables") || attribute.path().is_ident("device_code"))
    }

    /// What the item was written as: all the items of the file that carry an entry attribute, the attribute still on them.
    fn author(&self) -> TokenStream {
        let (structs, items) = (self.plain_structs(), self.items());
        quote!(#(#structs)* #(#items)*)
    }

    /// The expansion of every item of the file that carries an entry attribute: the author's item without its entry attribute,
    /// and what the expander adds, after the device types the file declares.
    fn expansion(&self) -> TokenStream {
        let structs = self.plain_structs();
        let expanded: Vec<TokenStream> = self.items().into_iter().map(Self::expanded).collect();
        quote!(#(#structs)* #(#expanded)*)
    }

    /// The expansion of one item: the entry attribute is taken off, its arguments and the item are given to its expander.
    fn expanded(mut item: Item) -> TokenStream {
        let position = Self::entry_attribute(&item).expect("an item with an entry attribute");
        let attribute = match &mut item {
            Item::Struct(declared) => declared.attrs.remove(position),
            Item::Impl(implementation) => implementation.attrs.remove(position),
            _ => unreachable!("only a struct or an impl carries an entry attribute"),
        };
        let arguments = match &attribute.meta {
            Meta::List(list) => list.tokens.clone(),
            _ => TokenStream::new(),
        };
        if attribute.path().is_ident("shape_tables") {
            ShapeTablesExpansion::expand_or_refuse(arguments, item.into_token_stream())
        } else {
            DeviceCodeExpansion::expand_or_refuse(arguments, item.into_token_stream())
        }
    }

    /// The name of the golden file of the twin.
    fn golden(&self) -> String {
        format!("twin_{}", self.file)
    }
}

#[test]
fn every_twin_expands_to_its_golden_file() {
    for twin in TwinSource::ALL {
        let expansion = twin.expansion();
        assert_eq!(ExpansionGolden::of_the_crate().compare(&twin.golden(), &expansion), Ok(()), "the twin {}", twin.file);
    }
}

#[test]
fn an_expansion_holds_only_inherent_items_of_the_authors_type() {
    for twin in TwinSource::ALL {
        let expansion = twin.expansion();
        let audit = ExpansionAudit::of(&twin.author()).expect("the twin's items are Rust");
        assert_eq!(audit.violations(&expansion), Ok(Vec::new()), "the twin {}", twin.file);
        let authored = twin.authored_types();
        let file: syn::File = syn::parse2(expansion).expect("the expansion is Rust");
        for item in &file.items {
            match item {
                Item::Struct(declared) => assert!(authored.contains(&declared.ident.to_string()), "{}: `{}` is the author's struct", twin.file, declared.ident),
                Item::Impl(implementation) => {
                    let target = implementation.self_ty.to_token_stream().to_string();
                    assert!(implementation.trait_.is_none(), "{}: an inherent impl", twin.file);
                    assert!(authored.contains(&target), "{}: the impl is of the author's type, not `{target}`", twin.file);
                }
                other => panic!("{}: only the author's structs and impls, found {}", twin.file, other.to_token_stream()),
            }
        }
    }
}
