use crate::contracts::MAX_GATE_SLOTS;
use crate::genome::routes::gate_slot_score;

/// Per-slot gate scores produced by node execution.
#[derive(Debug, Clone, Copy, PartialEq)]
#[must_use]
pub(crate) struct RouteGateMap {
    pub scores: [f32; MAX_GATE_SLOTS],
}

impl Default for RouteGateMap {
    fn default() -> Self {
        Self {
            scores: [0.0; MAX_GATE_SLOTS],
        }
    }
}

impl RouteGateMap {
    /// The runtime gate score for a slot, 0.0 for out-of-range slots.
    #[inline]
    pub fn score_for_slot(&self, slot: u8) -> f32 {
        gate_slot_score(&self.scores, slot)
    }
}

// Hot-path type size assertion — prevent accidental regressions.
const _: () = assert!(std::mem::size_of::<RouteGateMap>() == 32);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_gate_map_default_is_all_zeros() {
        let map = RouteGateMap::default();
        assert!(map.scores.iter().all(|&s| s == 0.0));
    }
}
