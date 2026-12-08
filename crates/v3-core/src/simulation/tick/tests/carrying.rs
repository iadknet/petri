//! T28.F01: carried food at removal (invariant 8) and at runtime
//! reconfiguration (invariant 9), each settled exactly once through its
//! owner operation.

use super::support::*;
use crate::config::{FoodTypeConfig, OrdinaryFoodTypeId};
use crate::creature::carry::Carried;
use crate::ledger::{DeathCause, MaterialFlow, MaterialFlows};

fn food(raw: u16, amount: f32) -> Carried {
    Carried::Food {
        type_idx: OrdinaryFoodTypeId::new(raw),
        amount,
    }
}

const PRIMARY: OrdinaryFoodTypeId = OrdinaryFoodTypeId::new(0);

/// The primary type's entry of a material row; an unbooked row reads 0.
fn at(row: &[f64]) -> f64 {
    row.first().copied().unwrap_or(0.0)
}

#[test]
fn removing_a_creature_with_empty_slots_moves_no_material() {
    let (mut sim, id) = make_sim_with_one_creature(10.0);
    let before = sim.stats.material_flows.clone();
    sim.remove_creature(id);
    assert_eq!(sim.stats.material_flows, before);
}

#[test]
fn a_death_drops_carried_food_on_the_cell_and_books_the_overflow() {
    let (mut sim, id) = make_sim_with_one_creature(10.0);
    let cell = sim.creatures[id].position;
    let max = sim.config.world.food.max_density;
    sim.world.set_food_type(cell, PRIMARY, max - 0.25);
    sim.creatures[id].carried.store(0, food(0, 0.75)).unwrap();
    sim.creatures[id].energy = 0.0;
    sim.creatures[id].pending_death_cause = Some(DeathCause::ActionMove);

    sim.remove_creature(id);

    let flows = &sim.stats.material_flows;
    assert!((at(flows.row(MaterialFlow::FoodDeathDropped)) - 0.25).abs() < 1e-6);
    assert!((at(flows.row(MaterialFlow::FoodDeathDropOverflow)) - 0.5).abs() < 1e-6);
    assert_eq!(at(flows.row(MaterialFlow::FoodRemovalDiscarded)), 0.0);
    assert!((sim.world.food_at_type(cell, PRIMARY) - max).abs() < 1e-6);
}

#[test]
fn an_administrative_removal_discards_carried_food() {
    let (mut sim, id) = make_sim_with_one_creature(10.0);
    let cell = sim.creatures[id].position;
    sim.creatures[id].carried.store(2, food(0, 0.5)).unwrap();

    sim.remove_creature(id);

    let flows = &sim.stats.material_flows;
    assert!((at(flows.row(MaterialFlow::FoodRemovalDiscarded)) - 0.5).abs() < 1e-6);
    assert_eq!(at(flows.row(MaterialFlow::FoodDeathDropped)), 0.0);
    assert_eq!(sim.world.food_at_type(cell, PRIMARY), 0.0);
}

#[test]
fn a_death_on_a_barrier_cell_overflows_its_whole_drop() {
    let (mut sim, id) = make_sim_with_one_creature(10.0);
    let cell = sim.creatures[id].position;
    sim.world.set_barrier(cell, true);
    sim.creatures[id].carried.store(1, food(0, 0.5)).unwrap();
    sim.creatures[id].energy = 0.0;

    sim.remove_creature(id);

    let flows = &sim.stats.material_flows;
    assert_eq!(at(flows.row(MaterialFlow::FoodDeathDropped)), 0.0);
    assert!((at(flows.row(MaterialFlow::FoodDeathDropOverflow)) - 0.5).abs() < 1e-6);
}

#[test]
fn reconfigure_installs_the_config_and_grows_the_material_rows_never_shrinking() {
    let (mut sim, _) = make_sim_with_one_creature(10.0);
    let mut grown = sim.config.clone();
    grown.world.food.types.push(FoodTypeConfig::default());
    grown.world.food.types.push(FoodTypeConfig::default());
    sim.reconfigure(grown.clone());
    assert_eq!(sim.config.world.food.types.len(), 3);
    assert_eq!(sim.world.food().food_type_count(), 3);
    let flows = &sim.stats.material_flows;
    assert_eq!(flows.row(MaterialFlow::FoodPickedUp).len(), 3);

    let mut shrunk = grown;
    shrunk.world.food.types.truncate(1);
    sim.reconfigure(shrunk);
    assert_eq!(sim.world.food().food_type_count(), 1);
    for row in crate::ledger::MaterialFlow::ALL {
        assert_eq!(sim.stats.material_flows.row(row).len(), 3, "{row:?}");
    }
}

#[test]
fn a_catalog_shrink_discards_carried_food_of_a_retired_type_only() {
    let (mut sim, id) = make_sim_with_one_creature(10.0);
    let mut grown = sim.config.clone();
    grown.world.food.types.push(FoodTypeConfig::default());
    sim.reconfigure(grown.clone());
    sim.creatures[id].carried.store(0, food(0, 0.5)).unwrap();
    sim.creatures[id].carried.store(3, food(1, 0.25)).unwrap();

    let mut shrunk = grown;
    shrunk.world.food.types.truncate(1);
    sim.reconfigure(shrunk);

    let carried = &sim.creatures[id].carried;
    assert_eq!(carried.get(0), Some(food(0, 0.5)));
    assert_eq!(carried.get(3), None);
    let flows: &MaterialFlows = &sim.stats.material_flows;
    assert_eq!(
        flows.row(MaterialFlow::FoodReconfigureDiscarded),
        [0.0, 0.25]
    );
}

#[test]
fn a_lowered_max_density_leaves_carried_food_as_it_is() {
    let (mut sim, id) = make_sim_with_one_creature(10.0);
    sim.creatures[id].carried.store(0, food(0, 0.75)).unwrap();
    let mut lowered = sim.config.clone();
    lowered.world.food.max_density = 0.5;
    sim.reconfigure(lowered);
    assert_eq!(sim.creatures[id].carried.get(0), Some(food(0, 0.75)));
    assert_eq!(
        at(sim
            .stats
            .material_flows
            .row(MaterialFlow::FoodReconfigureDiscarded)),
        0.0
    );
}
