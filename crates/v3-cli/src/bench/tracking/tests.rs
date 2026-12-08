use super::*;
use crate::bench::indicators::lineage_diversity;
use crate::bench::profiles::build_config;
use crate::bench::schema::{AttributeChangesByBroadcast, OperatorFunnel};
use crate::bench::tests::small_profile;
use crate::UNDEFINED;
use proptest::prelude::*;
use v3_core::config::SimulationConfig;
use v3_core::contracts::{Position, WorldInputKey};
use v3_core::creature::action_log::ActionType;
use v3_core::mutation::graph::GraphOperator;
use v3_core::mutation::topology::TopologyOperator;
use v3_core::neighborhood::occupancy::OCCUPANCY_CELL_COUNT;
use v3_core::simulation::seed_simulation;
use v3_core::simulation::seeding::seed_simulation_with_founder_genomes;

#[test]
fn cognition_tracking_transfers_every_terminal_counter_and_preserves_absence() {
    let mut sim = seed_simulation(SimulationConfig::default(), 7);
    sim.stats.plasticity_updates_total = 19;
    sim.stats.plasticity_changes_total = 7;
    sim.stats.hebbian_updates_total = 8;
    sim.stats.hebbian_changes_total = 2;
    sim.stats.reward_modulated_updates_total = 11;
    sim.stats.reward_modulated_changes_total = 5;
    sim.stats.shared_memory_writes_changed_total = 23;
    let terminal = WorldTracking::observe(&sim).with_transferred_counters(&sim);
    let value = serde_json::to_value(&terminal).unwrap();
    assert_eq!(
        value["cognition"],
        serde_json::json!({
            "plasticity_updates_total": 19, "plasticity_changes_total": 7,
            "hebbian_updates_total": 8, "hebbian_changes_total": 2,
            "reward_modulated_updates_total": 11, "reward_modulated_changes_total": 5,
            "shared_memory_writes_changed_total": 23,
        })
    );
    let round_trip: WorldTracking = serde_json::from_value(value).unwrap();
    assert_eq!(terminal, round_trip);
    assert!(WorldTracking::observe(&sim).cognition.is_none());
    let historical: WorldTracking = serde_json::from_str("{}").unwrap();
    assert!(historical.cognition.is_none());
    assert!(serde_json::to_value(historical)
        .unwrap()
        .get("cognition")
        .is_none());
}

/// A stand-in census of a one-food-type world: the whole key universe is
/// present, `FoodHere:0` is referenced by every living creature, and the
/// stateful counts are a fixed share of the population. An empty
/// population makes every row a true `0`, exactly as
/// `SensorCensus::observe` does.
fn census_for(population: u64) -> SensorCensus {
    use v3_core::config::OrdinaryFoodTypeId;
    let food_here = WorldInputKey::food_here(OrdinaryFoodTypeId::new(0));
    SensorCensus {
        world_inputs: WorldInputKey::universe([OrdinaryFoodTypeId::new(0)])
            .into_iter()
            .map(|key| WorldInputCensusRow {
                key: key.as_key(),
                creatures: if key == food_here { population } else { 0 },
                read: Some(if key == food_here { population } else { 0 }),
            })
            .collect(),
        decision_inputs: DecisionInputKey::ALL
            .into_iter()
            .map(|key| DecisionInputCensusRow {
                key: key.as_key().to_string(),
                creatures: 0,
            })
            .collect(),
        creatures_reading_shared_memory: population / 2,
        creatures_with_stateful_node: population / 4,
        creatures_with_any_stateful_read: population / 2,
    }
}

/// A stand-in occupancy grid: the whole `population` standing in the first
/// cell as one clade, every other cell a true zero. An empty population
/// makes the whole grid zero, exactly as `OccupancyGrid::observe` does.
fn grid_for(population: u64) -> OccupancyGrid {
    let mut population_cells = vec![0; OCCUPANCY_CELL_COUNT];
    let mut clade_cells = vec![0; OCCUPANCY_CELL_COUNT];
    population_cells[0] = population;
    clade_cells[0] = u64::from(population > 0);
    OccupancyGrid {
        cells_x: OCCUPANCY_CELLS_PER_AXIS,
        cells_y: OCCUPANCY_CELLS_PER_AXIS,
        population: population_cells,
        distinct_clades: clade_cells,
    }
}

/// A `bundles` block keyed to `tick`: no bundles, one creation traceable
/// to the tick (T25.F11).
fn bundles_for(tick: u64) -> crate::bench::bundles::Bundles {
    let mut creations = v3_core::mutation::event::BundleCreations::ZERO;
    for _ in 0..tick {
        creations.record(
            v3_core::genome::cgp::Wiring::Plain {
                sink: v3_core::contracts::votes::VoteSink::Eat,
            },
            v3_core::mutation::event::CreationForm::Uniform,
        );
    }
    let created = std::collections::HashMap::from([(
        v3_core::mutation::MutationOperator::Graph(GraphOperator::AddBundleLive),
        creations,
    )]);
    crate::bench::bundles::Bundles::census(std::iter::empty(), &created)
}

/// A plasticity census of `population` creatures carrying no plastic edge:
/// every row present at zero (T25.F06).
fn plasticity_for(population: u64) -> PlasticityCensusBlock {
    let row = |learning: &str, surface: &str| PlasticEdgeRow {
        learning: learning.to_owned(),
        surface: surface.to_owned(),
        edges: 0,
        drift_sum: six(0.0),
        at_clamp: 0,
    };
    let keys = |keys: &[&str]| {
        keys.iter()
            .map(|key| PlasticKeyRow {
                key: (*key).to_owned(),
                edges: 0,
            })
            .collect()
    };
    PlasticityCensusBlock {
        creatures: population,
        carriers: 0,
        edges: vec![
            row("hebbian", "compute"),
            row("hebbian", "sink"),
            row("reward_modulated", "compute"),
            row("reward_modulated", "sink"),
        ],
        edges_by_rule: keys(&["classic", "oja", "anti_hebb", "covariance"]),
        edges_by_inheritance: keys(&["darwinian", "lamarckian"]),
        edges_by_source: keys(&["lone", "own", "member_default"]),
        scales: ["darwinian", "lamarckian"]
            .iter()
            .map(|inheritance| LearnedScaleRow {
                inheritance: (*inheritance).to_owned(),
                scales: 0,
                drift_sum: six(0.0),
                at_bound: 0,
            })
            .collect(),
        edges_by_retention: retention_rows(),
        scales_by_retention: retention_rows(),
        edges_by_reward_source: REWARD_SOURCES
            .iter()
            .flat_map(|reward_source| {
                ["compute", "sink"].map(|surface| RewardSourceEdgeRow {
                    reward_source: (*reward_source).to_owned(),
                    surface: surface.to_owned(),
                    edges: 0,
                })
            })
            .collect(),
        scales_by_reward_source: REWARD_SOURCES
            .iter()
            .map(|reward_source| RewardSourceScaleRow {
                reward_source: (*reward_source).to_owned(),
                scales: 0,
            })
            .collect(),
    }
}

/// The `petri.plasticity_reward_source` keys (T31.F01).
const REWARD_SOURCES: [&str; 4] = [
    "energy_delta",
    "action_success",
    "damage_delta",
    "offspring_success",
];

/// A census block stored before T31.F01 carries no reward-source rows and
/// still reads, with both empty; a current block writes 8 edge rows (channel
/// by surface) and 4 scale rows.
#[test]
fn a_census_block_without_reward_source_rows_still_reads() {
    let block = plasticity_for(3);
    let mut value = serde_json::to_value(&block).unwrap();
    assert_eq!(value["edges_by_reward_source"].as_array().unwrap().len(), 8);
    assert_eq!(
        value["edges_by_reward_source"][3],
        serde_json::json!({"reward_source": "action_success", "surface": "sink", "edges": 0})
    );
    assert_eq!(
        value["scales_by_reward_source"],
        serde_json::json!([
            {"reward_source": "energy_delta", "scales": 0},
            {"reward_source": "action_success", "scales": 0},
            {"reward_source": "damage_delta", "scales": 0},
            {"reward_source": "offspring_success", "scales": 0},
        ])
    );
    let object = value.as_object_mut().unwrap();
    object.remove("edges_by_reward_source");
    object.remove("scales_by_reward_source");
    let stored: PlasticityCensusBlock = serde_json::from_value(value).unwrap();
    assert!(stored.edges_by_reward_source.is_empty() && stored.scales_by_reward_source.is_empty());
}

/// The five retention rows at zero (T25.F09).
fn retention_rows() -> Vec<RetentionRow> {
    ["none", "1e-3", "1e-2", "1e-1", "1"]
        .iter()
        .map(|key| RetentionRow {
            key: (*key).to_owned(),
            count: 0,
            initialized: 0,
            drift_sum: six(0.0),
            at_bound: 0,
        })
        .collect()
}

/// A census block stored before T25.F09 carries no retention rows and still
/// reads, with both empty; a current block writes all five of each.
#[test]
fn a_census_block_without_retention_rows_still_reads() {
    let block = plasticity_for(3);
    let mut value = serde_json::to_value(&block).unwrap();
    assert_eq!(value["edges_by_retention"].as_array().unwrap().len(), 5);
    assert_eq!(
        value["scales_by_retention"][2],
        serde_json::json!({"key": "1e-2", "count": 0, "initialized": 0, "drift_sum": "0.000000", "at_bound": 0})
    );
    let object = value.as_object_mut().unwrap();
    object.remove("edges_by_retention");
    object.remove("scales_by_retention");
    let stored: PlasticityCensusBlock = serde_json::from_value(value).unwrap();
    assert!(stored.edges_by_retention.is_empty() && stored.scales_by_retention.is_empty());
}

/// The blocks `SampleBlocks::observe` produces for an empty population: no
/// means, no surviving clade, undefined entropy, all-zero censuses and grid,
/// and no bundle or trait distribution.
fn empty_blocks() -> SampleBlocks {
    SampleBlocks {
        mean_energy: None,
        mean_genome_size: None,
        mean_mesh_nodes: None,
        mean_generation: None,
        mean_wired_sinks: None,
        surviving_founder_clade_count: Some(0),
        shannon_entropy_nats: Some(UNDEFINED.to_string()),
        sensor_census: Some(census_for(0)),
        occupancy_grid: Some(grid_for(0)),
        bundles: None,
        plasticity_census: Some(plasticity_for(0)),
        capacity: None,
        shares: None,
        body: None,
        barrier_cells: Some(0),
        construction_counts: Some(ConstructionCounts::default()),
        signals: None,
    }
}

/// A body block of three founder-coloured creatures of distinct tags.
fn body_block() -> crate::bench::body::BodyBlock {
    crate::bench::body::BodyBlock {
        distinct_colours: 1,
        founder_colour_fraction: six(1.0),
        rgb_spread: six(0.0),
        rgb_distance_from_founder: six(0.0),
        distinct_kin_tags: 3,
        kin_hamming_within_clade: None,
        kin_hamming_across_clades: Some(six(16.0)),
        memory_provisioning_bit_frequency: std::array::from_fn(|_| six(1.0)),
        memory_uptake_bit_frequency: std::array::from_fn(|_| six(1.0)),
    }
}

/// A signals block of one writer on channel 0 holding 0.5.
fn signals_block() -> crate::bench::signals::SignalsBlock {
    crate::bench::signals::SignalsBlock {
        version: "signals-v1".to_owned(),
        creatures: 2,
        channels: (0u8..8)
            .map(|channel| crate::bench::signals::SignalChannelRow {
                channel,
                writers: u64::from(channel == 0),
                nonzero: u64::from(channel == 0),
                mean: six(if channel == 0 { 0.25 } else { 0.0 }),
                variance: six(if channel == 0 { 0.0625 } else { 0.0 }),
                writes: if channel == 0 { 7 } else { 0 },
            })
            .collect(),
    }
}

/// A shares block both of whose distributions read `value`.
fn shares_block(value: f64) -> crate::bench::capacity::ShareDistributions {
    crate::bench::capacity::ShareDistributions {
        steal_share: capacity_block(value),
        give_share: capacity_block(value),
    }
}

/// A capacity block every statistic of which reads `value`.
fn capacity_block(value: f64) -> crate::bench::capacity::CapacityDistribution {
    crate::bench::capacity::CapacityDistribution {
        min: six(value),
        p10: six(value),
        median: six(value),
        p90: six(value),
        max: six(value),
        mean: six(value),
        at_min_fraction: six(0.0),
        at_max_fraction: six(0.0),
    }
}

/// The blocks a living tick stands in with: values keyed to the tick so a
/// sample can be traced back to the tick it was taken on, at mean energy
/// `energy`. An empty population reads [`empty_blocks`], exactly as
/// `SampleBlocks::observe` does.
fn blocks_for(tick: u64, population: u64, energy: f64) -> SampleBlocks {
    if population == 0 {
        return empty_blocks();
    }
    SampleBlocks {
        mean_energy: Some(six(energy)),
        mean_genome_size: Some(six(tick as f64)),
        mean_mesh_nodes: Some(six(tick as f64 * 2.0)),
        mean_generation: Some(six(tick as f64 * 3.0)),
        mean_wired_sinks: Some(six(tick as f64 * 5.0)),
        surviving_founder_clade_count: Some(population),
        shannon_entropy_nats: Some(six(tick as f64 / 4.0)),
        sensor_census: Some(census_for(population)),
        occupancy_grid: Some(grid_for(population)),
        bundles: Some(bundles_for(tick)),
        plasticity_census: Some(plasticity_for(population)),
        capacity: Some(capacity_block(tick as f64)),
        shares: Some(shares_block(tick as f64 / 1000.0)),
        body: Some(body_block()),
        barrier_cells: None,
        construction_counts: None,
        signals: Some(signals_block()),
    }
}

/// Feed the accumulator one observation per tick from a population
/// series (index 0 is tick 1), with a constant mean creature energy, a
/// cumulative birth count equal to the tick, and [`blocks_for`].
fn observe_series(
    horizon: u64,
    seeded_population: u64,
    populations: &[u64],
    energy: f64,
) -> PopulationPersistenceSeed {
    let mut accumulator = PersistenceAccumulator::new(horizon, seeded_population);
    for (index, &population) in populations.iter().enumerate() {
        let tick = index as u64 + 1;
        accumulator.observe(
            tick,
            population,
            tick,
            || blocks_for(tick, population, energy),
            WorldTracking::default,
        );
    }
    accumulator.finish(7)
}

#[test]
fn peak_records_the_maximum_population_and_the_first_tick_reaching_it() {
    let summary = observe_series(8, 10, &[12, 20, 15, 20, 18, 9, 9, 9], 1.0);

    assert_eq!(summary.peak_population, 20);
    assert_eq!(summary.peak_tick, 2, "the first tick at the peak wins");
    assert_eq!(summary.minimum_population, 9);
}

#[test]
fn seeding_population_is_the_peak_when_no_tick_exceeds_it() {
    let summary = observe_series(4, 50, &[40, 30, 20, 10], 1.0);

    assert_eq!(summary.peak_population, 50);
    assert_eq!(summary.peak_tick, 0, "tick 0 is the founder population");
}

#[test]
fn plateau_is_null_when_the_run_goes_extinct_before_the_window() {
    // Horizon 100: the plateau window is ticks 76..=100. Extinction at
    // tick 3 means no observation ever lands in the window.
    let summary = observe_series(100, 4, &[3, 1, 0], 1.0);

    assert_eq!(summary.extinction_tick, Some(3));
    assert_eq!(summary.plateau_population, None);
    assert_eq!(summary.final_population, 0);
}

#[test]
fn plateau_averages_only_the_ticks_executed_inside_a_partial_window() {
    // Horizon 8: the window is the ticks strictly after 6, so 7 and 8.
    // The run goes extinct at tick 8, so the window holds 10 and 0.
    let summary = observe_series(8, 4, &[4, 4, 4, 4, 4, 4, 10, 0], 1.0);

    assert_eq!(summary.extinction_tick, Some(8));
    assert_eq!(summary.plateau_population.as_deref(), Some("5.000000"));
}

#[test]
fn mean_energy_is_null_at_extinction_and_the_final_value_otherwise() {
    let extinct = observe_series(4, 4, &[4, 2, 0], 2.5);
    assert_eq!(extinct.mean_energy, None);
    assert_eq!(
        extinct
            .samples
            .last()
            .expect("the extinction tick is sampled")
            .blocks
            .mean_energy,
        None
    );

    let survived = observe_series(4, 4, &[4, 4, 4, 4], 2.5);
    assert_eq!(survived.mean_energy.as_deref(), Some("2.500000"));
}

#[test]
fn every_checkpoint_carries_the_population_blocks_of_its_own_tick() {
    let populations = [6_u64; 250];
    let summary = observe_series(250, 6, &populations, 1.0);

    assert_eq!(
        summary.samples.iter().map(|s| s.tick).collect::<Vec<_>>(),
        vec![100, 200, 250]
    );
    for sample in &summary.samples {
        assert_eq!(
            sample.blocks,
            blocks_for(sample.tick, sample.population, 1.0),
            "tick {}",
            sample.tick
        );
    }
}

/// The census reaches every checkpoint of a real `run_one_seed` loop, and
/// the horizon checkpoint equals a census computed independently from an
/// oracle re-run of the same seed. The founder population is Graph-backend
/// and wires its world inputs to output sinks, so a VM-only or
/// compute-node-only census would report `FoodHere:0` as zero here.
/// Each stateful split sums one per qualifying creature over the whole
/// population, separately from the other two. A real run reaches the
/// shared-memory split but carries no stateful compute node, so the
/// population here is built to hold one creature of each kind.
#[test]
fn each_stateful_split_counts_the_creatures_that_qualify_for_it() {
    use v3_core::contracts::NodeId;
    use v3_core::genome::cgp::{
        CgpGraphBackendDef, ComputeNode, ComputeNodeKind, GraphEdge, GraphSource, OutputSinkKind,
    };
    use v3_core::genome::{BackendDef, CreatureGenome, NodeGenome};

    // Arrange: three creatures — one reads a shared-memory slot, one holds
    // a live stateful compute node, one reads neither.
    fn graph_genome(graph: CgpGraphBackendDef) -> CreatureGenome {
        CreatureGenome::new(
            NodeId::new(0),
            vec![NodeGenome::new(
                NodeId::new(0),
                vec![],
                BackendDef::Graph(graph),
                vec![],
            )],
            v3_core::creature::founder::default_founder_body(),
        )
    }
    fn sink(source: GraphSource) -> Vec<GraphEdge> {
        vec![GraphEdge::new(source, 1.0)]
    }
    let inert = CgpGraphBackendDef::new_with_fixed_outputs()
        .with_compute_nodes(vec![ComputeNode::new(
            ComputeNodeKind::Constant(0.0),
            vec![],
        )])
        .with_sink_inputs(
            OutputSinkKind::CustomOutput(0),
            sink(GraphSource::ComputeNode(0)),
        );
    let mut shared_memory_reader = inert.clone();
    shared_memory_reader = shared_memory_reader.with_sink_inputs(
        OutputSinkKind::CustomOutput(0),
        sink(GraphSource::SharedMemory {
            slot: 0,
            previous: false,
        }),
    );
    let mut stateful_node_holder = inert.clone();
    stateful_node_holder.set_compute_kind(0, ComputeNodeKind::DecayIntegrator(0.5));

    let mut config = SimulationConfig::default();
    config.population.initial_creatures = 3;
    let genomes = [shared_memory_reader, stateful_node_holder, inert].map(graph_genome);
    let sim = seed_simulation_with_founder_genomes(config, 11, |index, genome| {
        *genome = genomes[index].clone();
    });
    assert_eq!(sim.creatures.len(), 3);
    assert!(sim.creatures.values().all(|c| c.reachable_nodes() == [0]));

    // Act
    let census = SensorCensus::observe(&sim);

    // Assert: one creature per split, and the combined count is the union.
    assert_eq!(census.creatures_reading_shared_memory, 1);
    assert_eq!(census.creatures_with_stateful_node, 1);
    assert_eq!(census.creatures_with_any_stateful_read, 2);
}

/// At extinction the three means and the entropy report absence, never
/// zero; the clade count is a true `0`.
#[test]
fn the_extinction_checkpoint_reports_absent_means_and_a_zero_clade_count() {
    let extinct = observe_series(4, 4, &[4, 2, 0], 2.5);
    let last = extinct
        .samples
        .last()
        .expect("the extinction tick is sampled");

    assert_eq!(last.population, 0);
    assert_eq!(last.blocks.mean_genome_size, None);
    assert_eq!(last.blocks.mean_mesh_nodes, None);
    assert_eq!(last.blocks.mean_generation, None);
    assert_eq!(last.blocks.surviving_founder_clade_count, Some(0));
    assert_eq!(last.blocks.shannon_entropy_nats.as_deref(), Some(UNDEFINED));

    let census = last
        .blocks
        .sensor_census
        .as_ref()
        .expect("a census of an empty population is zero, not unmeasured");
    assert!(
        census.world_inputs.iter().all(|row| row.creatures == 0),
        "every key universe row is a true zero: {census:?}"
    );
    assert!(!census.world_inputs.is_empty());
    assert_eq!(
        census
            .decision_inputs
            .iter()
            .map(|row| (row.key.as_str(), row.creatures))
            .collect::<Vec<_>>(),
        DecisionInputKey::ALL.map(|key| (key.as_key(), 0)).to_vec(),
        "the five decision rows are present and zero"
    );
    assert_eq!(census.creatures_reading_shared_memory, 0);
    assert_eq!(census.creatures_with_stateful_node, 0);
    assert_eq!(census.creatures_with_any_stateful_read, 0);

    let grid = last
        .blocks
        .occupancy_grid
        .as_ref()
        .expect("the grid of an empty population is zero, not unmeasured");
    assert_eq!(grid.cells_x, OCCUPANCY_CELLS_PER_AXIS);
    assert_eq!(grid.cells_y, OCCUPANCY_CELLS_PER_AXIS);
    assert_eq!(grid.population.len(), OCCUPANCY_CELL_COUNT);
    assert_eq!(grid.distinct_clades.len(), OCCUPANCY_CELL_COUNT);
    assert!(grid.population.iter().all(|&count| count == 0));
    assert!(grid.distinct_clades.iter().all(|&count| count == 0));
}

/// `OccupancyGrid::observe` reads the living population's positions and
/// lineage ids against the world's own extent: two clades in different
/// parts of the world occupy different cells, and two clades in one part
/// share a cell.
#[test]
fn the_observed_grid_separates_clades_by_where_they_stand() {
    let mut config = SimulationConfig::default();
    config.world.width = 160;
    config.world.height = 160;
    config.population.initial_creatures = 4;
    let mut sim = seed_simulation(config, 42);
    let ids: Vec<_> = sim.creatures.keys().collect();
    assert_eq!(ids.len(), 4);

    // Two clades in the top-left cell, and the same two clades again in
    // the cell one row down and one column right.
    for (id, (position, lineage_id)) in ids.iter().zip([
        (Position::new(0, 0), 1),
        (Position::new(9, 9), 2),
        (Position::new(10, 10), 1),
        (Position::new(19, 19), 2),
    ]) {
        sim.creatures[*id].position = position;
        sim.creatures[*id].lineage_id = lineage_id;
    }

    let grid = OccupancyGrid::observe(&sim);

    assert_eq!(grid.cells_x, OCCUPANCY_CELLS_PER_AXIS);
    assert_eq!(grid.cells_y, OCCUPANCY_CELLS_PER_AXIS);
    assert_eq!(grid.population[0], 2);
    assert_eq!(grid.distinct_clades[0], 2);
    // Row-major: the cell at (1, 1) is index 17.
    assert_eq!(grid.population[17], 2);
    assert_eq!(grid.distinct_clades[17], 2);
    assert_eq!(grid.population.iter().sum::<u64>(), 4);
    assert_eq!(grid.distinct_clades.iter().sum::<u64>(), 4);
}

#[test]
fn sample_blocks_average_the_living_population_and_count_its_clades() {
    let mut config = SimulationConfig::default();
    config.world.width = 32;
    config.world.height = 32;
    config.population.initial_creatures = 4;
    let sim = seed_simulation(config, 42);
    assert_eq!(sim.creatures.len(), 4);

    let expected_genome_size =
        f64::from(sim.creatures.values().map(|c| c.genome_size()).sum::<u32>()) / 4.0;
    let blocks = SampleBlocks::observe(&sim);
    assert_eq!(blocks.mean_genome_size, Some(six(expected_genome_size)));
    assert_eq!(blocks.mean_mesh_nodes, Some(six(2.0)));
    assert_eq!(blocks.mean_generation, Some(six(0.0)));
    // Every founder is its own clade, so the distribution is uniform and
    // the entropy is ln(4).
    assert_eq!(blocks.surviving_founder_clade_count, Some(4));
    assert_eq!(blocks.shannon_entropy_nats, Some(six(4.0_f64.ln())));
    assert_eq!(
        blocks.shannon_entropy_nats,
        Some(
            lineage_diversity(42, sim.creatures.values().map(|c| c.lineage_id))
                .shannon_entropy_nats
        ),
        "the checkpoint reading and the terminal reading share one computation"
    );
}

proptest! {
    /// The optional blocks survive a JSON round trip beside the flattened
    /// tracking block, and a wire form without them reads them as absent
    /// rather than as zero.
    #[test]
    fn persistence_sample_blocks_survive_a_json_round_trip(
        mean_genome_size in proptest::option::of(0.0f64..1e6),
        mean_mesh_nodes in proptest::option::of(0.0f64..1e6),
        mean_generation in proptest::option::of(0.0f64..1e6),
        mean_wired_sinks in proptest::option::of(0.0f64..1e3),
        surviving_founder_clade_count in proptest::option::of(0u64..10_000),
        shannon_entropy_nats in proptest::option::of(0.0f64..20.0),
        population in 0u64..1000,
    ) {
        let sample = PersistenceSample {
            tick: 100,
            population,
            births_total: 7,
            blocks: SampleBlocks {
                mean_energy: None,
                mean_genome_size: mean_genome_size.map(six),
                mean_mesh_nodes: mean_mesh_nodes.map(six),
                mean_generation: mean_generation.map(six),
                mean_wired_sinks: mean_wired_sinks.map(six),
                surviving_founder_clade_count,
                shannon_entropy_nats: shannon_entropy_nats.map(six),
                sensor_census: Some(census_for(population)),
                occupancy_grid: Some(grid_for(population)),
                bundles: None,
                plasticity_census: Some(plasticity_for(population)),
                capacity: (population > 0).then(|| capacity_block(population as f64)),
                shares: (population > 0).then(|| shares_block(population as f64 / 1000.0)),
                body: (population > 0).then(body_block),
                barrier_cells: None,
                construction_counts: None,
                signals: (population > 0).then(signals_block),
            },
            tracking: WorldTracking::default(),
        };

        let wire = serde_json::to_string(&sample).expect("serializable");
        let decoded: PersistenceSample =
            serde_json::from_str(&wire).expect("deserializable");
        prop_assert_eq!(decoded.population, sample.population);
        prop_assert_eq!(decoded.births_total, sample.births_total);
        prop_assert_eq!(&decoded.blocks, &sample.blocks);
        prop_assert_eq!(&decoded.tracking, &sample.tracking);

        let mut stripped: serde_json::Value =
            serde_json::from_str(&wire).expect("an object on the wire");
        let object = stripped.as_object_mut().expect("an object on the wire");
        for key in [
            "mean_genome_size",
            "mean_mesh_nodes",
            "mean_generation",
            "mean_wired_sinks",
            "surviving_founder_clade_count",
            "shannon_entropy_nats",
            "sensor_census",
            "occupancy_grid",
            "plasticity_census",
            "capacity",
            "shares",
            "body",
            "signals",
        ] {
            object.remove(key);
        }
        let historical: PersistenceSample =
            serde_json::from_value(stripped).expect("a historical sample must parse");
        prop_assert_eq!(
            historical.blocks,
            SampleBlocks {
                mean_energy: None,
                mean_genome_size: None,
                mean_mesh_nodes: None,
                mean_generation: None,
                mean_wired_sinks: None,
                surviving_founder_clade_count: None,
                shannon_entropy_nats: None,
                sensor_census: None,
                occupancy_grid: None,
                bundles: None,
                plasticity_census: None,
                capacity: None,
                shares: None,
                body: None,
                barrier_cells: None,
                construction_counts: None,
                signals: None,
            }
        );
    }
}

#[test]
fn sample_blocks_of_an_empty_population_are_absent_means_and_undefined_entropy() {
    let mut config = SimulationConfig::default();
    config.world.width = 32;
    config.world.height = 32;
    config.population.initial_creatures = 0;
    let sim = seed_simulation(config, 42);
    assert_eq!(sim.creatures.len(), 0);

    assert_eq!(SampleBlocks::observe(&sim), empty_blocks());
}

#[test]
fn samples_cover_every_hundredth_tick_plus_a_deduplicated_final_tick() {
    let populations = [5_u64; 250];
    let summary = observe_series(250, 5, &populations, 1.0);

    let ticks: Vec<u64> = summary.samples.iter().map(|s| s.tick).collect();
    assert_eq!(ticks, vec![100, 200, 250], "tick 0 is never sampled");
    assert_eq!(summary.samples[0].births_total, 100);

    // A horizon that is itself a multiple of the cadence yields one
    // sample for the final tick, not two.
    let exact = observe_series(200, 5, &populations[..200], 1.0);
    let exact_ticks: Vec<u64> = exact.samples.iter().map(|s| s.tick).collect();
    assert_eq!(exact_ticks, vec![100, 200]);
}

#[test]
fn a_horizon_with_no_executed_ticks_reports_the_seeded_population() {
    let summary = observe_series(0, 6, &[], 1.0);

    assert_eq!(summary.peak_population, 6);
    assert_eq!(summary.final_population, 6);
    assert_eq!(summary.plateau_population, None);
    assert_eq!(summary.mean_energy, None);
    assert!(summary.samples.is_empty());
}

#[test]
fn reproductive_success_report_transfers_all_twelve_integers_and_stable_keys() {
    use v3_core::simulation::reproductive_success::ReproductiveSuccessTotals;
    let mut sim = seed_simulation(SimulationConfig::default(), 7);
    let rows = [
        (1, 2, 3),
        (4, 5, 6),
        (7, 8, 9),
        (10, 11, 9_007_199_254_740_993),
    ];
    for (destination, (creatures, offspring, age)) in sim
        .stats
        .reproductive_success_by_cognitive_class
        .by_class
        .iter_mut()
        .zip(rows)
    {
        *destination = ReproductiveSuccessTotals {
            creatures_observed_total: creatures,
            offspring_spawned_sum: offspring,
            survival_ticks_sum: age,
        };
    }
    let terminal = WorldTracking::observe(&sim).with_transferred_counters(&sim);
    let block = terminal
        .reproductive_success_by_cognitive_class
        .as_ref()
        .unwrap();
    assert_eq!(
        block.definition,
        "reproductive-success-by-cognitive-class-v1"
    );
    assert_eq!(
        block
            .by_class
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["none", "plasticity", "shared_memory", "stateful"]
    );
    let wire = serde_json::to_value(block).unwrap();
    assert_eq!(wire.as_object().unwrap().len(), 2);
    for (key, (creatures, offspring, age)) in ["plasticity", "stateful", "shared_memory", "none"]
        .into_iter()
        .zip(rows)
    {
        assert_eq!(
            wire["by_class"][key],
            serde_json::json!({
                "creatures_observed_total": creatures,
                "offspring_spawned_sum": offspring,
                "survival_ticks_sum": age,
            })
        );
    }
    let round_trip: WorldTracking =
        serde_json::from_value(serde_json::to_value(&terminal).unwrap()).unwrap();
    assert_eq!(round_trip, terminal);
}

#[test]
fn reproductive_success_report_keeps_all_empty_cohorts_as_integer_zeros() {
    let sim = seed_simulation(SimulationConfig::default(), 7);
    let terminal = WorldTracking::observe(&sim).with_transferred_counters(&sim);
    let block = terminal.reproductive_success_by_cognitive_class.unwrap();
    let wire = serde_json::to_value(block).unwrap();
    let rows = wire["by_class"].as_object().unwrap();
    assert_eq!(rows.len(), 4);
    for key in ["none", "plasticity", "shared_memory", "stateful"] {
        assert_eq!(
            rows[key],
            serde_json::json!({
                "creatures_observed_total": 0,
                "offspring_spawned_sum": 0,
                "survival_ticks_sum": 0,
            })
        );
    }
}

/// Every transferred block is the `SimStats` counter behind it, read
/// field for field from a simulation whose counters are set by hand: the
/// replay test above exercises a short run, where most of these are zero.
#[test]
fn transferred_tracking_blocks_read_the_stats_counters_behind_them() {
    use v3_core::config::OrdinaryFoodTypeId;
    use v3_core::mutation::MutationOperator;
    use v3_core::simulation::actions::PredationActionResult;
    use v3_core::simulation::seed_simulation;
    use v3_core::simulation::stats::MutationValueTotals;

    let mut sim = seed_simulation(SimulationConfig::default(), 7);
    let stats = &mut sim.stats;
    stats.mutation_events_attempted_total = 40;
    stats.mutation_events_applied_total = 31;
    stats.mutation_events_skipped_total = 9;
    stats.mutation_executed_target_total = 6;
    stats.mutation_reachable_target_total = 17;
    stats.mutation_unreachable_target_total = 11;
    stats.mutation_not_applicable_target_total = 3;
    stats.graph_edges_detached_total = 8;
    stats.bundles_removed_total = 2;
    stats.mutation_attribute_changes_total_by_broadcast = [7, 4];
    stats.mutation_operator_funnel_total_by_operator.insert(
        MutationOperator::Graph(GraphOperator::DetachGraphEdge),
        v3_core::mutation::types::MutationOperatorFunnel {
            attempted: 6,
            applicable: 5,
            structurally_valid: 4,
            applied: 3,
            skipped: 2,
        },
    );
    stats.mutation_outcome_summary = MutationValueTotals {
        carriers_observed_total: 5,
        survival_ticks_sum: 120,
        offspring_spawned_sum: 4,
        helpful_total: 2,
        neutral_total: 1,
        detrimental_total: 2,
        // Excluded from the report: zero on every benchmark path.
        final_energy_sum: 9.5,
        ..MutationValueTotals::default()
    };
    stats.mutation_value_totals_by_operator.insert(
        MutationOperator::Topology(TopologyOperator::AddNode),
        MutationValueTotals {
            carriers_observed_total: 2,
            invalid_action_total: 1,
            helpful_total: 1,
            detrimental_total: 1,
            ..MutationValueTotals::default()
        },
    );
    stats.mutation_value_totals_by_birth_edge_class.insert(
        v3_core::mutation::BirthEdgeClass::Drive,
        MutationValueTotals {
            carriers_observed_total: 3,
            helpful_total: 2,
            neutral_total: 1,
            ..MutationValueTotals::default()
        },
    );
    stats.predation_actions_attempted_total = 8;
    stats.predation_actions_transferred_total = 5;
    stats.predation_actions_rejected_total = 3;
    stats.predation_kills_total = 2;
    stats
        .predation_actions_by_result
        .insert(PredationActionResult::TransferredAndKilled, 2);
    stats.mesh_dispatches_energy_exhausted_total = 14;
    stats
        .eat_actions_failed_total_by_type
        .insert(OrdinaryFoodTypeId::default(), 6);

    let tracking = WorldTracking::observe(&sim).with_transferred_counters(&sim);

    assert_eq!(
        tracking.mutation_supply,
        Some(MutationSupply {
            events_attempted_total: 40,
            events_applied_total: 31,
            events_skipped_total: 9,
            executed_target_total: 6,
            reachable_target_total: 17,
            unreachable_target_total: 11,
            not_applicable_target_total: 3,
            graph_edges_detached_total: 8,
            bundles_removed_total: 2,
            attribute_changes_by_broadcast: AttributeChangesByBroadcast { one: 7, members: 4 },
            operator_funnel_by_operator: BTreeMap::from([(
                "Graph.DetachGraphEdge".to_string(),
                OperatorFunnel {
                    attempted: 6,
                    applicable: 5,
                    structurally_valid: 4,
                    applied: 3,
                    skipped: 2,
                },
            )]),
        })
    );
    // T25.F08: the deleted refinement channel leaves no key in the block.
    let supply = serde_json::to_value(&tracking.mutation_supply).unwrap();
    assert!(supply.get("refinement_applications_by_key").is_none());
    assert_eq!(
        tracking.mutation_outcome_summary,
        Some(MutationOutcomeTotals {
            carriers_observed_total: 5,
            survival_ticks_sum: 120,
            offspring_spawned_sum: 4,
            helpful_total: Some(2),
            neutral_total: Some(1),
            detrimental_total: Some(2),
            ..MutationOutcomeTotals::default()
        })
    );
    assert_eq!(
        tracking.mutation_value_totals_by_operator,
        Some(BTreeMap::from([(
            "Topology.AddNode".to_string(),
            MutationOutcomeTotals {
                carriers_observed_total: 2,
                invalid_action_total: 1,
                helpful_total: Some(1),
                neutral_total: Some(0),
                detrimental_total: Some(1),
                ..MutationOutcomeTotals::default()
            },
        )]))
    );
    assert_eq!(
        tracking.mutation_value_totals_by_birth_edge_class,
        Some(BTreeMap::from([(
            "drive".to_string(),
            MutationOutcomeTotals {
                carriers_observed_total: 3,
                helpful_total: Some(2),
                neutral_total: Some(1),
                detrimental_total: Some(0),
                ..MutationOutcomeTotals::default()
            },
        )]))
    );
    assert_eq!(
        tracking.predation,
        Some(PredationTracking {
            actions_attempted_total: 8,
            actions_transferred_total: 5,
            actions_rejected_total: 3,
            kills_total: 2,
            actions_by_result: BTreeMap::from([("TransferredAndKilled".to_string(), 2)]),
        })
    );
    assert_eq!(tracking.mesh_dispatches_energy_exhausted_total, Some(14));
    assert_eq!(tracking.typed_eats_failed_total, Some(vec![6]));
}

/// T11.F22: a report block carries the three value counters, and a summary
/// written before the feature reads them as absent, never as zero.
#[test]
fn mutation_outcome_value_counters_are_optional_in_the_schema() {
    let with_counters = MutationOutcomeTotals {
        carriers_observed_total: 3,
        helpful_total: Some(2),
        neutral_total: Some(0),
        detrimental_total: Some(1),
        ..MutationOutcomeTotals::default()
    };
    let json = serde_json::to_value(&with_counters).unwrap();
    assert_eq!(json["helpful_total"], 2);
    assert_eq!(json["neutral_total"], 0);
    assert_eq!(json["detrimental_total"], 1);
    assert_eq!(
        serde_json::from_value::<MutationOutcomeTotals>(json).unwrap(),
        with_counters
    );

    let pre_feature: MutationOutcomeTotals = serde_json::from_str(
        r#"{"carriers_observed_total":3,"survival_ticks_sum":10,"offspring_spawned_sum":1,
            "survived_short_horizon_total":2,"survived_long_horizon_total":1,
            "reproduced_once_total":1,"action_attempted_total":9,"blocked_move_total":0,
            "invalid_reproduce_total":0,"invalid_action_total":0}"#,
    )
    .unwrap();
    assert_eq!(pre_feature.helpful_total, None);
    assert_eq!(pre_feature.neutral_total, None);
    assert_eq!(pre_feature.detrimental_total, None);
    let rewritten = serde_json::to_value(&pre_feature).unwrap();
    assert!(
        rewritten.get("helpful_total").is_none(),
        "absent stays absent"
    );
}

/// A checkpoint sample carries exactly the keys it carried before T14.F02:
/// the transferred blocks are not merely null there, they are absent, and
/// only the end-of-run per-case block writes them.
#[test]
fn checkpoint_tracking_omits_every_transferred_block() {
    use v3_core::simulation::seed_simulation;

    const TRANSFERRED_KEYS: &[&str] = &[
        "typed_eats_failed_total",
        "mesh_dispatches_energy_exhausted_total",
        "mutation_supply",
        "mutation_outcome_summary",
        "mutation_value_totals_by_operator",
        "mutation_value_totals_by_birth_edge_class",
        "predation",
        "giving",
        "carrying",
        "action_attempts",
        "mortality",
        "energy_flows",
        "gestation",
        "cognition",
        "reproductive_success_by_cognitive_class",
        "surviving_clade_profiles",
    ];

    let sim = seed_simulation(SimulationConfig::default(), 7);
    let checkpoint = serde_json::to_value(WorldTracking::observe(&sim)).expect("serializable");
    let end_of_run =
        serde_json::to_value(WorldTracking::observe(&sim).with_transferred_counters(&sim))
            .expect("serializable");

    for key in TRANSFERRED_KEYS {
        assert!(
            checkpoint.get(key).is_none(),
            "checkpoint samples must not carry {key}"
        );
        assert!(
            end_of_run.get(key).is_some_and(|value| !value.is_null()),
            "the end-of-run block must carry {key}"
        );
    }
    assert_eq!(
        end_of_run.as_object().expect("an object").len(),
        checkpoint.as_object().expect("an object").len() + TRANSFERRED_KEYS.len(),
        "the two shapes differ only by the transferred blocks"
    );
}

/// The `gestation` block (T03.F12) partitions every conception into
/// delivered, lost and still-carried litters.
#[test]
fn gestation_block_partitions_every_conception() {
    let mut cfg = SimulationConfig::default();
    cfg.world.width = 32;
    cfg.world.height = 32;
    cfg.world.food.types[0].initial_coverage = 1.0;
    cfg.population.initial_creatures = 40;
    let mut sim = seed_simulation(cfg, 7);
    for _ in 0..60 {
        v3_core::simulation::run_tick(&mut sim, &mut None);
    }
    let block = WorldTracking::observe(&sim)
        .with_transferred_counters(&sim)
        .gestation
        .expect("end-of-run block");
    assert!(block.gestations_delivered_total > 0);
    assert_eq!(
        block.gestations_started_total,
        block.gestations_delivered_total
            + block.gestations_lost_parent_death_total
            + block.gestations_lost_no_cell_total
            + block.gestations_lost_population_cap_total
            + block.pending_births
    );
    assert_eq!(
        block.gestation_creature_ticks_total,
        sim.stats.gestation_creature_ticks_total
    );
    let carried: f64 = sim
        .creatures
        .values()
        .filter_map(|c| c.pending_birth.map(|p| f64::from(p.litter_energy)))
        .sum();
    assert_eq!(block.pending_litter_energy, six(carried.abs()));
}

/// Litters still carried at the end of the run are counted and their energy
/// summed in the `gestation` block (T03.F12).
#[test]
fn gestation_block_counts_and_sums_carried_litters() {
    use v3_core::contracts::Direction;
    use v3_core::creature::state::PendingBirth;
    let mut sim = seed_simulation(SimulationConfig::default(), 7);
    for (creature, litter_energy) in sim.creatures.values_mut().zip([1.5_f32, 2.25]) {
        creature.pending_birth = Some(PendingBirth {
            direction: Direction::N,
            litter_energy,
            deliver_tick: 99,
        });
    }

    let block = GestationTracking::observe(&sim);

    assert_eq!(block.pending_births, 2);
    assert_eq!(block.pending_litter_energy, six(3.75));
}

#[test]
fn applied_accounting_report_copies_every_source_field_and_stable_cause_key() {
    use v3_core::ledger::{ActionCharges, DeathCause, EnergyFlows, FailedActionEffort};
    let mut sim = seed_simulation(SimulationConfig::default(), 7);
    sim.stats.mortality.record(DeathCause::MeshRamp);
    sim.stats.mortality.record(DeathCause::CapacityUpkeep);
    let mut action_charges = ActionCharges::default();
    let mut failed_action_effort = FailedActionEffort::default();
    for ((action, charge), failed) in ActionType::ALL
        .into_iter()
        .zip([1.0, 2.0, 3.0, 4.0, 5.0, 6.0])
        .zip([0.0, 1.5, 2.5, 0.25, 4.5, 5.5])
    {
        action_charges[action] = charge;
        failed_action_effort[action] = failed;
    }
    sim.stats.energy_flows = EnergyFlows {
        food_intake_by_type: vec![0.123456789, -2.0, 0.0],
        action_charges,
        failed_action_effort,
        vm_compute: 7.0,
        priority_bid: 8.0,
        graph_compute: 9.0,
        mesh_ramp: 9.5,
        lifecycle_decay: 12.0,
        genome_carrying: 13.0,
        capacity_upkeep: -13.5,
        genome_size_creature_ticks: 14,
        parental_transfer_debit: 15.0,
        offspring_energy_credit: 16.0,
        offspring_capacity_overflow: 16.5,
        predation_victim_debit: -17.0,
        predation_attacker_credit: -18.0,
        predation_kill_bonus_credit: 19.0,
        gift_debit: 19.25,
        gift_credit: 19.5,
        maximum_energy_clamp_loss: 20.0,
        zero_floor_credit: 21.0,
        external_removal_loss: 22.0,
        gestation_lost: 23.0,
    };
    let tracking = WorldTracking::observe(&sim).with_transferred_counters(&sim);
    let mortality = tracking.mortality.unwrap();
    assert_eq!(mortality.definition, "applied-mortality-v3");
    assert_eq!(mortality.deaths_total, 2);
    let expected_keys = [
        "lifecycle_decay",
        "genome_carrying",
        "capacity_upkeep",
        "vm_compute",
        "graph_compute",
        "mesh_ramp",
        "priority_bid",
        "action_noop",
        "action_eat",
        "action_move",
        "action_reproduce",
        "action_steal_energy",
        "action_give_energy",
        "action_pick_up",
        "action_place",
        "parental_transfer",
        "predation",
        "gift",
        "external_removal",
        "unattributed",
    ];
    assert_eq!(mortality.by_cause.len(), expected_keys.len());
    for key in expected_keys {
        assert_eq!(
            mortality.by_cause[key],
            u64::from(matches!(key, "mesh_ramp" | "capacity_upkeep"))
        );
    }
    assert_eq!(
        serde_json::to_value(tracking.energy_flows.unwrap()).unwrap(),
        serde_json::json!({
            "definition": "applied-energy-flows-v4",
            "food_intake_by_type": ["0.123457", "-2.000000", "0.000000"],
            "action_charges": {"noop": "1.000000", "eat": "2.000000", "move": "3.000000", "reproduce": "4.000000", "steal_energy": "5.000000", "give_energy": "6.000000", "pick_up": "0.000000", "place": "0.000000"},
            "failed_action_effort": {"noop": "0.000000", "move": "2.500000", "eat": "1.500000", "reproduce": "0.250000", "steal_energy": "4.500000", "give_energy": "5.500000", "pick_up": "0.000000", "place": "0.000000"},
            "vm_compute": "7.000000", "priority_bid": "8.000000",
            "graph_compute": "9.000000", "mesh_ramp": "9.500000",
            "lifecycle_decay": "12.000000", "genome_carrying": "13.000000", "capacity_upkeep": "-13.500000", "genome_size_creature_ticks": 14,
            "parental_transfer_debit": "15.000000", "offspring_energy_credit": "16.000000", "offspring_capacity_overflow": "16.500000",
            "predation_victim_debit": "-17.000000", "predation_attacker_credit": "-18.000000",
            "predation_kill_bonus_credit": "19.000000",
            "gift_debit": "19.250000", "gift_credit": "19.500000",
            "maximum_energy_clamp_loss": "20.000000",
            "zero_floor_credit": "21.000000", "external_removal_loss": "22.000000",
            "gestation_lost": "23.000000",
        })
    );
}

/// T16.F02 invariant 6: the end-of-run case block counts eat attempts over
/// every food-type key (an unconfigured type included), and reproduce
/// rejections by all four reasons plus Step 7's litter branch; checkpoint
/// samples never carry it.
#[test]
fn action_attempts_sum_every_eat_key_and_report_every_rejection_reason() {
    use v3_core::config::OrdinaryFoodTypeId;
    use v3_core::simulation::actions::ReproductionActionResult;
    let mut sim = seed_simulation(SimulationConfig::default(), 7);
    let stats = &mut sim.stats;
    stats
        .eat_actions_applied_total_by_type
        .insert(OrdinaryFoodTypeId::new(0), 5);
    stats
        .eat_actions_failed_total_by_type
        .insert(OrdinaryFoodTypeId::new(0), 3);
    stats
        .eat_actions_failed_total_by_type
        .insert(OrdinaryFoodTypeId::new(9), 2);
    stats.reproduction_actions_attempted_total = 11;
    stats
        .reproduction_actions_rejected_by_reason
        .insert(ReproductionActionResult::RejectedEnergyConstraints, 6);
    stats
        .reproduction_actions_rejected_by_reason
        .insert(ReproductionActionResult::RejectedInvalidTarget, 1);
    stats.reproduction_actions_rejected_litter_total = 4;

    let sampled = WorldTracking::observe(&sim);
    let tracking = sampled.clone().with_transferred_counters(&sim);

    assert_eq!(sampled.action_attempts, None);
    assert_eq!(
        serde_json::to_value(tracking.action_attempts.unwrap()).unwrap(),
        serde_json::json!({
            "eat_attempted_total": 10,
            "eat_failed_total": 5,
            "reproduce_attempted_total": 11,
            "reproduce_rejected_by_reason": {
                "RejectedAgeConstraints": 0,
                "RejectedEnergyConstraints": 6,
                "RejectedInvalidTarget": 1,
                "RejectedPopulationCap": 0,
            },
            "reproduce_rejected_litter_total": 4,
        })
    );
}

/// A case stored before T16.F02 reads its new blocks as absent, never zero.
#[test]
fn reports_stored_before_effort_pricing_read_the_new_blocks_as_absent() {
    let mut sim = seed_simulation(SimulationConfig::default(), 7);
    sim.stats.energy_flows.action_charges[ActionType::Move] = 1.0;
    let mut stored =
        serde_json::to_value(WorldTracking::observe(&sim).with_transferred_counters(&sim)).unwrap();
    stored.as_object_mut().unwrap().remove("action_attempts");
    stored["energy_flows"]
        .as_object_mut()
        .unwrap()
        .remove("failed_action_effort");

    let read: WorldTracking = serde_json::from_value(stored).unwrap();

    assert_eq!(read.action_attempts, None);
    assert_eq!(read.energy_flows.unwrap().failed_action_effort, None);
}

/// The world-set tracking fractions read against the totals they came
/// from, and the two reader-state fractions use their own denominators:
/// the barrier-block rate is per state, against that state's own attempts
/// beside a barrier; the avoidable share is against every move the whole
/// population attempted.
#[test]
fn tracking_fractions_divide_each_reading_by_its_own_denominator() {
    let tracking = WorldTracking {
        typed_eats_total: vec![3, 1],
        food_density_total: vec![six(1.5)],
        moves_attempted_total: 8,
        moves_blocked_barrier_total: 2,
        moves_blocked_total_by_cause: Some(MovesBlockedByCause {
            barrier: 2,
            occupied: 3,
            out_of_bounds: 1,
        }),
        moves_blocked_avoidable_by_reader_state: ByReaderState {
            has_barrier_reader: 1,
            no_barrier_reader: 3,
        },
        move_attempts_with_barrier_neighbor_by_reader_state: ByReaderState {
            has_barrier_reader: 4,
            no_barrier_reader: 16,
        },
        moves_blocked_barrier_with_barrier_neighbor_by_reader_state: ByReaderState {
            has_barrier_reader: 1,
            no_barrier_reader: 10,
        },
        ..WorldTracking::default()
    };
    let fractions = tracking.fractions();
    assert_eq!(fractions.typed_eat_share, vec![six(0.75), six(0.25)]);
    assert_eq!(fractions.blocked_move_fraction, six(0.25));
    assert_eq!(
        fractions.barrier_blocked_fraction_by_reader_state,
        ByReaderState {
            has_barrier_reader: six(0.25),
            no_barrier_reader: six(0.625),
        },
        "each state's barrier blocks against that same state's attempts beside a barrier"
    );
    assert_eq!(
        fractions.avoidable_blocked_share_of_all_moves_by_reader_state,
        ByReaderState {
            has_barrier_reader: six(0.125),
            no_barrier_reader: six(0.375),
        }
    );

    let empty = WorldTracking {
        typed_eats_total: vec![0, 0],
        ..WorldTracking::default()
    }
    .fractions();
    assert_eq!(empty.typed_eat_share, vec![UNDEFINED, UNDEFINED]);
    assert_eq!(empty.blocked_move_fraction, UNDEFINED);
    assert_eq!(
        empty.barrier_blocked_fraction_by_reader_state,
        ByReaderState {
            has_barrier_reader: UNDEFINED.to_string(),
            no_barrier_reader: UNDEFINED.to_string(),
        },
        "a state that never moved beside a barrier is unmeasured, not zero"
    );
    assert_eq!(
        empty.avoidable_blocked_share_of_all_moves_by_reader_state,
        ByReaderState {
            has_barrier_reader: UNDEFINED.to_string(),
            no_barrier_reader: UNDEFINED.to_string(),
        }
    );

    let barrier_free = WorldTracking {
        moves_attempted_total: 10,
        moves_blocked_avoidable_by_reader_state: ByReaderState {
            has_barrier_reader: 0,
            no_barrier_reader: 2,
        },
        ..WorldTracking::default()
    }
    .fractions();
    assert_eq!(
        barrier_free.barrier_blocked_fraction_by_reader_state,
        ByReaderState {
            has_barrier_reader: UNDEFINED.to_string(),
            no_barrier_reader: UNDEFINED.to_string(),
        },
        "a world without barriers reports no barrier-block rate at all"
    );
    assert_eq!(
        barrier_free
            .avoidable_blocked_share_of_all_moves_by_reader_state
            .no_barrier_reader,
        six(0.2),
        "the avoidable share still counts blocks of every other cause"
    );
}

/// Every blocked-move cause is read from its own key of
/// `move_actions_blocked_total_by_cause`, and the kept
/// `moves_blocked_barrier_total` is exactly that map's barrier entry, so
/// the two can never disagree.
#[test]
fn observe_reads_each_blocked_move_cause_from_its_own_stats_key() {
    use v3_core::simulation::actions::MoveBlockedCause::{Barrier, Occupied, OutOfBounds};
    let params = small_profile("sweep");
    let mut sim = seed_simulation(build_config(&params), 1);
    assert_eq!(
        WorldTracking::observe(&sim).moves_blocked_total_by_cause,
        Some(MovesBlockedByCause::default()),
        "a measured run whose creatures never hit a cause reads zero, not absent"
    );
    for (cause, count) in [(Barrier, 5), (Occupied, 9), (OutOfBounds, 13)] {
        sim.stats
            .move_actions_blocked_total_by_cause
            .insert(cause, count);
    }

    let tracking = WorldTracking::observe(&sim);
    assert_eq!(
        tracking.moves_blocked_total_by_cause,
        Some(MovesBlockedByCause {
            barrier: 5,
            occupied: 9,
            out_of_bounds: 13,
        })
    );
    assert_eq!(
        tracking.moves_blocked_barrier_total, 5,
        "the kept barrier total is the map's barrier entry"
    );
}

/// Each barrier counter comes from its own stats map under its own
/// reader-state key. The barrier-block rate's numerator and denominator
/// are separate measurements, so reading either from the other's map, or
/// under the other state's key, would misreport barrier awareness.
#[test]
fn observe_reads_each_barrier_counter_from_its_own_stats_map() {
    use v3_core::simulation::actions::BarrierReaderState::{HasBarrierReader, NoBarrierReader};
    let params = small_profile("sweep");
    let mut sim = seed_simulation(build_config(&params), 1);
    for (state, attempts, blocked, avoidable) in
        [(HasBarrierReader, 7, 3, 5), (NoBarrierReader, 11, 2, 13)]
    {
        sim.stats
            .move_attempts_with_barrier_neighbor_total_by_reader_state
            .insert(state, attempts);
        sim.stats
            .move_blocked_barrier_with_barrier_neighbor_total_by_reader_state
            .insert(state, blocked);
        sim.stats
            .move_actions_blocked_avoidable_total_by_reader_state
            .insert(state, avoidable);
    }

    let tracking = WorldTracking::observe(&sim);
    assert_eq!(
        tracking.move_attempts_with_barrier_neighbor_by_reader_state,
        ByReaderState {
            has_barrier_reader: 7,
            no_barrier_reader: 11,
        }
    );
    assert_eq!(
        tracking.moves_blocked_barrier_with_barrier_neighbor_by_reader_state,
        ByReaderState {
            has_barrier_reader: 3,
            no_barrier_reader: 2,
        }
    );
    assert_eq!(
        tracking.moves_blocked_avoidable_by_reader_state,
        ByReaderState {
            has_barrier_reader: 5,
            no_barrier_reader: 13,
        }
    );
}

/// Historical reports predate every tracking field.
#[test]
fn tracking_fields_default_when_absent() {
    let legacy: PersistenceSample = serde_json::from_value(serde_json::json!({
        "tick": 100, "population": 5, "mean_energy": "1.000000", "births_total": 2
    }))
    .expect("a pre-T12.F04 sample must still parse");
    assert_eq!(legacy.tracking, WorldTracking::default());
    assert_eq!(legacy.blocks.mean_genome_size, None);
    assert_eq!(legacy.blocks.mean_mesh_nodes, None);
    assert_eq!(legacy.blocks.mean_generation, None);
    assert_eq!(legacy.blocks.mean_wired_sinks, None);
    assert_eq!(legacy.blocks.surviving_founder_clade_count, None);
    assert_eq!(legacy.blocks.shannon_entropy_nats, None);
    assert_eq!(legacy.blocks.sensor_census, None);
    assert_eq!(legacy.blocks.occupancy_grid, None);
    assert_eq!(legacy.blocks.capacity, None);
    assert_eq!(legacy.blocks.shares, None);
}

/// The sample blocks of a living population, every block filled, for the
/// round trip.
fn living_blocks() -> SampleBlocks {
    SampleBlocks {
        mean_energy: None,
        mean_genome_size: Some(six(111.0)),
        mean_mesh_nodes: Some(six(8.0)),
        mean_generation: Some(six(3.5)),
        mean_wired_sinks: Some(six(17.0)),
        surviving_founder_clade_count: Some(4),
        shannon_entropy_nats: Some(six(1.25)),
        sensor_census: Some(census_for(5)),
        occupancy_grid: Some(grid_for(5)),
        bundles: Some(bundles_for(100)),
        plasticity_census: Some(plasticity_for(5)),
        capacity: Some(capacity_block(200.0)),
        shares: Some(shares_block(0.2)),
        body: Some(body_block()),
        barrier_cells: Some(12),
        construction_counts: Some(ConstructionCounts {
            pick_ups_applied: 5,
            places_applied: 4,
            barrier_dug: 2,
            barrier_built: 1,
        }),
        signals: Some(signals_block()),
    }
}

/// A round trip of a current report keeps every tracking field flat on the
/// wire.
#[test]
fn tracking_fields_survive_a_round_trip() {
    let sample = PersistenceSample {
        tick: 100,
        population: 5,
        births_total: 2,
        blocks: living_blocks(),
        tracking: WorldTracking {
            typed_eats_total: vec![7],
            food_density_total: vec![six(2.0)],
            grazing_modifier_mean: vec![six(0.875)],
            grazed_cell_share: vec![six(0.125)],
            moves_attempted_total: 9,
            moves_blocked_barrier_total: 1,
            moves_blocked_total_by_cause: Some(MovesBlockedByCause {
                barrier: 1,
                occupied: 2,
                out_of_bounds: 3,
            }),
            moves_blocked_avoidable_by_reader_state: ByReaderState {
                has_barrier_reader: 0,
                no_barrier_reader: 1,
            },
            move_attempts_with_barrier_neighbor_by_reader_state: ByReaderState {
                has_barrier_reader: 4,
                no_barrier_reader: 3,
            },
            moves_blocked_barrier_with_barrier_neighbor_by_reader_state: ByReaderState {
                has_barrier_reader: 2,
                no_barrier_reader: 1,
            },
            typed_eats_failed_total: Some(vec![4]),
            mesh_dispatches_energy_exhausted_total: Some(6),
            mutation_supply: Some(MutationSupply {
                events_attempted_total: 12,
                events_applied_total: 9,
                events_skipped_total: 3,
                executed_target_total: 2,
                reachable_target_total: 5,
                unreachable_target_total: 3,
                not_applicable_target_total: 1,
                graph_edges_detached_total: 4,
                bundles_removed_total: 1,
                attribute_changes_by_broadcast: AttributeChangesByBroadcast { one: 2, members: 1 },
                operator_funnel_by_operator: BTreeMap::from([(
                    "Graph.AddBundleLive".to_string(),
                    OperatorFunnel {
                        attempted: 2,
                        applied: 1,
                        ..OperatorFunnel::default()
                    },
                )]),
            }),
            mutation_outcome_summary: Some(MutationOutcomeTotals {
                carriers_observed_total: 4,
                survival_ticks_sum: 40,
                offspring_spawned_sum: 2,
                ..MutationOutcomeTotals::default()
            }),
            mutation_value_totals_by_operator: Some(BTreeMap::from([(
                "Topology.AddNode".to_string(),
                MutationOutcomeTotals {
                    carriers_observed_total: 1,
                    ..MutationOutcomeTotals::default()
                },
            )])),
            mutation_value_totals_by_birth_edge_class: Some(BTreeMap::from([(
                "drive".to_string(),
                MutationOutcomeTotals {
                    carriers_observed_total: 1,
                    ..MutationOutcomeTotals::default()
                },
            )])),
            predation: Some(PredationTracking {
                actions_attempted_total: 5,
                actions_transferred_total: 3,
                actions_rejected_total: 2,
                kills_total: 1,
                actions_by_result: BTreeMap::from([("Transferred".to_string(), 3)]),
            }),
            giving: Some(GivingTracking {
                actions_attempted_total: 4,
                actions_by_result: BTreeMap::from([("RejectedNoRecipient".to_string(), 4)]),
                ..GivingTracking::default()
            }),
            carrying: Some(CarryingTracking {
                pick_up: CarryKindTracking {
                    actions_attempted_total: 2,
                    actions_applied_total: 1,
                    actions_rejected_total: 1,
                    actions_by_result: BTreeMap::from([
                        ("Success".to_string(), 1),
                        ("NoFood".to_string(), 1),
                    ]),
                    applied_by_slot: [0, 1, 0, 0],
                },
                ..CarryingTracking::default()
            }),
            construction: None,
            action_attempts: None,
            mortality: None,
            reproductive_success_by_cognitive_class: None,
            energy_flows: None,
            gestation: None,
            cognition: None,
            surviving_clade_profiles: Some(SurvivingCladeProfiles {
                definition: "surviving-clade-profile-v1".into(),
                rows: vec![SurvivingCladeProfileRow {
                    lineage_id: 4,
                    size: 2,
                    mean_energy: six(1.5),
                    mean_age: six(10.0),
                    mean_generation: six(3.0),
                    mean_genome_size: six(111.0),
                    eats_by_type: vec![6],
                    actions_by_type: BTreeMap::from([("Eat".to_string(), 6)]),
                    predation_kills: 0,
                    predation_hits_taken: 1,
                }],
            }),
        },
    };
    let wire = serde_json::to_value(&sample).unwrap();
    assert_eq!(
        wire["surviving_clade_profiles"]["rows"][0]["lineage_id"], 4,
        "the profile rows are on the wire under their own key: {wire}"
    );
    assert_eq!(
        wire["moves_attempted_total"], 9,
        "tracking stays flat: {wire}"
    );
    assert_eq!(
        wire["move_attempts_with_barrier_neighbor_by_reader_state"]["has_barrier_reader"], 4,
        "the barrier-block denominator is on the wire under its own key: {wire}"
    );
    assert_eq!(
        wire["moves_blocked_total_by_cause"]["occupied"], 2,
        "each blocked-move cause is on the wire under its own key: {wire}"
    );
    assert_eq!(
        wire["mutation_supply"]["executed_target_total"], 2,
        "the mutation target split is on the wire under its own key: {wire}"
    );
    assert_eq!(
        wire["grazing_modifier_mean"][0], "0.875000",
        "the grazing reading is on the wire beside the food density: {wire}"
    );
    assert_eq!(wire["grazed_cell_share"][0], "0.125000");
    assert_eq!(
        wire["typed_eats_failed_total"][0], 4,
        "failed eats are indexed by food type: {wire}"
    );
    let decoded: PersistenceSample = serde_json::from_value(wire).unwrap();
    assert_eq!(decoded.tracking, sample.tracking);
}

/// A report stored before T14.F02 carries no transferred block, and every
/// one of them reads as absent rather than as a zero the run produced.
#[test]
fn transferred_tracking_blocks_are_absent_not_zero_in_a_historical_report() {
    let legacy: PersistenceSample = serde_json::from_value(serde_json::json!({
        "tick": 100, "population": 5, "births_total": 2,
        "typed_eats_total": [7], "moves_attempted_total": 9
    }))
    .expect("a pre-T14.F02 sample must still parse");
    assert_eq!(legacy.tracking.typed_eats_total, vec![7]);
    assert_eq!(legacy.tracking.typed_eats_failed_total, None);
    assert_eq!(legacy.tracking.mesh_dispatches_energy_exhausted_total, None);
    assert_eq!(legacy.tracking.mutation_supply, None);
    assert_eq!(legacy.tracking.mutation_outcome_summary, None);
    assert_eq!(legacy.tracking.mutation_value_totals_by_operator, None);
    assert_eq!(legacy.tracking.predation, None);
    assert_eq!(legacy.tracking.mortality, None);
    assert_eq!(legacy.tracking.energy_flows, None);
    assert_eq!(
        legacy.tracking.reproductive_success_by_cognitive_class,
        None
    );
    assert_eq!(legacy.tracking.surviving_clade_profiles, None);
    let encoded = serde_json::to_value(legacy).unwrap();
    assert!(encoded.get("surviving_clade_profiles").is_none());
    assert!(encoded.get("mortality").is_none());
    assert!(encoded.get("energy_flows").is_none());
    assert!(encoded
        .get("reproductive_success_by_cognitive_class")
        .is_none());
}

// ── T14.F07 surviving-clade profiles ─────────────────────────────────────────

fn member(lineage_id: u32, energy: f32, eats: Vec<u64>, actions: [u64; 8]) -> CladeMemberReading {
    CladeMemberReading {
        lineage_id,
        energy,
        age: 10,
        generation: 2,
        genome_size: 111,
        eats_by_type: eats,
        actions_by_type: actions,
        predation_kills: 1,
        predation_hits_taken: 3,
    }
}

#[test]
fn surviving_clade_rows_are_sorted_by_lineage_and_padded_to_the_food_type_count() {
    let rows = bucket_surviving_clades(
        3,
        vec![
            member(7, 4.0, vec![1], [1, 1, 0, 0, 0, 0, 0, 0]),
            member(2, 1.0, vec![0, 2, 5, 9], [0, 2, 3, 0, 1, 1, 0, 0]),
            member(7, 2.0, vec![], [0, 0, 0, 1, 0, 2, 0, 0]),
        ],
    );
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].lineage_id, 2);
    assert_eq!(rows[0].size, 1);
    assert_eq!(
        rows[0].eats_by_type,
        vec![0, 2, 5],
        "a type index past the configured food types is not a food type"
    );
    assert_eq!(rows[0].mean_energy, six(1.0));
    assert_eq!(rows[1].lineage_id, 7);
    assert_eq!(rows[1].size, 2);
    assert_eq!(rows[1].eats_by_type, vec![1, 0, 0]);
    assert_eq!(rows[1].mean_energy, six(3.0));
    assert_eq!(rows[1].mean_age, six(10.0));
    assert_eq!(rows[1].mean_generation, six(2.0));
    assert_eq!(rows[1].mean_genome_size, six(111.0));
    assert_eq!(rows[1].predation_kills, 2);
    assert_eq!(rows[1].predation_hits_taken, 6);
    assert_eq!(
        rows[1].actions_by_type,
        BTreeMap::from([
            ("NoOp".to_string(), 1),
            ("Eat".to_string(), 1),
            ("Move".to_string(), 0),
            ("Reproduce".to_string(), 1),
            ("StealEnergy".to_string(), 0),
            ("GiveEnergy".to_string(), 2),
            ("PickUp".to_string(), 0),
            ("Place".to_string(), 0),
        ])
    );
}

proptest! {
    /// The bucketing is a partition of its input: rows ascend and are
    /// unique by lineage, one per distinct lineage, their sizes sum to the
    /// input count, and every integer column is the sum over the row's
    /// members, whatever the draw.
    #[test]
    fn surviving_clade_bucketing_partitions_its_input(
        members in proptest::collection::vec(
            (
                0u32..6,
                0.0f32..100.0,
                0u64..1_000,
                0u64..50,
                1u32..500,
                proptest::collection::vec(0u64..20, 0..4),
                proptest::array::uniform8(0u64..20),
                0u64..5,
                0u64..5,
            ),
            0..40,
        ),
        food_type_count in 0usize..5,
    ) {
        let members: Vec<CladeMemberReading> = members
            .into_iter()
            .map(|(lineage_id, energy, age, generation, genome_size, eats, actions, kills, hits)| {
                CladeMemberReading {
                    lineage_id,
                    energy,
                    age,
                    generation,
                    genome_size,
                    eats_by_type: eats,
                    actions_by_type: actions,
                    predation_kills: kills,
                    predation_hits_taken: hits,
                }
            })
            .collect();
        let rows = bucket_surviving_clades(food_type_count, members.iter().cloned());

        let lineages: Vec<u32> = rows.iter().map(|row| row.lineage_id).collect();
        prop_assert!(lineages.windows(2).all(|pair| pair[0] < pair[1]));
        let distinct: std::collections::BTreeSet<u32> =
            members.iter().map(|m| m.lineage_id).collect();
        prop_assert_eq!(lineages, distinct.into_iter().collect::<Vec<_>>());
        prop_assert_eq!(rows.iter().map(|row| row.size).sum::<u64>(), members.len() as u64);

        for row in &rows {
            let mine: Vec<&CladeMemberReading> =
                members.iter().filter(|m| m.lineage_id == row.lineage_id).collect();
            prop_assert_eq!(row.size, mine.len() as u64);
            prop_assert_eq!(row.predation_kills, mine.iter().map(|m| m.predation_kills).sum::<u64>());
            prop_assert_eq!(
                row.predation_hits_taken,
                mine.iter().map(|m| m.predation_hits_taken).sum::<u64>()
            );
            prop_assert_eq!(row.actions_by_type.len(), ActionType::ALL.len());
            for (slot, action) in ActionType::ALL.iter().enumerate() {
                prop_assert_eq!(
                    row.actions_by_type[action.as_key()],
                    mine.iter().map(|m| m.actions_by_type[slot]).sum::<u64>()
                );
            }
            prop_assert_eq!(row.eats_by_type.len(), food_type_count);
            for (index, eaten) in row.eats_by_type.iter().enumerate() {
                prop_assert_eq!(
                    *eaten,
                    mine.iter()
                        .map(|m| m.eats_by_type.get(index).copied().unwrap_or(0))
                        .sum::<u64>()
                );
            }
        }
    }
}

#[test]
fn the_terminal_block_profiles_each_surviving_clade_in_lineage_order() {
    let mut cfg = SimulationConfig::default();
    cfg.world.width = 32;
    cfg.world.height = 32;
    cfg.population.initial_creatures = 5;
    let mut sim = seed_simulation(cfg, 42);
    assert_eq!(sim.creatures.len(), 5);
    let food_type_count = sim.config.world.food.types.len();
    // Two clades: founder 3 keeps its lineage, everyone else joins lineage 1.
    for (index, creature) in sim.creatures.values_mut().enumerate() {
        creature.lineage_id = if index == 3 { 3 } else { 1 };
        creature.energy = index as f32;
        creature.lifetime_action_attempted_count = 1;
        creature.lifetime_actions_attempted_by_type = [0, 0, 1, 0, 0, 0, 0, 0];
        if index == 3 {
            creature.lifetime_eats_applied_by_type = vec![1];
            creature.lifetime_predation_kills_count = 2;
        } else {
            creature.lifetime_predation_hits_taken_count = 1;
        }
    }

    let terminal = WorldTracking::observe(&sim).with_transferred_counters(&sim);
    let profiles = terminal
        .surviving_clade_profiles
        .clone()
        .expect("terminal block");
    assert_eq!(profiles.definition, "surviving-clade-profile-v1");
    assert_eq!(
        profiles.rows.len() as u64,
        clade_diversity(sim.creatures.values().map(|c| c.lineage_id)).0
    );
    assert_eq!(
        profiles
            .rows
            .iter()
            .map(|row| row.lineage_id)
            .collect::<Vec<_>>(),
        vec![1, 3]
    );
    assert_eq!(
        profiles.rows.iter().map(|row| row.size).sum::<u64>(),
        sim.creatures.len() as u64
    );
    let [big, small] = profiles.rows.as_slice() else {
        panic!("two rows")
    };
    assert_eq!(big.size, 4);
    assert_eq!(big.mean_energy, six((0.0 + 1.0 + 2.0 + 4.0) / 4.0));
    assert_eq!(big.predation_hits_taken, 4);
    assert_eq!(big.predation_kills, 0);
    assert_eq!(big.eats_by_type, vec![0; food_type_count]);
    assert_eq!(big.actions_by_type["Move"], 4);
    assert_eq!(small.size, 1);
    assert_eq!(small.mean_energy, six(3.0));
    assert_eq!(small.predation_kills, 2);
    assert_eq!(small.eats_by_type.len(), food_type_count);
    assert_eq!(small.eats_by_type[0], 1);
    assert_eq!(small.mean_generation, six(0.0));
    assert_eq!(
        small.mean_genome_size,
        six(f64::from(
            sim.creatures.values().nth(3).unwrap().genome_size()
        ))
    );

    let value = serde_json::to_value(&terminal).unwrap();
    assert_eq!(
        value["surviving_clade_profiles"]["rows"][1]["actions_by_type"]
            .as_object()
            .unwrap()
            .len(),
        ActionType::ALL.len()
    );
    assert!(
        serde_json::to_value(WorldTracking::observe(&sim))
            .unwrap()
            .get("surviving_clade_profiles")
            .is_none(),
        "checkpoint samples never carry the profile block"
    );
}

#[test]
fn extinction_yields_an_empty_profile_table_not_an_absent_one() {
    let mut sim = seed_simulation(SimulationConfig::default(), 7);
    sim.creatures.clear();
    let terminal = WorldTracking::observe(&sim).with_transferred_counters(&sim);
    let value = serde_json::to_value(&terminal).unwrap();
    assert_eq!(
        value["surviving_clade_profiles"],
        serde_json::json!({ "definition": "surviving-clade-profile-v1", "rows": [] })
    );
}

/// T19.F05: each decision-state input's row counts the living creatures
/// with a live reference to it, once per creature, and every row is present.
#[test]
fn decision_input_rows_count_each_referencing_creature_once() {
    use v3_core::contracts::{DynamicIntrospectionKey, InputReference, NodeId};
    use v3_core::genome::VmInstruction;
    use v3_core::genome::{BackendDef, CreatureGenome, NodeGenome, VmBackendDef};

    fn reading(refs: Vec<InputReference>) -> CreatureGenome {
        let mut program = Vec::new();
        for ref_idx in 0..refs.len() as u16 {
            program.push(VmInstruction::ReadInput {
                dst: 0,
                ref_idx,
                sub_idx: 0,
            });
            program.push(VmInstruction::WriteInternalPayload {
                slot_idx: 0,
                src: 0,
            });
        }
        program.push(VmInstruction::Halt);
        CreatureGenome::new(
            NodeId::new(0),
            vec![NodeGenome::new(
                NodeId::new(0),
                refs,
                BackendDef::Vm(VmBackendDef {
                    register_count: 1,
                    constants: vec![],
                    program,
                }),
                vec![],
            )],
            v3_core::creature::founder::default_founder_body(),
        )
    }

    let mut config = SimulationConfig::default();
    config.population.initial_creatures = 3;
    let hops = InputReference::DynamicIntrospection(DynamicIntrospectionKey::HopsThisTick);
    let genomes = [
        vec![
            InputReference::ActionVotes,
            InputReference::ActionVotes,
            hops,
        ],
        vec![InputReference::ActionVotes, InputReference::PreviousOutcome],
        vec![],
    ]
    .map(reading);
    let sim = seed_simulation_with_founder_genomes(config, 11, |index, genome| {
        *genome = genomes[index].clone();
    });
    assert!(sim.creatures.values().all(|c| c.reachable_nodes() == [0]));

    let census = SensorCensus::observe(&sim);

    let rows: Vec<(&str, u64)> = census
        .decision_inputs
        .iter()
        .map(|row| (row.key.as_str(), row.creatures))
        .collect();
    assert_eq!(
        rows,
        vec![
            ("ActionVotes", 2),
            ("PreviousPassVotes", 0),
            ("CommitCounts", 0),
            ("HopsThisTick", 1),
            ("PreviousOutcome", 1),
        ]
    );
}

/// A census written before T19.F05 has no decision rows and still loads.
#[test]
fn a_census_without_decision_rows_still_loads() {
    let mut value = serde_json::to_value(census_for(4)).expect("serializes");
    value
        .as_object_mut()
        .expect("an object")
        .remove("decision_inputs");
    let loaded: SensorCensus = serde_json::from_value(value).expect("loads");
    assert!(loaded.decision_inputs.is_empty());
    assert_eq!(loaded.world_inputs, census_for(4).world_inputs);
}

/// T16.F02 retired the `failed_action_penalty` flow and mortality cause;
/// a summary stored before it (T11.F29's, which carries both) still parses
/// through the bench types, and its absent `failed_action_effort` reads as
/// absent, never zero.
#[test]
fn stored_reports_with_retired_penalty_keys_still_parse() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/progress/features/t11-f29-feedback-route-formation-goal.json"
    );
    let stored: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let cases = stored["deterministic"]["goal_indicators"]["cases"]
        .as_array()
        .unwrap();
    assert!(!cases.is_empty());
    for case in cases {
        assert!(case["energy_flows"]["failed_action_penalty"].is_string());
        assert!(case["mortality"]["by_cause"]["failed_action_penalty"].is_u64());
        let flows: EnergyFlowTracking =
            serde_json::from_value(case["energy_flows"].clone()).unwrap();
        assert_eq!(flows.failed_action_effort, None);
        let mortality: MortalityTracking =
            serde_json::from_value(case["mortality"].clone()).unwrap();
        assert!(mortality.by_cause.contains_key("failed_action_penalty"));
    }
}
