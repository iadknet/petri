//! `assemble_full_sensor_inputs` (T11.F26 recorded contexts) assembles typed
//! local food and extended perception for every creature, whatever its
//! genome reads, exactly as production does for a genome that reads them.

use super::super::{assemble_full_sensor_inputs, assemble_sensor_inputs};
use super::support::{small_config, vm_raw_program_genome};
use crate::config::OrdinaryFoodTypeId;
use crate::contracts::{InputReference, WorldInputKey};
use crate::genome::sensor_analysis::perception_requirements;
use crate::genome::CreatureGenome;
use crate::simulation::seeding::seed_simulation_with_founder_genomes;
use crate::simulation::Simulation;

/// A seeded world whose founders are all built from `genome`, so every
/// birth cache (the perception requirements among them) matches it.
fn world_with(genome: &CreatureGenome) -> Simulation {
    seed_simulation_with_founder_genomes(small_config(), 5, |_, founder| {
        *founder = genome.clone();
    })
}

fn genome_uses_extended_perception(genome: &CreatureGenome) -> bool {
    perception_requirements(genome).extended_perception
}

fn genome_uses_typed_local_food(genome: &CreatureGenome) -> bool {
    perception_requirements(genome).typed_local_food
}

#[test]
fn full_assembly_matches_production_for_a_genome_reading_every_input() {
    // The donor reads neither typed local food nor extended perception.
    let donor = vm_raw_program_genome(Vec::new());
    assert!(!genome_uses_extended_perception(&donor));
    assert!(!genome_uses_typed_local_food(&donor));
    let mut reader = vm_raw_program_genome(Vec::new());
    *reader.node_mut(0).unwrap().input_refs_mut() = vec![
        InputReference::World(WorldInputKey::AreaBarrierSummary),
        InputReference::World(WorldInputKey::NeighborFoodRing {
            type_idx: OrdinaryFoodTypeId::new(1),
        }),
    ];
    assert!(genome_uses_extended_perception(&reader));
    assert!(genome_uses_typed_local_food(&reader));

    let donors = world_with(&donor);
    let mut ids: Vec<_> = donors.creatures.keys().collect();
    ids.sort();
    let full = assemble_full_sensor_inputs(&donors, &ids);
    assert_eq!(full, assemble_sensor_inputs(&world_with(&reader), &ids));
    assert_ne!(full, assemble_sensor_inputs(&donors, &ids));
}

#[test]
fn an_added_sensor_triggers_native_declaration_driven_sensor_assembly() {
    use crate::contracts::NodeId;
    use crate::genome::cgp::test_support::add_first_plan_sensor;
    use crate::genome::cgp::CgpGraphBackendDef;
    use crate::genome::{BackendDef, NodeGenome};
    let parent = CreatureGenome::new(
        NodeId::new(0),
        vec![NodeGenome::new(
            NodeId::new(0),
            vec![],
            BackendDef::Graph(CgpGraphBackendDef::new_with_fixed_outputs()),
            vec![],
        )],
        crate::creature::founder::default_founder_body(),
    );
    for (key, extended, typed) in [
        (
            WorldInputKey::area_food_summary(OrdinaryFoodTypeId::new(0)),
            true,
            false,
        ),
        (
            WorldInputKey::food_here(OrdinaryFoodTypeId::new(1)),
            false,
            true,
        ),
        (
            WorldInputKey::neighbor_food_ring(OrdinaryFoodTypeId::new(0)),
            false,
            true,
        ),
    ] {
        let mut child = parent.clone();
        add_first_plan_sensor(child.node_mut(0).unwrap(), InputReference::World(key));
        assert_eq!(genome_uses_extended_perception(&child), extended);
        assert_eq!(genome_uses_typed_local_food(&child), typed);
        let donors = world_with(&parent);
        let readers = world_with(&child);
        let mut ids: Vec<_> = donors.creatures.keys().collect();
        ids.sort();
        let before = assemble_sensor_inputs(&donors, &ids);
        let after = assemble_sensor_inputs(&readers, &ids);
        let full = assemble_full_sensor_inputs(&readers, &ids);
        assert_eq!(after.len(), ids.len());
        if extended {
            assert!(after
                .iter()
                .zip(&full)
                .all(|(a, b)| a.1.perception == b.1.perception));
            assert!(after
                .iter()
                .zip(&before)
                .any(|(a, b)| a.1.perception != b.1.perception));
        }
        if typed {
            assert!(after
                .iter()
                .zip(&full)
                .all(|(a, b)| a.1.typed_local_food == b.1.typed_local_food));
            assert!(after
                .iter()
                .zip(&before)
                .any(|(a, b)| a.1.typed_local_food != b.1.typed_local_food));
        }
    }
}
