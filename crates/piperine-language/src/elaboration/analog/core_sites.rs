//! The core primitives whose read in an `analog` block is a site (§14): one call, one site, one per copy of an unrolled
//! loop (§11 rule 12), or for a `ddt` and a `last_accepted` one per branch of the body. This is the one classification the loop rule and the frame's site tables read: a loop that holds
//! one of these has a constant trip count and is unrolled (`unroll.rs`), and each copy forgets the sites the copy before
//! made (`CarrierFrame::forget_sites_of`), so the list that unrolls a loop and the list a copy renews cannot drift apart.

use crate::pom::LanguageItem;

/// A core primitive whose read in an `analog` block is a site.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CoreSite {
    /// A `ddt` (§14.5): a derivative site with its own state.
    Derivative,
    /// A `noise` (§14.8): a noise source; correlation is instance identity (§14.8.2).
    Noise,
    /// A `limit` (§14.7.5a): a limiting site with its own last value.
    Limit,
    /// A `delay` (§22.2.1): a delay line whose delay folds at elaboration.
    Delay,
    /// A `convolve` (§14.14): a convolution with its own history.
    Convolution,
    /// A `last_accepted` (§14.15): the value of its input at the last accepted solution.
    LastAccepted,
}

impl CoreSite {
    /// Every site.
    pub(in crate::elaboration) const ALL: [CoreSite; 6] = [CoreSite::Delay, CoreSite::Convolution, CoreSite::LastAccepted, CoreSite::Limit, CoreSite::Derivative, CoreSite::Noise];

    /// The site a call to the core item `callee` (`Types::core_item`) makes; `None` for a callee that makes none.
    pub(crate) fn of(callee: Option<LanguageItem>) -> Option<CoreSite> {
        let item = callee?;
        CoreSite::ALL.into_iter().find(|site| site.item() == item)
    }

    /// Whether a loop that holds the site needs a copy of it per iteration: a `ddt` and a `last_accepted` read the history of
    /// their carrier and place nothing (§14 rule 3a), so they are read in a loop as a probe is; every other site has inputs of its
    /// own, which each iteration gives.
    pub(crate) fn is_per_iteration(self) -> bool {
        !matches!(self, CoreSite::Derivative | CoreSite::LastAccepted)
    }

    /// The core primitive of `std/core.msl` that makes the site.
    fn item(self) -> LanguageItem {
        match self {
            CoreSite::Derivative => LanguageItem::Ddt,
            CoreSite::Noise => LanguageItem::Noise,
            CoreSite::Limit => LanguageItem::Limit,
            CoreSite::Delay => LanguageItem::Delay,
            CoreSite::Convolution => LanguageItem::Convolve,
            CoreSite::LastAccepted => LanguageItem::LastAccepted,
        }
    }
}
