//! `GivenPart`: one leaf of a composite param the host gave. A part given is that part alone (§23.1 rule 6): the rest of
//! the param keeps following the default it holds, and the part stays when what the default reads moves.

use piperine_plan::CompositeLeaf;

use crate::composite::CellShape;
use crate::leaf_encoding::LeafEncoding;

/// One leaf the host gave, as the param's pin holds it.
#[derive(Debug, Clone, PartialEq)]
pub struct GivenPart {
    /// The leaf, as the layout names it (`num[2]`, `p.x`, `0`).
    pub leaf: String,
    /// Where its bytes are in the param's.
    pub offset: usize,
    /// The bytes given.
    pub bytes: Vec<u8>,
}

impl GivenPart {
    /// Puts `newer` after `parts`, each in place of an earlier one of its leaf.
    pub(crate) fn merge(parts: &mut Vec<GivenPart>, newer: &[GivenPart]) {
        parts.retain(|held| !newer.iter().any(|part| part.leaf == held.leaf));
        parts.extend_from_slice(newer);
    }

    /// Writes `parts` over `value`, the value the default gives, a variant's tag before what the variant holds. A part of a
    /// variant the value does not hold is left out: it stands again when the value holds that variant. `leaves` and `shape`
    /// are those of the param.
    pub(crate) fn keep(parts: &[GivenPart], value: &mut [u8], leaves: &[CompositeLeaf], shape: Option<&CellShape>) {
        let mut ordered: Vec<&GivenPart> = parts.iter().collect();
        ordered.sort_by_key(|part| part.depth());
        for part in ordered {
            if !part.held_by(value, leaves, shape) {
                continue;
            }
            if let Some(held) = value.get_mut(part.offset..part.offset + part.bytes.len()) {
                held.copy_from_slice(&part.bytes);
            }
        }
    }

    /// How many names deep the leaf lies: a variant's tag is nearer the top than the fields of the variant.
    fn depth(&self) -> usize {
        self.leaf.matches(['.', '[']).count() + usize::from(!self.leaf.is_empty())
    }

    /// Whether `value` holds every variant the leaf lies in.
    fn held_by(&self, value: &[u8], leaves: &[CompositeLeaf], shape: Option<&CellShape>) -> bool {
        let Some(shape) = shape else { return true };
        leaves.iter().all(|tag| {
            let Some(variants) = shape.tag_variants(&tag.name) else { return true };
            // the tag of an enum with a `Repr` is the leaf `tag` under it; of one without, the leaf of the enum itself
            let under_repr = if tag.name == "tag" { Some("") } else { tag.name.strip_suffix(".tag") };
            let within = variants.iter().find(|(_, variant)| [Some(tag.name.as_str()), under_repr].into_iter().flatten().any(|of| self.lies_in(of, variant)));
            let Some((discriminant, _)) = within else { return true };
            let held = value.get(tag.offset as usize..).unwrap_or_default();
            let wanted = discriminant.to_le_bytes();
            let width = LeafEncoding { leaf: tag, value_type: None }.width().min(wanted.len()).min(held.len());
            held[..width] == wanted[..width]
        })
    }

    /// Whether the leaf is a field of the variant `variant` of the enum at `of`.
    fn lies_in(&self, of: &str, variant: &str) -> bool {
        let prefix = if of.is_empty() { variant.to_string() } else { format!("{of}.{variant}") };
        self.leaf.strip_prefix(&prefix).is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', '[']))
    }
}
