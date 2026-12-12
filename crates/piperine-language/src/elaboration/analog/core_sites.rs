//! The core modules whose placement in an `analog` block is a site (§14): one call, one site, one per copy of an unrolled
//! loop (§11 rule 12). This is the one classification the loop rule and the frame's site tables read: a loop that holds
//! one of these has a constant trip count and is unrolled (`unroll.rs`), and each copy forgets the sites the copy before
//! made (`CarrierFrame::forget_sites_of`), so the list that unrolls a loop and the list a copy renews cannot drift apart.

use crate::pom::LanguageItem;
use crate::types::Callee;

/// A core module whose placement in an `analog` block is a site of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::elaboration) enum CoreSite {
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
    /// Every site, in the order a loop's diagnostic looks for them.
    pub(in crate::elaboration) const ALL: [CoreSite; 6] = [CoreSite::Delay, CoreSite::Convolution, CoreSite::LastAccepted, CoreSite::Limit, CoreSite::Derivative, CoreSite::Noise];

    /// The site a call to `callee` makes; `None` for a callee that makes none.
    pub(in crate::elaboration) fn of(callee: Option<Callee>) -> Option<CoreSite> {
        let Some(Callee::CoreModule(item)) = callee else { return None };
        CoreSite::ALL.into_iter().find(|site| site.item() == item)
    }

    /// The core module of `std/core.msl` that makes the site.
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

    /// The site as a diagnostic names it.
    pub(in crate::elaboration) fn noun(self) -> &'static str {
        match self {
            CoreSite::Derivative => "a `ddt`",
            CoreSite::Noise => "a `noise`",
            CoreSite::Limit => "a `limit`",
            CoreSite::Delay => "a `delay`",
            CoreSite::Convolution => "a `convolve`",
            CoreSite::LastAccepted => "a `last_accepted`",
        }
    }
}
