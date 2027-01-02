//! The arithmetic of a carrier window (`reading/net_windows.rs`).

use crate::model::CarrierWindow;

impl CarrierWindow {
    /// This window of an array that is itself the window `outer` of another, as a window of the other.
    pub fn within(self, outer: CarrierWindow) -> CarrierWindow {
        CarrierWindow { first: outer.first + self.first, length: self.length }
    }

    /// The first element of the window and the one after its last.
    pub fn bounds(self) -> (u64, u64) {
        (self.first, self.first + self.length.unwrap_or(1))
    }
}
