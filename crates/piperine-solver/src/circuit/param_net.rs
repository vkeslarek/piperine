//! Which params of a shape lie in the instance's param net (ABI §5), by the properties its tables give, never by a name
//! or a device: all of them but those that need a net of their own, because something hears a change of the pin, the
//! pin is a flag of a net or an array, or a table names it where the solver reads a pin from the store.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use piperine_abi::raw::RawShape;
use piperine_abi::shape::specification::{Aspect, LeastDelay, LinkageKind, ToleranceSource, Write};
use piperine_abi::shape::view::ShapeView;
use piperine_digital_solver::param_block::BlockShape;

/// The param net of each shape bind has met, made once for the shape.
#[derive(Default)]
pub(crate) struct ParamNets {
    made: HashMap<usize, Arc<BlockShape>>,
}

impl ParamNets {
    /// The param net of `shape`; it has no field when every param needs a net of its own.
    pub(crate) fn of(&mut self, shape: &RawShape<'_>) -> Result<Arc<BlockShape>, String> {
        let key = std::ptr::from_ref(shape) as usize;
        if let Some(block) = self.made.get(&key) {
            return Ok(Arc::clone(block));
        }
        let view = ShapeView::of(shape).map_err(|refused| refused.to_string())?;
        let own = Self::pins_with_a_net_of_their_own(&view);
        let held = view
            .discrete_pins()
            .filter(|(index, pin)| {
                pin.linkage.kind() == LinkageKind::Parameter && pin.flags == 0 && pin.element_count.unwrap_or(0) == 0 && !own.contains(&index.position())
            })
            .map(|(index, pin)| (pin.name, index.position(), pin.layout.size, pin.layout.align));
        let block = Arc::new(BlockShape::of(held));
        self.made.insert(key, Arc::clone(&block));
        Ok(block)
    }

    /// The rows of the discrete pin table that something hears a change of, writes, or reads from the store by itself.
    fn pins_with_a_net_of_their_own(view: &ShapeView<'_>) -> HashSet<u32> {
        let mut own = HashSet::new();
        let reads = view.functions().flat_map(|(_, function)| &function.reads).chain(view.reactions().flat_map(|(_, reaction)| &reaction.reads));
        for typed in reads {
            if matches!(typed.read.aspect(), Aspect::DiscretePinPrevious | Aspect::DiscretePinChanged) {
                own.insert(typed.read.index());
            }
        }
        let written: Vec<Write> = view.functions().flat_map(|(_, function)| &function.writes).map(|typed| typed.write).collect();
        let sites: Vec<_> = view.reactions().flat_map(|(_, reaction)| &reaction.commit_sites).collect();
        for (index, _) in view.discrete_pins() {
            let pin = Write::discrete_pin_value(index);
            if written.contains(&pin) || sites.iter().any(|site| site.target == pin) {
                own.insert(index.position());
            }
        }
        for site in sites {
            if let LeastDelay::Pin(pin) = site.minimum_delay {
                own.insert(pin.position());
            }
        }
        let terms = view.terms().flat_map(|(_, term)| [term.state_tolerance, term.maximum_delay, term.compaction_relative_tolerance, term.compaction_absolute_tolerance]);
        let crossings = view.crossings().flat_map(|(_, crossing)| [crossing.time_tolerance, crossing.value_tolerance]);
        for source in terms.chain(crossings) {
            if let ToleranceSource::Pin(pin) = source {
                own.insert(pin.position());
            }
        }
        own
    }
}
