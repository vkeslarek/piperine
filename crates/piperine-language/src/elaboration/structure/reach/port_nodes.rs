//! What a node port of a placed child is in the body that reads it (§8.2.8): the node its placement connects.
//!
//! A placement joins a port to a node of its placer, so the port and the node are one net, and one net is one node of the body, whichever
//! name reads it: `ddx(c.analog.x, v(s))` follows the reads of `v(a)` the child writes when `a` is the port `s` is connected to
//! (§14.2.3). The argument of the placement is lowered in the frame that places the child, as the child's own connection is
//! (`children.rs`), so a node chosen by a param, an element of an array, a field of a bundle and a port of the placer each give the node
//! they name, through any number of placements. A signal of the child is no node of its placer: it has a slot (`fields.rs`).

use piperine_ir::Terminal;

use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::structure::StructureLowering;
use crate::pom::{BodyExpressionId, BodyExpressionKind, DeclarationId, DeclarationKind};

impl StructureLowering<'_, '_, '_> {
    /// The terminals of the body the placement of the reach frame `frame` connects to its node port `port`: one, or one for each element of
    /// an array. `None` for an item that is no port of a reach frame, for a port the placement leaves out, and for one that is connected
    /// to itself through other placements: the child's own node stands for each. `Some(None)` after a diagnostic.
    pub(super) fn connected_terminals(&mut self, frame: usize, port: DeclarationId) -> Option<Option<Vec<Terminal>>> {
        let argument = self.connected_argument(frame, port)?;
        let parent = self.state.structure.frames[frame].parent?;
        if !self.state.structure.frames[frame].connecting.insert(port) {
            return None;
        }
        let mut within = self.connection_scope(frame, parent);
        let entry = self.enter_frame(&mut within, parent);
        // the names the patterns of the arms around the placement bind are constants of it (`choices.rs`)
        let bindings = self.frame_bindings(parent).overlaid(&within.values.unrolled);
        let names = self.reduced_choices(self.state.structure.frames[parent].module, &bindings).names;
        within.values.unrolled = within.values.unrolled.overlaid(&names);
        let terminals = match self.state.design.leaf_owner(port) {
            Some(bundle) => self.bundle_leaf_terminals(&within, (bundle, port), argument),
            None if self.state.types.node_array(port).is_some() => self.array_port_terminals(&within, argument),
            None => self.analog().lower_terminal(&within, argument).map(|terminal| vec![terminal]),
        };
        self.leave_frame(&mut within, entry);
        self.state.structure.frames[frame].connecting.remove(&port);
        Some(terminals)
    }

    /// The argument the placement of the reach frame `frame` gives its port `port`, or the bundle port `port` is a field of.
    fn connected_argument(&self, frame: usize, port: DeclarationId) -> Option<BodyExpressionId> {
        let design = self.state.design;
        let held = &self.state.structure.frames[frame];
        let call = held.connection?;
        let written = design.leaf_owner(port).unwrap_or(port);
        let mut ports = design.declaration_data(held.module).children.iter().filter(|child| matches!(design.declaration_data(**child).kind, DeclarationKind::Port(_)));
        let slot = ports.position(|child| *child == written)?;
        let BodyExpressionKind::Call { arguments, .. } = &design.expression_node(call).kind else { return None };
        self.placement_slots(call, arguments).get(slot).copied().flatten()
    }

    /// The scope the arguments of the placement of the reach frame `frame` are read in, over the names of its placer `parent` in the
    /// iteration of the placement: it stands in the frame being lowered, to be entered from there.
    fn connection_scope(&self, frame: usize, parent: usize) -> ElaboratorScope {
        let mut within = ElaboratorScope::new(self.state.design.declaration_data(self.state.structure.frames[parent].module).file);
        within.values.frame = self.state.structure.generated.frame;
        within.values.keys = self.frame_bindings(parent);
        within.values.unrolled = self.state.structure.frames[frame].unrolled.clone();
        within.digital.ordinals = self.state.structure.frames[frame].ordinals.clone();
        within
    }
}
