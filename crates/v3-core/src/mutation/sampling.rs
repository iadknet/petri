use rand::Rng;

use crate::config::OrdinaryFoodTypeId;
use crate::contracts::{InputKey, InputReference, InputShape, SensorContext, OUTPUT_SLOT_COUNT};

/// A key's draw weight, its bucket count in [`INPUT_BUCKETS`]: one, except
/// `NearbyCreature`, which keeps the three buckets its three predecessors
/// held (T25.F05), and `UpstreamSlot`, seven whatever its slot count.
const fn draw_weight(key: InputKey) -> u8 {
    match key {
        InputKey::NearbyCreature => 3,
        InputKey::UpstreamSlot => 7,
        _ => 1,
    }
}

/// Number of input buckets: the sampler's key draw range.
const BUCKET_COUNT: u8 = {
    let mut count = 0;
    let mut index = 0;
    while index < InputKey::ALL.len() {
        count += draw_weight(InputKey::ALL[index]);
        index += 1;
    }
    count
};

/// The input-reference draw (T27.F01): the sampler is one
/// `gen_range(0..BUCKET_COUNT)` into this table, the vocabulary in catalog
/// order with each key repeated by its [`draw_weight`]. A food-typed bucket
/// then draws its food type, an upstream slot bucket its slot.
pub(crate) static INPUT_BUCKETS: [InputKey; BUCKET_COUNT as usize] = {
    let mut buckets = [InputKey::FoodHere; BUCKET_COUNT as usize];
    let mut next = 0;
    let mut index = 0;
    while index < InputKey::ALL.len() {
        let key = InputKey::ALL[index];
        let mut copy = 0;
        while copy < draw_weight(key) {
            buckets[next] = key;
            next += 1;
            copy += 1;
        }
        index += 1;
    }
    buckets
};

/// Every reference [`INPUT_BUCKETS`] can produce with `food_type_count`
/// food types, in catalog order (the table with its repeats collapsed).
pub(crate) fn bucket_references(food_type_count: usize) -> Vec<InputReference> {
    let food_types = capped_food_types(food_type_count);
    let mut references =
        Vec::with_capacity(InputKey::ALL.len() + 3 * food_types + OUTPUT_SLOT_COUNT);
    let default = OrdinaryFoodTypeId::default();
    for key in InputKey::ALL {
        match key.shape() {
            InputShape::FoodTyped => references.extend(
                (0..food_types).map(|idx| key.reference(OrdinaryFoodTypeId::new(idx as u16), 0)),
            ),
            InputShape::Fixed => references.push(key.reference(default, 0)),
            InputShape::UpstreamSlot => {
                references.extend((0..OUTPUT_SLOT_COUNT).map(|slot| key.reference(default, slot)));
            }
        }
    }
    references
}

/// Generate a random input reference under `context`: the food-typed draw
/// over its food types.
pub(crate) fn random_input_reference(
    rng: &mut impl Rng,
    context: &SensorContext,
) -> InputReference {
    random_input_reference_for_food_types(rng, context.food_type_count)
}

/// Generate a random input reference: one key draw into [`INPUT_BUCKETS`],
/// then a food type for a food bucket (with more than one food type) or a
/// slot for an upstream bucket.
///
/// `food_type_count <= 1` soft-defaults to type 0 only.
pub(crate) fn random_input_reference_for_food_types(
    rng: &mut impl Rng,
    food_type_count: usize,
) -> InputReference {
    let key = INPUT_BUCKETS[usize::from(rng.gen_range(0..BUCKET_COUNT))];
    let default = OrdinaryFoodTypeId::default();
    match key.shape() {
        InputShape::FoodTyped => key.reference(sample_food_type_id(food_type_count, rng), 0),
        InputShape::Fixed => key.reference(default, 0),
        InputShape::UpstreamSlot => key.reference(default, rng.gen_range(0..OUTPUT_SLOT_COUNT)),
    }
}

fn capped_food_types(food_type_count: usize) -> usize {
    food_type_count.clamp(1, usize::from(u16::MAX) + 1)
}

fn sample_food_type_id(food_type_count: usize, rng: &mut impl Rng) -> OrdinaryFoodTypeId {
    let capped = capped_food_types(food_type_count);
    if capped <= 1 {
        return OrdinaryFoodTypeId::default();
    }
    OrdinaryFoodTypeId::new(rng.gen_range(0..capped) as u16)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::contracts::{DynamicIntrospectionKey, StaticIntrospectionKey, WorldInputKey};
    use crate::mutation::input_ref::input_reference_universe;
    use crate::neighborhood::input_use::catalog::Family;
    use proptest::prelude::*;
    use rand::rngs::SmallRng;
    use rand::{RngCore, SeedableRng};

    /// An RNG that returns `values` in order, repeating the last, and counts
    /// the draws taken from it. `next_u32` truncates, as `StepRng` does.
    struct ScriptedRng {
        values: Vec<u64>,
        draws: usize,
    }

    impl ScriptedRng {
        fn new(values: Vec<u64>) -> Self {
            Self { values, draws: 0 }
        }
    }

    impl RngCore for ScriptedRng {
        fn next_u32(&mut self) -> u32 {
            self.next_u64() as u32
        }

        fn next_u64(&mut self) -> u64 {
            let value = self.values[self.draws.min(self.values.len() - 1)];
            self.draws += 1;
            value
        }

        fn fill_bytes(&mut self, dest: &mut [u8]) {
            for chunk in dest.chunks_mut(8) {
                let bytes = self.next_u64().to_le_bytes();
                chunk.copy_from_slice(&bytes[..chunk.len()]);
            }
        }

        fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), rand::Error> {
            self.fill_bytes(dest);
            Ok(())
        }
    }

    /// The midpoint of table index `index`'s u32 bucket: selects that
    /// index under rand's multiply-high uniform sampler, with no rejection.
    fn catalog_draw(index: u64) -> u64 {
        ((index << 32) + (1_u64 << 31)) / INPUT_BUCKETS.len() as u64
    }

    /// The midpoint of sub-index `index`'s u64 bucket in a `usize` range of
    /// `len`: selects that index with no rejection, like [`catalog_draw`].
    fn sub_draw(index: usize, len: usize) -> u64 {
        ((((index as u128) << 64) + (1_u128 << 63)) / len as u128) as u64
    }

    /// The reference table index `index` yields and the draws it took.
    fn draw_at(index: u64, food_type_count: usize) -> (InputReference, usize) {
        let mut rng = ScriptedRng::new(vec![catalog_draw(index)]);
        let reference = random_input_reference_for_food_types(&mut rng, food_type_count);
        (reference, rng.draws)
    }

    #[test]
    fn typed_sampler_single_food_mode_does_not_draw_extra_food_type_rng() {
        let mut rng = ScriptedRng::new(vec![0]);
        let sampled = random_input_reference_for_food_types(&mut rng, 1);
        assert_eq!(
            sampled,
            InputReference::World(WorldInputKey::FoodHere {
                type_idx: OrdinaryFoodTypeId::default()
            })
        );
        assert_eq!(
            rng.draws, 1,
            "single-food mode should only draw for input-ref key selection"
        );
    }

    #[test]
    fn typed_sampler_multi_food_mode_draws_for_food_type_idx() {
        let mut rng = ScriptedRng::new(vec![0]);
        let sampled = random_input_reference_for_food_types(&mut rng, 3);
        assert_eq!(
            sampled,
            InputReference::World(WorldInputKey::FoodHere {
                type_idx: OrdinaryFoodTypeId::default()
            })
        );
        assert_eq!(
            rng.draws, 2,
            "multi-food mode should draw once for key selection and once for food type_idx"
        );
    }

    /// Every fixed bucket sits at its table index and costs the key draw
    /// alone, at one food type and at three (T27.F01 invariant 7).
    #[test]
    fn typed_sampler_draws_each_fixed_bucket_at_its_index_with_one_draw() {
        use DynamicIntrospectionKey as D;
        use InputReference as R;
        use StaticIntrospectionKey as S;
        let nearby = R::World(WorldInputKey::NearbyCreature);
        for (index, expected) in [
            (2_u64, R::World(WorldInputKey::NeighborBarrierRing)),
            (3, R::World(WorldInputKey::NeighborOccupiedRing)),
            (4, R::StaticIntrospection(S::AgeTicks)),
            (5, R::StaticIntrospection(S::OwnRed)),
            (6, R::StaticIntrospection(S::OwnGreen)),
            (7, R::StaticIntrospection(S::OwnBlue)),
            (8, R::StaticIntrospection(S::CarriedSlot0)),
            (9, R::StaticIntrospection(S::CarriedSlot1)),
            (10, R::StaticIntrospection(S::CarriedSlot2)),
            (11, R::StaticIntrospection(S::CarriedSlot3)),
            (12, R::OwnSignals),
            (13, R::DynamicIntrospection(D::EnergyCurrent)),
            (14, R::DynamicIntrospection(D::EnergyConsumedThisTick)),
            (15, R::ActionQueue),
            (17, R::World(WorldInputKey::AreaBarrierSummary)),
            (18, nearby.clone()),
            (19, nearby.clone()),
            (20, nearby),
            (21, R::World(WorldInputKey::AreaOccupancySummary)),
            (22, R::ActionVotes),
            (23, R::PreviousPassVotes),
            (24, R::CommitCounts),
            (25, R::DynamicIntrospection(D::HopsThisTick)),
            (26, R::PreviousOutcome),
        ] {
            for food_type_count in [1, 3] {
                assert_eq!(
                    draw_at(index, food_type_count),
                    (expected.clone(), 1),
                    "index {index}"
                );
            }
        }
    }

    /// Indices 0, 1 and 16 are the food-typed buckets: one draw at one food
    /// type, a second for the type at three.
    #[test]
    fn typed_sampler_food_buckets_draw_their_type_with_more_than_one_food_type() {
        for (index, key) in [
            (0_u64, "FoodHere"),
            (1, "NeighborFoodRing"),
            (16, "AreaFoodSummary"),
        ] {
            for (food_type_count, draws) in [(1, 1), (3, 2)] {
                let (reference, taken) = draw_at(index, food_type_count);
                let InputReference::World(world) = reference else {
                    panic!("index {index}: {reference:?}");
                };
                assert_eq!(world.family_name(), key);
                assert_eq!(taken, draws, "index {index}");
            }
        }
    }

    /// Indices 27 to 33 are the upstream slot, which draws its slot; 34 is
    /// the upstream bus, one draw (T25.F11 invariant 1).
    #[test]
    fn typed_sampler_upstream_range_is_seven_slots_then_the_bus() {
        for index in 27_u64..34 {
            let (reference, draws) = draw_at(index, 1);
            assert!(
                matches!(reference, InputReference::UpstreamSlot(_)),
                "{index}"
            );
            assert_eq!(draws, 2);
        }
        assert_eq!(draw_at(34, 1), (InputReference::UpstreamBus, 1));
    }

    /// The table is the vocabulary in catalog order, each key repeated by
    /// its weight: 35 buckets, `NearbyCreature` three, `UpstreamSlot` seven,
    /// `OwnSignals` one (T27.F04).
    #[test]
    fn the_bucket_table_expands_the_catalog_by_weight() {
        assert_eq!(BUCKET_COUNT, 35);
        let mut collapsed = INPUT_BUCKETS.to_vec();
        collapsed.dedup();
        assert_eq!(collapsed, InputKey::ALL);
        let count = |key| INPUT_BUCKETS.iter().filter(|&&k| k == key).count();
        assert_eq!(count(InputKey::NearbyCreature), 3);
        assert_eq!(count(InputKey::UpstreamSlot), 7);
        assert_eq!(count(InputKey::UpstreamBus), 1);
        assert_eq!(count(InputKey::OwnSignals), 1);
    }

    /// Every reference the sampler can produce at `food_type_count` food
    /// types, by driving each table index and each of its sub-draws: the
    /// script length is the draw count the sampler must take.
    fn every_sampler_output(food_type_count: usize) -> Vec<InputReference> {
        let mut outputs = Vec::new();
        for (index, bucket) in INPUT_BUCKETS.iter().enumerate() {
            let key = catalog_draw(index as u64);
            let scripts: Vec<(Vec<u64>, Option<InputReference>)> = match bucket.shape() {
                InputShape::Fixed => vec![(vec![key], None)],
                InputShape::FoodTyped if food_type_count > 1 => (0..food_type_count)
                    .map(|t| {
                        let expected = bucket.reference(OrdinaryFoodTypeId::new(t as u16), 0);
                        (vec![key, sub_draw(t, food_type_count)], Some(expected))
                    })
                    .collect(),
                InputShape::FoodTyped => vec![(
                    vec![key],
                    Some(bucket.reference(OrdinaryFoodTypeId::default(), 0)),
                )],
                InputShape::UpstreamSlot => (0..OUTPUT_SLOT_COUNT)
                    .map(|slot| {
                        let script = vec![key, sub_draw(slot, OUTPUT_SLOT_COUNT)];
                        (script, Some(InputReference::UpstreamSlot(slot)))
                    })
                    .collect(),
            };
            for (script, expected) in scripts {
                let mut rng = ScriptedRng::new(script.clone());
                let reference = random_input_reference_for_food_types(&mut rng, food_type_count);
                assert_eq!(rng.draws, script.len(), "index {index}: {reference:?}");
                if let Some(expected) = expected {
                    assert_eq!(reference, expected, "index {index}");
                }
                outputs.push(reference);
            }
        }
        outputs
    }

    /// The agreement test (T27.F01 invariant 7): the references the sampler
    /// can draw, enumerated exhaustively, are exactly
    /// `input_reference_universe`, every world key is in it, and
    /// `Family::of` gives every named member its own family.
    #[test]
    fn the_sampler_and_the_universe_agree() {
        for food_type_count in [1_usize, 3] {
            let universe =
                input_reference_universe(&crate::config::test_sensor_context(food_type_count));
            let as_set: BTreeSet<_> = universe.iter().map(|r| format!("{r:?}")).collect();
            assert_eq!(as_set.len(), universe.len(), "no duplicate");

            let drawn: BTreeSet<_> = every_sampler_output(food_type_count)
                .iter()
                .map(|r| format!("{r:?}"))
                .collect();
            assert_eq!(drawn, as_set, "food types {food_type_count}");
            assert!(universe.contains(&InputReference::UpstreamSlot(OUTPUT_SLOT_COUNT - 1)));

            let food = (0..food_type_count).map(|t| OrdinaryFoodTypeId::new(t as u16));
            for key in WorldInputKey::universe(food) {
                assert!(universe.contains(&InputReference::World(key)), "{key:?}");
            }
            let named: BTreeSet<_> = universe
                .iter()
                .filter(|r| !matches!(r, InputReference::UpstreamSlot(_)))
                .map(Family::of)
                .collect();
            assert_eq!(
                named.len(),
                universe.len() - OUTPUT_SLOT_COUNT,
                "one family per named reference"
            );
            if food_type_count == 1 {
                assert_eq!(
                    named.len(),
                    26,
                    "26 named families (UpstreamBus, T25.F11; the four carry slots, T28.F01; \
                     OwnSignals, T27.F04)"
                );
            }
        }
    }

    proptest! {
        /// Whatever the RNG state, a sampled reference is a universe member.
        #[test]
        fn every_sampled_reference_is_in_the_universe(
            seed in any::<u64>(),
            food_type_count in 0_usize..=4,
        ) {
            let mut rng = SmallRng::seed_from_u64(seed);
            let reference = random_input_reference_for_food_types(&mut rng, food_type_count);
            prop_assert!(
                input_reference_universe(&crate::config::test_sensor_context(food_type_count)).contains(&reference),
                "{reference:?}"
            );
        }
    }

    /// The universe follows the table order: `AgeTicks`, then the three
    /// own-colour keys, then (after the carry slots and `OwnSignals`) the
    /// energy reads.
    #[test]
    fn the_universe_is_the_table_in_order() {
        use StaticIntrospectionKey as S;
        let universe = input_reference_universe(&crate::config::test_sensor_context(1));
        let at = |reference: &InputReference| universe.iter().position(|r| r == reference);
        let order: Vec<_> = [
            InputReference::StaticIntrospection(S::AgeTicks),
            InputReference::StaticIntrospection(S::OwnRed),
            InputReference::StaticIntrospection(S::OwnGreen),
            InputReference::StaticIntrospection(S::OwnBlue),
            InputReference::DynamicIntrospection(DynamicIntrospectionKey::EnergyCurrent),
        ]
        .iter()
        .map(|r| at(r).expect("in universe"))
        .collect();
        assert_eq!(order, [4, 5, 6, 7, 13]);
        assert_eq!(universe.len(), 26 + OUTPUT_SLOT_COUNT);
    }
}
