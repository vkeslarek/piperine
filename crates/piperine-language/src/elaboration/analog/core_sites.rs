//! The core primitives whose call is a site of the solver (§14). This is the one classification of them: the loop rule, the
//! frame's site tables, the hoisting of a value bound by a `let`, the explicit nodes and the reads of a child's `analog` `let`
//! each ask it a question of their own, so no list of items is written beside it.

use crate::pom::LanguageItem;

/// A core primitive whose call is a site.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CoreSite {
    /// A `ddt` (§14.5): a derivative site with its own state.
    Derivative,
    /// A `noise` (§14.8): a noise source; correlation is instance identity (§14.8.2).
    Noise,
    /// An `ac_stim` (§14.9): a small-signal stimulus.
    Stimulus,
    /// A `limit` (§14.7.5a): a limiting site with its own last value.
    Limit,
    /// A `delay` or a `delay_within` (§22.2.1): a delay line.
    Delay,
    /// A `convolve` (§14.14): a convolution with its own history.
    Convolution,
    /// A `last_accepted` (§14.15): the value of its input at the last accepted solution.
    LastAccepted,
    /// A `bound_step` (§14.10): a cap on the step.
    BoundStep,
}

impl CoreSite {
    /// The sites a frame keeps a table of by call, or makes afresh ([`Self::has_a_copy_per_iteration`]).
    pub(in crate::elaboration) const ALL: [CoreSite; 8] = [CoreSite::Delay, CoreSite::Convolution, CoreSite::LastAccepted, CoreSite::Limit, CoreSite::Derivative, CoreSite::Noise, CoreSite::Stimulus, CoreSite::BoundStep];

    /// The site a call to the core item `callee` (`Types::core_item`) makes; `None` for a callee that makes none.
    pub(crate) fn of(callee: Option<LanguageItem>) -> Option<CoreSite> {
        match callee? {
            LanguageItem::Ddt => Some(CoreSite::Derivative),
            LanguageItem::Noise => Some(CoreSite::Noise),
            LanguageItem::AcStim => Some(CoreSite::Stimulus),
            LanguageItem::Limit => Some(CoreSite::Limit),
            LanguageItem::Delay | LanguageItem::DelayWithin => Some(CoreSite::Delay),
            LanguageItem::Convolve => Some(CoreSite::Convolution),
            LanguageItem::LastAccepted => Some(CoreSite::LastAccepted),
            LanguageItem::BoundStep => Some(CoreSite::BoundStep),
            _ => None,
        }
    }

    /// Whether a loop around the call has a constant trip count, is unrolled (`unroll.rs`), and each copy has a site of its
    /// own (§11 rule 12): the list that unrolls a loop and the list a copy renews are one.
    pub(in crate::elaboration) fn has_a_copy_per_iteration(self) -> bool {
        !matches!(self, CoreSite::Stimulus | CoreSite::BoundStep)
    }

    /// Whether the block hoists the call (`site_shadow.rs`). A `ddt` and a `last_accepted` read a state of their branch where
    /// they stand.
    pub(in crate::elaboration) fn is_hoisted(self) -> bool {
        matches!(self, CoreSite::Limit | CoreSite::Delay | CoreSite::Convolution | CoreSite::Stimulus | CoreSite::Noise)
    }

    /// Whether the call has one place in the block, so that a value that holds it is no expression to be read somewhere else.
    pub(in crate::elaboration) fn has_one_place(self) -> bool {
        matches!(self, CoreSite::Limit | CoreSite::Noise | CoreSite::Stimulus | CoreSite::BoundStep)
    }

    /// Whether the call is a source of the instance: a reader that computed it would place it a second time.
    pub(in crate::elaboration) fn is_source(self) -> bool {
        matches!(self, CoreSite::Noise | CoreSite::Stimulus)
    }
}
