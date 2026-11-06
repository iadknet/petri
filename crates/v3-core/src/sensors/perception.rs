use crate::contracts::WorldInputKey;
use crate::sensors::reads::WorldReads;
use crate::sensors::static_inputs::StaticInputs;
use crate::sensors::typed_food::TypedFoodLocalSnapshot;

use crate::contracts::nearby_idx;

/// Fixed-width extended perception snapshot assembled from the frozen world state.
///
/// Contains area summaries and nearby-creature detail banks per
/// `v3-sensor-spec.md` Section 5. Stack-allocated, no heap.
///
/// Use `PerceptionSnapshot::zero()` for non-perception genomes.
#[derive(Debug, Clone, PartialEq)]
pub struct PerceptionSnapshot {
    /// Area food summary: [total_ratio, gradient_x, gradient_y, nearest_dx,
    ///   nearest_dy, nearest_dist, max_value]
    pub area_food: [f32; 7],
    /// Typed area-food summaries keyed by configured food type.
    pub typed_area_food: Vec<[f32; 7]>,
    /// Area barrier summary: [density_ratio, blocked_adjacent_ratio, gradient_x,
    ///   gradient_y, nearest_dx, nearest_dy, nearest_dist]
    pub area_barrier: [f32; 7],
    /// Area occupancy summary: [count_ratio, center_x, center_y, nearest_dx,
    ///   nearest_dy, nearest_dist, crowding_ratio]
    pub area_occupancy: [f32; 7],
    /// Nearby creatures: 4 slots × [present, rel_x, rel_y, dist,
    ///   energy_ratio, reproduce_ready, kin_affinity, red, green, blue],
    ///   laid out by [`nearby_idx`].
    pub nearby: [f32; nearby_idx::WIDTH],
}

impl PerceptionSnapshot {
    /// All-zeros fallback for non-perception genomes. By value, no allocation.
    #[must_use]
    pub const fn zero() -> Self {
        Self {
            area_food: [0.0; 7],
            typed_area_food: Vec::new(),
            area_barrier: [0.0; 7],
            area_occupancy: [0.0; 7],
            nearby: [0.0; nearby_idx::WIDTH],
        }
    }

    #[must_use]
    pub fn zeroed(type_count: usize) -> Self {
        Self {
            typed_area_food: vec![[0.0; 7]; type_count],
            ..Self::zero()
        }
    }
}

/// Unified runtime-facing sensor bundle per v3-sensor-spec.md Section 2.
///
/// Contains both the local radius-1 snapshot and the extended perception snapshot.
/// Runtime resolves all frozen inputs through this type.
#[derive(Debug, Clone, PartialEq)]
pub struct SensorSnapshot {
    /// Local/radius-1 world and static introspection values.
    pub local: StaticInputs,
    /// Typed local food snapshot keyed by configured food type.
    pub typed_local_food: TypedFoodLocalSnapshot,
    /// Extended perception summaries and nearby-creature banks.
    pub perception: PerceptionSnapshot,
    /// The world keys this creature's mesh run has resolved so far
    /// (observation only; `resolve_input` marks it).
    pub world_reads: WorldReads,
}

impl SensorSnapshot {
    /// Every value zero over `food_type_count` food types under the sensor
    /// denominator `energy_scale`: the base a hand-built snapshot updates.
    #[must_use]
    pub fn zeroed(food_type_count: usize, energy_scale: f32) -> Self {
        Self {
            local: StaticInputs::zeroed(energy_scale),
            typed_local_food: TypedFoodLocalSnapshot::zeroed(food_type_count),
            perception: PerceptionSnapshot::zeroed(food_type_count),
            world_reads: WorldReads::default(),
        }
    }

    /// The frozen value of world key `key` at `channel`, the channel
    /// `runtime::inputs::input_channel` addresses (below the key's
    /// `compound_width()`; a scalar key's channel is 0). The
    /// `compound_width_matches_array_sizes` test keeps the widths and the
    /// array sizes in step.
    ///
    /// `opt-inline-small`: Hot path — called per world input per tick.
    #[inline]
    pub fn world_at(&self, key: &WorldInputKey, channel: u16) -> f32 {
        let idx = usize::from(channel);
        match key {
            WorldInputKey::FoodHere { type_idx } => self.typed_local_food.food_here(*type_idx),
            WorldInputKey::AreaFoodSummary { type_idx } => self
                .perception
                .typed_area_food
                .get(usize::from(type_idx.get()))
                .and_then(|summary| summary.get(idx))
                .copied()
                .unwrap_or(0.0),
            WorldInputKey::AreaBarrierSummary => self.perception.area_barrier[idx],
            WorldInputKey::AreaOccupancySummary => self.perception.area_occupancy[idx],
            WorldInputKey::NearbyCreature => self.perception.nearby[idx],
            WorldInputKey::NeighborFoodRing { type_idx } => {
                self.typed_local_food.neighbor_food(*type_idx, idx)
            }
            WorldInputKey::NeighborBarrierRing => self.local.neighbor_barrier[idx],
            WorldInputKey::NeighborOccupiedRing => self.local.neighbor_occupied[idx],
        }
    }
}

/// Narrow config view consumed by perception reducers.
///
/// Per v3-runtime-config-spec.md: sole owner of `vision_radius`.
/// Production code should use `PerceptionConfig::from_sim_config()`;
/// `Default` is provided for tests and fallback contexts only.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PerceptionConfig {
    /// Vision radius for area summaries. Default 5, valid 1..=8.
    pub vision_radius: u8,
    /// Maximum food density for normalization.
    pub max_food_density: f32,
    /// Minimum energy to reproduce (for reproduce_ready signal).
    pub min_reproduce_energy: f32,
    /// Minimum age in ticks to reproduce (for reproduce_ready signal).
    pub min_reproduce_age: u64,
}

impl Default for PerceptionConfig {
    fn default() -> Self {
        Self {
            vision_radius: 5,
            max_food_density: 1.0,
            min_reproduce_energy: 1.0,
            min_reproduce_age: 20,
        }
    }
}

impl PerceptionConfig {
    /// Build from a `SimulationConfig` reference.
    #[must_use]
    pub fn from_sim_config(config: &crate::config::SimulationConfig) -> Self {
        Self {
            vision_radius: config.runtime.perception.vision_radius,
            max_food_density: config.world.food.max_density,
            min_reproduce_energy: config.energy.lifecycle.min_reproduce_energy,
            min_reproduce_age: config.energy.lifecycle.min_reproduce_age,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::OrdinaryFoodTypeId;
    use crate::sensors::static_inputs::StaticInputs;

    #[test]
    fn perception_snapshot_zero_is_all_zeros() {
        let snap = PerceptionSnapshot::zero();
        assert_eq!(snap.area_food, [0.0; 7]);
        assert_eq!(snap.area_barrier, [0.0; 7]);
        assert_eq!(snap.area_occupancy, [0.0; 7]);
        assert_eq!(snap.nearby, [0.0; 72]);
    }

    #[test]
    fn compound_width_matches_array_sizes() {
        // Extended perception arrays
        let p = PerceptionSnapshot::zero();
        assert_eq!(
            WorldInputKey::AreaFoodSummary {
                type_idx: OrdinaryFoodTypeId::default(),
            }
            .compound_width() as usize,
            p.area_food.len()
        );
        assert_eq!(
            WorldInputKey::AreaBarrierSummary.compound_width() as usize,
            p.area_barrier.len()
        );
        assert_eq!(
            WorldInputKey::AreaOccupancySummary.compound_width() as usize,
            p.area_occupancy.len()
        );
        assert_eq!(
            WorldInputKey::NearbyCreature.compound_width() as usize,
            p.nearby.len()
        );

        // Ring sensor arrays on StaticInputs
        let local = StaticInputs::zeroed(200.0);
        assert_eq!(
            WorldInputKey::NeighborFoodRing {
                type_idx: OrdinaryFoodTypeId::default(),
            }
            .compound_width() as usize,
            local.neighbor_food.len()
        );
        assert_eq!(
            WorldInputKey::NeighborBarrierRing.compound_width() as usize,
            local.neighbor_barrier.len()
        );
        assert_eq!(
            WorldInputKey::NeighborOccupiedRing.compound_width() as usize,
            local.neighbor_occupied.len()
        );
    }

    #[test]
    fn perception_config_default() {
        let cfg = PerceptionConfig::default();
        assert_eq!(cfg.vision_radius, 5);
        assert!((cfg.max_food_density - 1.0).abs() < f32::EPSILON);
        assert!((cfg.min_reproduce_energy - 1.0).abs() < f32::EPSILON);
        assert_eq!(cfg.min_reproduce_age, 20);
    }

    #[test]
    fn perception_config_from_sim_config_matches_defaults() {
        let sim_cfg = crate::config::SimulationConfig::default();
        let p = PerceptionConfig::from_sim_config(&sim_cfg);
        assert_eq!(p.vision_radius, 5);
        assert!((p.max_food_density - sim_cfg.world.food.max_density).abs() < f32::EPSILON);
        assert!(
            (p.min_reproduce_energy - sim_cfg.energy.lifecycle.min_reproduce_energy).abs()
                < f32::EPSILON
        );
        assert_eq!(
            p.min_reproduce_age,
            sim_cfg.energy.lifecycle.min_reproduce_age
        );
    }
}
