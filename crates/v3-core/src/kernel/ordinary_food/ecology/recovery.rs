//! The recovery pass of food growth (T33.F01): seed rain over fertile ground.
//!
//! A type below its recovery floor makes `A` recovery attempts a pass, each
//! on a uniformly drawn cell of the grid. Only an attempt on the type's
//! fertile set `E` (its passable cells whose resolved habitat fertility is
//! above 0) can change anything, so the pass draws how many land there,
//! `K ~ Binomial(A, #E / N)`, and places each of those on a uniformly chosen
//! cell of `E`: the same law over the cells that receive an attempt, without
//! paying for the attempts on barren ground or barriers.

use rayon::prelude::*;

use crate::config::OrdinaryFoodTypeId;

use super::super::habitat::HabitatRule;
use super::super::stream::{binomial_count, DrawPurpose, FoodStream, FoodStreamKey};
use super::{CellTerms, Suppression};

/// Everything a type's fertile set is a function of besides the grids'
/// contents (invariant 4): a set built under an equal key is the set the
/// current state gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::kernel::ordinary_food) struct FertileKey {
    /// The world's barrier revision, which moves on every barrier change.
    barrier_revision: u64,
    /// The food state's raw fertility revision (reseeding, catalog changes).
    fertility_revision: u64,
    /// The tick's resolved habitat rule, bit for bit.
    habitat: Option<(u32, u32)>,
}

impl FertileKey {
    pub(super) fn new(
        barrier_revision: u64,
        fertility_revision: u64,
        habitat: HabitatRule,
    ) -> Self {
        Self {
            barrier_revision,
            fertility_revision,
            habitat: habitat.key(),
        }
    }
}

/// One type's fertile cells in ascending cell index, and the key they were
/// built under.
#[derive(Debug)]
struct FertileSet {
    key: FertileKey,
    cells: Vec<u32>,
}

/// The per-type fertile sets the recovery pass keeps between ticks; a set is
/// built only for a type that recovers, and rebuilt only when its key moved.
#[derive(Debug, Default)]
pub(super) struct FertileSets {
    by_type: Vec<Option<FertileSet>>,
}

impl FertileSets {
    /// The fertile cells of `type_idx` under `key`, rebuilt from `terms`
    /// when the kept set is missing or stale.
    fn cells(
        &mut self,
        type_idx: OrdinaryFoodTypeId,
        key: FertileKey,
        terms: &CellTerms<'_>,
    ) -> &[u32] {
        let slot = usize::from(type_idx.get());
        if self.by_type.len() <= slot {
            self.by_type.resize_with(slot + 1, || None);
        }
        let entry = &mut self.by_type[slot];
        if entry.as_ref().is_none_or(|set| set.key != key) {
            let mut cells = entry.take().map(|set| set.cells).unwrap_or_default();
            build_fertile_cells(terms, &mut cells);
            *entry = Some(FertileSet { key, cells });
        }
        &entry.as_ref().expect("the set was built above").cells
    }

    /// The kept set of `type_idx` and its key, for tests.
    #[cfg(test)]
    pub(super) fn kept(&self, type_idx: OrdinaryFoodTypeId) -> Option<(FertileKey, &[u32])> {
        self.by_type
            .get(usize::from(type_idx.get()))?
            .as_ref()
            .map(|set| (set.key, set.cells.as_slice()))
    }
}

/// The passable cells of `terms` whose habitat fertility is above 0, in
/// ascending cell index, into `cells`; row-parallel, rows joined in order.
fn build_fertile_cells(terms: &CellTerms<'_>, cells: &mut Vec<u32>) {
    let width = usize::from(terms.width);
    let rows: Vec<Vec<u32>> = terms
        .barriers
        .par_chunks(width)
        .enumerate()
        .map(|(y, row)| {
            row.iter()
                .enumerate()
                .filter_map(|(x, &barrier)| {
                    let idx = y * width + x;
                    (!barrier && terms.habitat_fertility(idx) > 0.0)
                        .then(|| u32::try_from(idx).expect("a u16 by u16 grid indexes within u32"))
                })
                .collect()
        })
        .collect();
    cells.clear();
    cells.extend(rows.into_iter().flatten());
}

/// One type's recovery pass: what it draws from and how much it adds.
#[derive(Debug, Clone, Copy)]
pub(super) struct RecoveryPass {
    pub(super) type_idx: OrdinaryFoodTypeId,
    pub(super) key: FoodStreamKey,
    pub(super) tick: u64,
    /// `A`: today's attempt count over every cell of the grid.
    pub(super) attempts: usize,
    /// `max_density × growth_rate`, the most one attempt adds.
    pub(super) spawn_delta: f32,
    pub(super) fertile_key: FertileKey,
}

impl FertileSets {
    /// Run `pass`: draw `K ~ Binomial(A, #E / N)` from the `RecoveryCount`
    /// stream, then apply pick `j < K` to `E[below(j, #E)]` on the
    /// `RecoveryCell` stream, in pick order. When `E` is every cell, `K = A`
    /// with no count draw and pick `j` is the attempt `j` of drawing over
    /// the whole grid.
    pub(super) fn recover(
        &mut self,
        terms: &CellTerms<'_>,
        pass: RecoveryPass,
        inhibited: &mut [bool],
        suppression: &mut Suppression,
        next_density: &mut [f32],
    ) {
        if pass.attempts == 0 || pass.spawn_delta <= 0.0 {
            return;
        }
        let total_cells = terms.barriers.len();
        let fertile = self.cells(pass.type_idx, pass.fertile_key, terms);
        let count_stream = FoodStream::new(
            pass.key,
            pass.tick,
            pass.type_idx,
            DrawPurpose::RecoveryCount,
        );
        let picks = binomial_count(pass.attempts, fertile.len(), total_cells, |j| {
            count_stream.draw(j)
        });
        let cell_stream = FoodStream::new(
            pass.key,
            pass.tick,
            pass.type_idx,
            DrawPurpose::RecoveryCell,
        );
        for pick in 0..picks {
            let idx = fertile[cell_stream.below(pick as u64, fertile.len())] as usize;
            recovery_attempt(
                terms,
                pass.spawn_delta,
                idx,
                &mut inhibited[idx],
                suppression,
                &mut next_density[idx],
            );
        }
    }
}

/// One recovery pick on the fertile cell `idx`: adds
/// `spawn_delta × fertility × multiplier` to the cell's next density under
/// one clamp, and records the inhibited flag and the suppressed growth.
///
/// When `spawn_delta` is finite, a cell whose habitat times grazing modifier
/// is an exact zero (a fertile cell grazed to 0) is skipped: every growth
/// term is then a zero of either sign, the flag condition is false, the
/// suppression sums add a zero, and the clamped write returns the stored
/// value, so the skip is bit-identical to the full evaluation. (`+0.0`
/// added to `-0.0` would give `+0.0`, but `next_density` holds the gather's
/// output, which writes an empty source as `claim_cell`'s `+0.0` `EMPTY` and
/// otherwise a clamped positive sum, so no `-0.0` reaches this step.) The
/// comparison is exact on purpose: a positive product, however small, must
/// take the full path. An infinite `spawn_delta` takes the full path, where
/// `∞ × 0` is NaN. The property test
/// `recovery_attempt_matches_the_full_evaluation` pins the identity.
#[inline]
pub(super) fn recovery_attempt(
    terms: &CellTerms<'_>,
    spawn_delta: f32,
    idx: usize,
    inhibited: &mut bool,
    suppression: &mut Suppression,
    next_density: &mut f32,
) {
    let base_cell_fertility = terms.base_fertility(idx);
    if spawn_delta.is_finite() && base_cell_fertility == 0.0 {
        return;
    }
    let recovery_inhibition_penalty = terms.penalty(idx, terms.source(idx));
    let cell_fertility = (base_cell_fertility - recovery_inhibition_penalty).max(0.0);
    let recovery_base = spawn_delta * base_cell_fertility;
    let recovery_after_inhibition = spawn_delta * cell_fertility;
    let recovery_delta = recovery_after_inhibition * terms.multiplier(idx);
    if recovery_base > recovery_after_inhibition && recovery_inhibition_penalty > 0.0 {
        *inhibited = true;
    }
    suppression.inhibition += (recovery_base - recovery_after_inhibition).max(0.0);
    suppression.occupancy += (recovery_after_inhibition - recovery_delta).max(0.0);
    *next_density = (*next_density + recovery_delta).clamp(0.0, terms.max_density);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{FoodConfig, WorldEdgeMode};

    /// The read-only terms of a growth pass over `barriers` and `raw`, with
    /// every growth modifier off.
    fn terms<'a>(
        width: u16,
        barriers: &'a [bool],
        raw: &'a [f32],
        zeros: &'a [f32],
        habitat: HabitatRule,
    ) -> CellTerms<'a> {
        CellTerms {
            width,
            height: u16::try_from(barriers.len() / usize::from(width)).unwrap(),
            edge_mode: WorldEdgeMode::Bounded,
            barriers,
            density: zeros,
            habitat,
            raw_fertility: Some(raw),
            grazing: None,
            depletion: None,
            inhibition_sums: zeros,
            max_density: 1.0,
            type_inhibitor: 0.0,
        }
    }

    fn habitat(enabled: bool, min: f32, max: f32) -> HabitatRule {
        let mut config = FoodConfig::default();
        config.fertility.enabled = enabled;
        config.fertility.min_fertility = min;
        config.fertility.max_fertility = max;
        config.annealing.enabled = false;
        HabitatRule::at_tick(&config, 0)
    }

    proptest::proptest! {
        /// A built set is the passable cells whose habitat fertility is
        /// above 0, in ascending cell index, whatever the grid, the habitat
        /// rule and the set the buffer held before.
        #[test]
        fn a_fertile_set_is_the_ascending_passable_fertile_cells(
            width in 1u16..=9,
            height in 1u16..=9,
            cells in proptest::collection::vec((proptest::bool::weighted(0.2), -1.0f32..=1.0), 81),
            enabled in proptest::bool::ANY,
            min in -1.0f32..=0.5,
            max in 0.5f32..=2.0,
            held in proptest::collection::vec(0u32..81, 0..20),
        ) {
            let count = usize::from(width) * usize::from(height);
            let barriers: Vec<bool> = cells[..count].iter().map(|cell| cell.0).collect();
            let raw: Vec<f32> = cells[..count].iter().map(|cell| cell.1).collect();
            let zeros = vec![0.0; count];
            let rule = habitat(enabled, min, max);
            let mut built = held;

            build_fertile_cells(&terms(width, &barriers, &raw, &zeros, rule), &mut built);

            let want: Vec<u32> = (0..count)
                .filter(|&idx| !barriers[idx] && rule.fertility_at(&raw, idx) > 0.0)
                .map(|idx| u32::try_from(idx).unwrap())
                .collect();
            proptest::prop_assert_eq!(built, want);
        }
    }

    /// A kept set is reused under an equal key, even when the grids it was
    /// built from have since changed, and rebuilt when the key moves.
    #[test]
    fn a_kept_set_is_rebuilt_only_when_its_key_moves() {
        let raw = [1.0f32; 4];
        let zeros = [0.0f32; 4];
        let rule = habitat(false, 0.0, 1.0);
        let open = [false; 4];
        let walled = [false, true, false, true];
        let type_idx = OrdinaryFoodTypeId::new(1);
        let mut sets = FertileSets::default();
        let first = FertileKey::new(0, 0, rule);

        assert_eq!(
            sets.cells(type_idx, first, &terms(2, &open, &raw, &zeros, rule)),
            [0, 1, 2, 3]
        );
        assert_eq!(
            sets.cells(type_idx, first, &terms(2, &walled, &raw, &zeros, rule)),
            [0, 1, 2, 3]
        );
        let moved = FertileKey::new(1, 0, rule);
        assert_eq!(
            sets.cells(type_idx, moved, &terms(2, &walled, &raw, &zeros, rule)),
            [0, 2]
        );
        assert_eq!(sets.kept(type_idx), Some((moved, &[0u32, 2][..])));
        assert_eq!(sets.kept(OrdinaryFoodTypeId::new(0)), None);
    }
}
