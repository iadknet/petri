//! The resolved habitat fertility (T33.F01): the one rule growth, the
//! recovery pass's fertile set, initial seeding and the habitat map read.

use crate::config::FoodConfig;
use crate::kernel::fertility;

/// How one tick resolves a type's raw fertility to the habitat fertility
/// growth multiplies: 1.0 everywhere while fertility is disabled, otherwise
/// the raw value mapped through the tick's annealed range.
#[derive(Debug, Clone, Copy)]
pub(super) struct HabitatRule {
    annealed: Option<(f32, f32)>,
}

impl HabitatRule {
    #[must_use]
    pub(super) fn at_tick(config: &FoodConfig, tick: u64) -> Self {
        let annealed = config.fertility.enabled.then(|| {
            fertility::effective_fertility_range(
                &config.annealing,
                config.fertility.min_fertility,
                config.fertility.max_fertility,
                tick,
            )
        });
        Self { annealed }
    }

    /// The habitat fertility of cell `idx` of the raw grid `raw`; the raw
    /// value is read only while fertility is enabled.
    #[inline]
    #[must_use]
    pub(super) fn fertility_at(self, raw: &[f32], idx: usize) -> f32 {
        self.annealed.map_or(1.0, |(min, max)| {
            fertility::map_fertility(raw[idx], min, max)
        })
    }

    /// The rule bit for bit, for a cache keyed on it.
    #[must_use]
    pub(super) fn key(self) -> Option<(u32, u32)> {
        self.annealed
            .map(|(min, max)| (min.to_bits(), max.to_bits()))
    }
}
