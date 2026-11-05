mod catalog;
mod ecology;
mod grazing;
mod habitat;
mod pass_clock;
mod state;
mod stream;

use rand::Rng;

use crate::config::{FoodConfig, FoodResourceConfig, OrdinaryFoodTypeId, WorldEdgeMode};
use crate::contracts::Position;
use crate::kernel::Grid;

pub use self::catalog::{OrdinaryFoodCatalog, OrdinaryFoodTypeEntry};
use self::ecology::{
    apply_config_transition, grow, seed_density, seed_fertility_maps, GrowthScratch,
    OccupancyDepletionLayer,
};
pub use self::ecology::{FoodGrowthSummary, FoodTypeTelemetry};
use self::habitat::HabitatRule;
pub use self::pass_clock::FoodPass;
#[cfg(feature = "telemetry-seams")]
pub use self::pass_clock::{FoodPassTiming, FoodPasses};
use self::state::OrdinaryFoodState;
pub use self::stream::FoodStreamKey;

#[derive(Debug)]
pub struct FoodResource {
    config: FoodConfig,
    catalog: OrdinaryFoodCatalog,
    state: OrdinaryFoodState,
    occupancy_depletion: OccupancyDepletionLayer,
    edge_mode: WorldEdgeMode,
    /// The per-cell buffers growth keeps between ticks (T24.F02).
    growth_scratch: GrowthScratch,
    fertility_seed: Option<u64>,
}

impl FoodResource {
    #[must_use]
    pub fn new(width: u16, height: u16, config: FoodConfig, edge_mode: WorldEdgeMode) -> Self {
        let catalog = OrdinaryFoodCatalog::new(&config);
        let type_count = catalog.len();

        Self {
            config,
            catalog,
            state: OrdinaryFoodState::new(width, height, type_count),
            occupancy_depletion: OccupancyDepletionLayer::new(width, height),
            edge_mode,
            growth_scratch: GrowthScratch::default(),
            fertility_seed: None,
        }
    }

    #[must_use]
    pub fn food_at(&self, pos: Position) -> f32 {
        self.state.density_at(pos)
    }

    #[must_use]
    pub fn food_at_type(&self, pos: Position, type_idx: OrdinaryFoodTypeId) -> f32 {
        if !self.catalog.is_valid(type_idx) {
            return 0.0;
        }
        self.state.food_at_type(pos, type_idx)
    }

    #[must_use]
    pub fn consume(&mut self, pos: Position) -> f32 {
        self.state.consume_any(pos, &self.config.shared.grazing)
    }

    /// Eat `type_idx` at `pos`, leaving the share `leave` on the cell
    /// (T02.F08); returns the amount eaten, 0.0 for an unknown type.
    #[must_use]
    pub fn consume_type(&mut self, pos: Position, type_idx: OrdinaryFoodTypeId, leave: f32) -> f32 {
        if !self.catalog.is_valid(type_idx) {
            return 0.0;
        }
        self.state
            .consume_type(pos, type_idx, leave, &self.config.shared.grazing)
    }

    /// The grazing fertility modifier of `type_idx` at `pos`: 1.0 for an
    /// ungrazed cell, an unknown type, or while grazing is disabled.
    #[must_use]
    pub fn grazing_modifier_at(&self, pos: Position, type_idx: OrdinaryFoodTypeId) -> f32 {
        if !self.catalog.is_valid(type_idx) {
            return 1.0;
        }
        self.state.grazing().multiplier_at(
            pos.x,
            pos.y,
            type_idx,
            self.config.shared.grazing.enabled,
        )
    }

    pub fn set_food(&mut self, pos: Position, value: f32) {
        self.set_food_type(pos, OrdinaryFoodTypeId::default(), value);
    }

    pub fn set_food_type(&mut self, pos: Position, type_idx: OrdinaryFoodTypeId, value: f32) {
        if !self.catalog.is_valid(type_idx) {
            return;
        }
        let density = value.clamp(0.0, self.config.shared.max_density.max(0.0));
        self.state.set_food_type_density(pos, type_idx, density);
    }

    /// Clear every food type's density at `pos` and return the cleared
    /// density per type, in catalog order, nonzero types only (T28.F01,
    /// T28.F02).
    pub fn clear_cell(&mut self, pos: Position) -> Vec<(OrdinaryFoodTypeId, f32)> {
        let mut cleared = Vec::new();
        for entry in self.catalog.entries() {
            let density = self.state.food_at_type(pos, entry.id);
            if density != 0.0 {
                cleared.push((entry.id, density));
            }
            self.state.set_food_type_density(pos, entry.id, 0.0);
        }
        cleared
    }

    /// Add up to `amount` of `type_idx` at `pos`, never past `max_density`
    /// (T28.F01), and return the applied change: the stored density after
    /// minus before. An unknown type, a non-positive or `NaN` amount, a full
    /// cell, or an addition `f32` rounding absorbs changes nothing and
    /// returns 0.0, so a caller never books more than the grid holds.
    pub fn add_food(&mut self, pos: Position, type_idx: OrdinaryFoodTypeId, amount: f32) -> f32 {
        if !self.catalog.is_valid(type_idx) || amount.is_nan() || amount <= 0.0 {
            return 0.0;
        }
        let before = self.state.food_at_type(pos, type_idx);
        let after = (before + amount).min(self.config.shared.max_density.max(0.0));
        if after <= before {
            return 0.0;
        }
        self.state.set_food_type_density(pos, type_idx, after);
        after - before
    }

    #[must_use]
    pub fn total_food(&self) -> f32 {
        self.state.total_food()
    }

    #[must_use]
    pub fn total_food_by_type(&self, type_idx: OrdinaryFoodTypeId) -> f32 {
        if !self.catalog.is_valid(type_idx) {
            return 0.0;
        }
        self.state.total_food_by_type(type_idx)
    }

    #[must_use]
    pub fn fertility(&self) -> &Grid<f32> {
        self.state
            .fertility_grid(OrdinaryFoodTypeId::default())
            .expect("primary food type fertility grid must exist")
    }

    #[must_use]
    pub fn fertility_for_type(&self, type_idx: OrdinaryFoodTypeId) -> Option<&Grid<f32>> {
        if !self.catalog.is_valid(type_idx) {
            return None;
        }
        self.state.fertility_grid(type_idx)
    }

    /// The habitat fertility multiplier for `type_idx` at `tick`, as a grid
    /// over the whole world, before grazing.
    ///
    /// `1.0` everywhere when fertility is disabled or the type has no fertility
    /// grid, otherwise the raw layer value mapped through the annealed range
    /// for `tick`. `grow` multiplies this reading by the per-cell grazing
    /// modifier ([`FoodResource::grazing_modifier_at`]); this grid stays the
    /// ungrazed habitat the recipes and the app show. Callers that want the
    /// tick-zero habitat (an unrun world's map) pass `0`.
    #[must_use]
    pub fn effective_fertility_grid(&self, type_idx: OrdinaryFoodTypeId, tick: u64) -> Grid<f32> {
        let mut grid = Grid::new(self.state.width(), self.state.height(), 1.0);
        let Some(raw) = self.fertility_for_type(type_idx) else {
            return grid;
        };
        let habitat = HabitatRule::at_tick(&self.config, tick);
        for (idx, cell) in grid.as_mut_slice().iter_mut().enumerate() {
            *cell = habitat.fertility_at(raw.as_slice(), idx);
        }
        grid
    }

    #[must_use]
    pub fn occupancy_depletion(&self) -> &Grid<f32> {
        self.occupancy_depletion.grid()
    }

    #[must_use]
    pub fn config(&self) -> &FoodResourceConfig {
        &self.config.shared
    }

    #[must_use]
    pub fn full_config(&self) -> &FoodConfig {
        &self.config
    }

    #[must_use]
    pub fn food_types(&self) -> &[OrdinaryFoodTypeEntry] {
        self.catalog.entries()
    }

    #[must_use]
    pub fn food_type_count(&self) -> usize {
        self.catalog.len()
    }

    pub fn for_each_food_cell(&self, visitor: impl FnMut(u16, u16, OrdinaryFoodTypeId, f32)) {
        self.state.for_each_food_cell(visitor);
    }

    pub fn apply_config_transition(&mut self, next: FoodConfig) {
        let next_catalog = OrdinaryFoodCatalog::new(&next);
        let catalog_shape_changed = self.catalog != next_catalog;
        apply_config_transition(
            &mut self.config.shared,
            &next,
            &mut self.state,
            &mut self.occupancy_depletion,
            catalog_shape_changed,
        );
        self.config.types = next.types;
        self.config.fertility = next.fertility;
        self.config.annealing = next.annealing;
        self.catalog = next_catalog;
        if let Some(world_seed) = self.fertility_seed {
            seed_fertility_maps(&mut self.state, &self.catalog, &self.config, world_seed);
        }
    }

    #[must_use]
    pub fn width(&self) -> u16 {
        self.state.width()
    }

    #[must_use]
    pub fn height(&self) -> u16 {
        self.state.height()
    }

    pub fn seed_fertility(&mut self, world_seed: u64) {
        self.fertility_seed = Some(world_seed);
        seed_fertility_maps(&mut self.state, &self.catalog, &self.config, world_seed);
    }

    /// One growth pass; every random choice comes from `key`'s stream for
    /// `tick`, so the result does not depend on the rayon pool.
    /// `barrier_revision` must move whenever `barriers` changes: the
    /// recovery pass keeps the fertile sets it derives from the grid until
    /// it moves (T33.F01). The public pass is
    /// [`WorldState::grow_food`](crate::kernel::WorldState::grow_food), which
    /// supplies the grid it owns with that grid's revision.
    pub(in crate::kernel) fn grow<T: Clone + Sync>(
        &mut self,
        barriers: &Grid<bool>,
        barrier_revision: u64,
        occupancy: &Grid<Option<T>>,
        tick: u64,
        key: FoodStreamKey,
    ) -> FoodGrowthSummary {
        grow(
            &mut self.state,
            &self.catalog,
            &self.config.shared,
            &self.config,
            &mut self.occupancy_depletion,
            &mut self.growth_scratch,
            barriers,
            barrier_revision,
            occupancy,
            self.edge_mode,
            tick,
            key,
        )
    }

    /// The fertile set the recovery pass keeps for `type_idx`, for tests.
    #[cfg(test)]
    pub(crate) fn kept_fertile_cells(&self, type_idx: OrdinaryFoodTypeId) -> Option<&[u32]> {
        self.growth_scratch.kept_fertile_cells(type_idx)
    }

    /// The key the kept fertile set of `type_idx` was built under, for tests.
    #[cfg(test)]
    pub(crate) fn kept_fertile_key(
        &self,
        type_idx: OrdinaryFoodTypeId,
    ) -> Option<ecology::FertileKey> {
        self.growth_scratch.kept_fertile_key(type_idx)
    }

    pub fn seed_density(&mut self, barriers: &Grid<bool>, rng: &mut impl Rng) {
        seed_density(
            &mut self.state,
            &self.catalog,
            &self.config,
            &mut self.occupancy_depletion,
            barriers,
            rng,
        );
    }
}
