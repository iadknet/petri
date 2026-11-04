//! The recovery pass's kept fertile set follows every change it depends on
//! (T33.F01 invariant 4): after each change the next pass's set equals the
//! set the current state gives, built fresh.

use crate::config::{
    AnnealingConfig, FertilityAlgorithm, FertilityLayer, FoodConfig, FoodResourceConfig,
    FoodTypeConfig, OrdinaryFoodTypeId, WorldEdgeMode,
};
use crate::contracts::Position;
use crate::kernel::paint::{PaintPoint, PaintTool};
use crate::kernel::{FoodStreamKey, WorldState};

const TYPE: OrdinaryFoodTypeId = OrdinaryFoodTypeId::new(0);
const WORLD_SEED: u64 = 23;

/// One food type always below its recovery floor, over blob fertility
/// (barren between the blobs) when `fertility` is set.
fn recovering_food(fertility: bool) -> FoodConfig {
    let mut config = FoodConfig::single_type(FoodResourceConfig {
        recovery_floor_ratio: 1.0,
        recovery_spawn_rate: 0.05,
        ..FoodResourceConfig::default()
    });
    config.types[0].initial_coverage = 0.0;
    config.fertility.enabled = fertility;
    config.fertility.min_fertility = 0.0;
    config.fertility.max_fertility = 2.0;
    config.fertility.layers = vec![FertilityLayer {
        algorithm: FertilityAlgorithm::PoissonBlobs {
            blob_count: 6,
            min_radius: 2.0,
            max_radius: 5.0,
            falloff: 0.5,
            seed: None,
        },
        ..FertilityLayer::default()
    }];
    config.annealing.enabled = false;
    config
}

fn recovering_world(fertility: bool) -> WorldState {
    let mut world = WorldState::new(24, 16, WorldEdgeMode::Wrap);
    world.reconfigure_food(recovering_food(fertility));
    world.seed_fertility(WORLD_SEED);
    for x in 3..9 {
        world.set_barrier(Position::new(x, 7), true);
    }
    world
}

/// Grow at `tick` and return the kept set after asserting it is the set the
/// state gives.
fn grow_and_check(world: &mut WorldState, tick: u64) -> Vec<u32> {
    let _ = world.grow_food(tick, FoodStreamKey::from_run_seed(5));
    let kept = world
        .food()
        .kept_fertile_cells(TYPE)
        .expect("the type recovered")
        .to_vec();
    assert_eq!(kept, world.fertile_cells(TYPE, tick), "tick {tick}");
    kept
}

#[test]
fn the_fertile_set_is_the_passable_fertile_cells() {
    let mut world = recovering_world(true);
    let kept = grow_and_check(&mut world, 0);
    let passable = world.passable_connectivity().passable_cells;
    assert!(
        !kept.is_empty() && (kept.len() as u64) < passable,
        "{} of {passable}",
        kept.len()
    );
}

#[test]
fn the_fertile_set_follows_the_fertility_toggle() {
    let mut world = recovering_world(true);
    let before = grow_and_check(&mut world, 0);
    world.reconfigure_food(recovering_food(false));
    let after = grow_and_check(&mut world, 1);
    assert_eq!(
        after.len() as u64,
        world.passable_connectivity().passable_cells
    );
    assert_ne!(before, after);
}

#[test]
fn the_fertile_set_follows_a_fertility_reseed() {
    let mut world = recovering_world(true);
    let before = grow_and_check(&mut world, 0);
    world.seed_fertility(WORLD_SEED + 1);
    assert_ne!(before, grow_and_check(&mut world, 1));
}

/// While annealing ramps the range up from one that maps every raw value
/// below 0.5 to a negative fertility, the blob flanks join the set.
#[test]
fn the_fertile_set_follows_the_annealed_range() {
    let mut world = recovering_world(true);
    let mut config = recovering_food(true);
    config.annealing = AnnealingConfig {
        enabled: true,
        ramp_ticks: 10,
        initial_min_fertility: -3.0,
        initial_max_fertility: 1.0,
    };
    world.reconfigure_food(config);
    let early = grow_and_check(&mut world, 0);
    let late = grow_and_check(&mut world, 10);
    assert!(
        early.len() < late.len(),
        "{} then {}",
        early.len(),
        late.len()
    );
}

/// A catalog change resizes the type storage and reseeds every grid; the
/// kept set is rebuilt, including for the type whose grid stays the same.
#[test]
fn the_fertile_set_follows_a_catalog_change() {
    let mut world = recovering_world(true);
    grow_and_check(&mut world, 0);
    let before = world.food().kept_fertile_key(TYPE);
    let mut config = recovering_food(true);
    config.types.push(FoodTypeConfig {
        initial_coverage: 0.0,
        ..FoodTypeConfig::default()
    });
    world.reconfigure_food(config);
    grow_and_check(&mut world, 1);
    assert_ne!(world.food().kept_fertile_key(TYPE), before);
}

#[test]
fn the_fertile_set_follows_the_paint_tool() {
    let mut world = recovering_world(false);
    let before = grow_and_check(&mut world, 0);
    let stroke = [PaintPoint { x: 15, y: 3 }];
    world.apply_paint_stroke(PaintTool::Barrier, 1, &stroke, 1.0);
    let walled = grow_and_check(&mut world, 1);
    assert_eq!(walled.len() + 9, before.len());
    world.apply_paint_stroke(PaintTool::EraseBarrier, 1, &stroke, 1.0);
    assert_eq!(grow_and_check(&mut world, 2), before);
}
