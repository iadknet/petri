use std::collections::{BTreeSet, HashMap};

use super::*;
use crate::config::SimulationConfig;
use crate::contracts::{InputReference, NodeId, RouteTarget, WorldInputKey};
use crate::creature::founder::v3alpha1_founder_genome;
use crate::genome::body::BodyGenome;
use crate::genome::cgp::{CgpGraphBackendDef, EdgeSurface, GraphEdge, GraphSource};
use crate::genome::{BackendDef, CreatureGenome, NodeGenome};
use crate::mutation::graph::GraphOperator;
use crate::mutation::input_ref::InputRefOperator;
use crate::mutation::topology::TopologyOperator;
use crate::mutation::vm::VmOperator;
use crate::mutation::{
    MutationAddedNodeInputClass, MutationDomain, MutationEventOutcome, MutationOperator,
    MutationSkipReason, MutationSummary,
};
use rand::rngs::SmallRng;
use rand::SeedableRng;

fn rng(seed: u64) -> SmallRng {
    SmallRng::seed_from_u64(seed)
}

/// Exactly `events` requested events: rate 1.0 on `events` units requests one
/// event per unit and consumes no RNG for the draw, the same stream the retired
/// min = max = N at trigger 1.0 consumed (T11.F20). `config.per_unit_rate`
/// must be 1.0.
fn apply_events(
    genome: &mut CreatureGenome,
    config: &MutationConfig,
    parent_reachable_nodes: &[usize],
    rng: &mut SmallRng,
    events: u32,
) -> MutationSummary {
    assert_eq!(
        config.per_unit_rate, 1.0,
        "exact-count tests run at rate 1.0"
    );
    MutationEngine::apply_mutations_on_units(
        genome,
        crate::mutation::engine::ChromosomeUnits {
            brain: events,
            body: 0,
        },
        config,
        &crate::creature::body::default_body_ranges(),
        parent_reachable_nodes,
        ParentExecuted::NONE,
        rng,
        &crate::config::test_sensor_context(1),
    )
    .0
}

/// One topology event per birth.
fn forced_topology_config() -> crate::config::MutationConfig {
    let mut config = SimulationConfig::default().mutation;
    config.per_unit_rate = 1.0;
    config.body_per_unit_rate = 1.0;
    config.mesh_layer_probability = 1.0;
    config
}

proptest::proptest! {
    #[test]
    fn zero_large_copy_weight_excludes_copy_attempts(seed in proptest::prelude::any::<u64>()) {
        let mut config = forced_topology_config();
        config.large_copy_weight_percent = 0;
        let mut genome = v3alpha1_founder_genome();
        let summary = apply_events(&mut genome, &config, &[], &mut rng(seed), 1);
        for operator in [MutationOperator::Topology(TopologyOperator::CopyNode),
            MutationOperator::Topology(TopologyOperator::CopyMeshBackwardSlice),
            MutationOperator::Topology(TopologyOperator::CopyMeshForwardSlice)] {
            proptest::prop_assert!(!summary.operator_funnel_by_operator.contains_key(&operator));
            proptest::prop_assert!(!summary.attempted_by_operator.contains_key(&operator));
        }
        proptest::prop_assert_eq!(summary.attempted_events, 1);
        proptest::prop_assert_eq!(summary.applied_events + summary.skipped_events, 1);
    }
}

fn classify_expected_added_input_classes(
    input_refs: &[InputReference],
) -> Vec<MutationAddedNodeInputClass> {
    let mut classes = std::collections::BTreeSet::new();
    for input_ref in input_refs {
        classes.insert(MutationAddedNodeInputClass::from(input_ref));
    }
    if classes.is_empty() {
        vec![MutationAddedNodeInputClass::None]
    } else {
        classes.into_iter().collect()
    }
}

fn single_graph_genome_with_inputs(input_refs: Vec<InputReference>) -> CreatureGenome {
    CreatureGenome::new(
        NodeId::new(0),
        vec![NodeGenome::new(
            NodeId::new(0),
            input_refs,
            BackendDef::Graph(CgpGraphBackendDef::new_with_fixed_outputs()),
            Vec::new(),
        )],
        crate::creature::founder::default_founder_body(),
    )
}

fn genome_has_non_default_food_input_ref(genome: &CreatureGenome) -> bool {
    genome.nodes().iter().any(|node| {
        node.input_refs().iter().any(|input_ref| match input_ref {
            InputReference::World(WorldInputKey::FoodHere { type_idx })
            | InputReference::World(WorldInputKey::NeighborFoodRing { type_idx })
            | InputReference::World(WorldInputKey::AreaFoodSummary { type_idx }) => {
                *type_idx != crate::config::OrdinaryFoodTypeId::default()
            }
            _ => false,
        })
    })
}

#[test]
fn engine_accounting_invariant_always_holds() {
    let mut config = SimulationConfig::default().mutation;
    config.per_unit_rate = 1.0;
    config.body_per_unit_rate = 1.0;

    for seed in 0u64..100 {
        let mut genome = v3alpha1_founder_genome();
        let mut r = rng(seed);
        let summary = apply_events(&mut genome, &config, &[], &mut r, 5);
        assert_eq!(
            summary.attempted_events,
            summary.applied_events + summary.skipped_events,
            "accounting invariant violated at seed {}",
            seed
        );
    }
}

#[test]
fn engine_with_probability_zero_returns_zero_summary() {
    let mut config = SimulationConfig::default().mutation;
    config.disable_supply();
    let mut genome = v3alpha1_founder_genome();
    let mut r = rng(42);
    let summary = MutationEngine::apply_mutations(&mut genome, &config, &[], &mut r).0;
    assert_eq!(summary.attempted_events, 0);
    assert_eq!(summary.applied_events, 0);
    assert_eq!(summary.skipped_events, 0);
}

#[test]
fn engine_records_added_input_classes_for_topology_add_node() {
    let config = forced_topology_config();

    for seed in 0u64..2_000 {
        let mut genome = v3alpha1_founder_genome();
        let mut r = rng(seed);
        let summary = apply_events(&mut genome, &config, &[], &mut r, 1);
        if summary
            .applied_by_operator
            .contains_key(&MutationOperator::Topology(TopologyOperator::AddNode))
        {
            let newborn = genome.nodes().last().expect("newborn node should exist");
            let expected = classify_expected_added_input_classes(newborn.input_refs());
            let recorded = summary
                .added_node_input_classes_by_operator
                .get(&MutationOperator::Topology(TopologyOperator::AddNode))
                .expect("input classes should be recorded");
            for class in expected {
                assert_eq!(recorded.get(&class), Some(&1));
            }
            return;
        }
    }

    panic!("failed to observe Topology.AddNode within search budget");
}

#[test]
fn engine_with_food_type_count_can_introduce_non_default_food_input_refs() {
    let mut config = SimulationConfig::default().mutation;
    config.per_unit_rate = 1.0;
    config.body_per_unit_rate = 1.0;
    config.mesh_layer_probability = 0.0; // node-internal domains only

    let mut r = rng(0xF00D);
    let mut saw_non_default = false;
    for _ in 0..4_000 {
        let mut genome = v3alpha1_founder_genome();
        let summary = MutationEngine::apply_mutations_on_units(
            &mut genome,
            crate::mutation::engine::ChromosomeUnits { brain: 1, body: 0 },
            &config,
            &crate::creature::body::default_body_ranges(),
            &[],
            ParentExecuted::NONE,
            &mut r,
            &crate::config::test_sensor_context(3),
        )
        .0;
        if summary
            .applied_by_domain
            .get(&MutationDomain::InputRef)
            .copied()
            .unwrap_or(0)
            > 0
            && genome_has_non_default_food_input_ref(&genome)
        {
            saw_non_default = true;
            break;
        }
    }

    assert!(
        saw_non_default,
        "MutationEngine should be able to introduce non-default food input refs when food_type_count > 1"
    );
}

#[test]
fn engine_records_added_input_classes_for_topology_splice_node() {
    let config = forced_topology_config();
    let base_genome = CreatureGenome::new(
        NodeId::new(0),
        vec![
            NodeGenome::new(
                NodeId::new(0),
                vec![],
                BackendDef::Graph(CgpGraphBackendDef::new_with_fixed_outputs()),
                vec![RouteTarget {
                    target_id: NodeId::new(1),
                    slot: 0,
                    gate_bias: 0.0,
                }],
            ),
            NodeGenome::new(
                NodeId::new(1),
                vec![],
                BackendDef::Graph(CgpGraphBackendDef::new_with_fixed_outputs()),
                vec![],
            ),
        ],
        crate::creature::founder::default_founder_body(),
    );

    for seed in 0u64..2_000 {
        let mut genome = base_genome.clone();
        let mut r = rng(seed);
        let summary = apply_events(&mut genome, &config, &[], &mut r, 1);
        if summary
            .applied_by_operator
            .contains_key(&MutationOperator::Topology(TopologyOperator::SpliceNode))
        {
            let newborn = genome.nodes().last().expect("spliced node should exist");
            let expected = classify_expected_added_input_classes(newborn.input_refs());
            let recorded = summary
                .added_node_input_classes_by_operator
                .get(&MutationOperator::Topology(TopologyOperator::SpliceNode))
                .expect("input classes should be recorded");
            for class in expected {
                assert_eq!(recorded.get(&class), Some(&1));
            }
            return;
        }
    }

    panic!("failed to observe Topology.SpliceNode within search budget");
}

#[test]
fn engine_records_added_input_classes_for_graph_add_internal_graph_node() {
    let mut config = SimulationConfig::default().mutation;
    config.per_unit_rate = 1.0;
    config.body_per_unit_rate = 1.0;
    config.mesh_layer_probability = 0.0;

    let expected = vec![
        MutationAddedNodeInputClass::Food,
        MutationAddedNodeInputClass::Barrier,
    ];
    let base_genome = single_graph_genome_with_inputs(vec![
        InputReference::World(WorldInputKey::FoodHere {
            type_idx: crate::config::OrdinaryFoodTypeId::default(),
        }),
        InputReference::World(WorldInputKey::NeighborBarrierRing),
    ]);

    for seed in 0u64..5_000 {
        let mut genome = base_genome.clone();
        let mut r = rng(seed);
        let summary = apply_events(&mut genome, &config, &[], &mut r, 1);
        if summary
            .applied_by_operator
            .contains_key(&MutationOperator::Graph(
                GraphOperator::AddInternalGraphNode,
            ))
        {
            let recorded = summary
                .added_node_input_classes_by_operator
                .get(&MutationOperator::Graph(
                    GraphOperator::AddInternalGraphNode,
                ))
                .expect("input classes should be recorded");
            for class in expected {
                assert_eq!(recorded.get(&class), Some(&1));
            }
            return;
        }
    }

    panic!("failed to observe Graph.AddInternalGraphNode within search budget");
}

#[test]
fn engine_records_added_world_inputs_for_graph_add_internal_graph_node() {
    let mut config = SimulationConfig::default().mutation;
    config.per_unit_rate = 1.0;
    config.body_per_unit_rate = 1.0;
    config.mesh_layer_probability = 0.0;

    let base_genome = single_graph_genome_with_inputs(vec![
        InputReference::World(WorldInputKey::AreaFoodSummary {
            type_idx: crate::config::OrdinaryFoodTypeId::default(),
        }),
        InputReference::World(WorldInputKey::NeighborBarrierRing),
    ]);

    for seed in 0u64..5_000 {
        let mut genome = base_genome.clone();
        let mut r = rng(seed);
        let summary = apply_events(&mut genome, &config, &[], &mut r, 1);
        if summary
            .applied_by_operator
            .contains_key(&MutationOperator::Graph(
                GraphOperator::AddInternalGraphNode,
            ))
        {
            let recorded = summary
                .added_node_world_inputs_by_operator
                .get(&MutationOperator::Graph(
                    GraphOperator::AddInternalGraphNode,
                ))
                .expect("world inputs should be recorded");
            assert_eq!(
                recorded.get(&WorldInputKey::AreaFoodSummary {
                    type_idx: crate::config::OrdinaryFoodTypeId::default()
                }),
                Some(&1)
            );
            assert_eq!(recorded.get(&WorldInputKey::NeighborBarrierRing), Some(&1));
            return;
        }
    }

    panic!("failed to observe Graph.AddInternalGraphNode within search budget");
}

#[test]
fn graph_add_internal_node_reads_inputs_of_the_graph_that_grew_not_the_first_graph() {
    let food = InputReference::World(WorldInputKey::FoodHere {
        type_idx: crate::config::OrdinaryFoodTypeId::default(),
    });
    let barrier = InputReference::World(WorldInputKey::NeighborBarrierRing);
    let graph_node = |id: u32, input_ref: InputReference| {
        NodeGenome::new(
            NodeId::new(id),
            vec![input_ref],
            BackendDef::Graph(CgpGraphBackendDef::new_with_fixed_outputs()),
            Vec::new(),
        )
    };
    let parent = CreatureGenome::new(
        NodeId::new(0),
        vec![graph_node(0, food), graph_node(1, barrier)],
        crate::creature::founder::default_founder_body(),
    );
    let compute_count =
        |genome: &CreatureGenome, idx: usize| match genome.nodes()[idx].backend_def() {
            BackendDef::Graph(def) => def.compute_nodes().len(),
            BackendDef::Vm(_) => unreachable!("both nodes are Graph nodes"),
        };
    let operator = MutationOperator::Graph(GraphOperator::AddInternalGraphNode);
    let mut config = SimulationConfig::default().mutation;
    config.per_unit_rate = 1.0;
    config.body_per_unit_rate = 1.0;
    config.mesh_layer_probability = 0.0;

    for seed in 0u64..5_000 {
        // Arrange
        let mut genome = parent.clone();

        // Act
        let summary = apply_events(&mut genome, &config, &[], &mut rng(seed), 1);

        // Assert, on the first event that grew the second Graph node
        let grew_second = compute_count(&genome, 1) == compute_count(&parent, 1) + 1;
        if summary.applied_by_operator.get(&operator) != Some(&1) || !grew_second {
            continue;
        }
        assert_eq!(compute_count(&genome, 0), compute_count(&parent, 0));
        assert_eq!(
            summary.added_node_input_classes_by_operator[&operator],
            HashMap::from([(MutationAddedNodeInputClass::Barrier, 1)]),
            "node 0 did not grow, so its food input is not the added node's"
        );
        assert_eq!(
            summary.added_node_world_inputs_by_operator[&operator],
            HashMap::from([(WorldInputKey::NeighborBarrierRing, 1)])
        );
        return;
    }
    panic!("failed to observe Graph.AddInternalGraphNode on the second node within search budget");
}

/// The first applied single event of `operator` from `parent` within the
/// seed budget, with the child it left.
fn first_applied(
    parent: &CreatureGenome,
    config: &MutationConfig,
    operator: MutationOperator,
) -> (CreatureGenome, MutationSummary) {
    (0u64..2_000)
        .find_map(|seed| {
            let mut genome = parent.clone();
            let summary = apply_events(&mut genome, config, &[], &mut rng(seed), 1);
            (summary.applied_by_operator.get(&operator) == Some(&1)).then_some((genome, summary))
        })
        .unwrap_or_else(|| panic!("failed to observe {operator:?} within search budget"))
}

/// A splice's blank detour declares nothing: its operator records class
/// `None` and an empty world-input entry, for `AddNode` and `SpliceNode`.
#[test]
fn an_applied_splice_records_class_none_and_an_empty_world_input_entry() {
    let parent = CreatureGenome::new(
        NodeId::new(0),
        vec![
            NodeGenome::new(
                NodeId::new(0),
                vec![],
                BackendDef::Graph(CgpGraphBackendDef::new_with_fixed_outputs()),
                vec![RouteTarget {
                    target_id: NodeId::new(1),
                    slot: 0,
                    gate_bias: 0.0,
                }],
            ),
            NodeGenome::new(
                NodeId::new(1),
                vec![],
                BackendDef::Graph(CgpGraphBackendDef::new_with_fixed_outputs()),
                vec![],
            ),
        ],
        crate::creature::founder::default_founder_body(),
    );
    for operator in [TopologyOperator::AddNode, TopologyOperator::SpliceNode] {
        let operator = MutationOperator::Topology(operator);
        let (child, summary) = first_applied(&parent, &forced_topology_config(), operator);

        assert_eq!(child.nodes().len(), parent.nodes().len() + 1);
        assert_eq!(
            summary.added_node_input_classes_by_operator,
            HashMap::from([(
                operator,
                HashMap::from([(MutationAddedNodeInputClass::None, 1)])
            )])
        );
        assert_eq!(
            summary.added_node_world_inputs_by_operator,
            HashMap::from([(operator, HashMap::new())])
        );
    }
}

#[test]
fn engine_with_probability_one_applies_events() {
    let mut config = SimulationConfig::default().mutation;
    config.per_unit_rate = 1.0;
    config.body_per_unit_rate = 1.0;
    let mut genome = v3alpha1_founder_genome();
    let mut r = rng(7);
    let summary = apply_events(&mut genome, &config, &[], &mut r, 3);
    assert_eq!(summary.attempted_events, 3, "must attempt exactly 3 events");
}

#[test]
fn engine_mutations_preserve_parseability() {
    let mut config = SimulationConfig::default().mutation;
    config.per_unit_rate = 1.0;
    config.body_per_unit_rate = 1.0;

    for seed in 0u64..50 {
        let mut genome = v3alpha1_founder_genome();
        let mut r = rng(seed);
        apply_events(&mut genome, &config, &[], &mut r, 4);
        assert!(
            genome.validate().is_ok(),
            "parseability violated at seed {}",
            seed
        );
    }
}

#[test]
fn engine_with_founder_genome_does_not_panic() {
    let mut config = SimulationConfig::default().mutation;
    config.per_unit_rate = 1.0;
    config.body_per_unit_rate = 1.0;

    let mut genome = v3alpha1_founder_genome();
    for seed in 0u64..1000 {
        let mut r = rng(seed);
        let summary = apply_events(&mut genome, &config, &[], &mut r, 4);
        assert_eq!(
            summary.attempted_events,
            summary.applied_events + summary.skipped_events
        );
    }
}

#[test]
fn diversity_test_mutated_clones_differ_from_original() {
    // Mutate 100 founder clones, verify 80%+ differ from original. The
    // single-event case is the low-exposure guard: the retired 1–3 rule at
    // continuation 0.2 requested one event on 80% of births (mean 1.24), so
    // one event per clone is at or below that exposure.
    let mut config = SimulationConfig::default().mutation;
    config.per_unit_rate = 1.0;
    config.body_per_unit_rate = 1.0;

    let original = crate::creature::founder::vm_decision_founder_genome();
    for events in [1, 3] {
        let mut differ_count = 0;
        for seed in 0u64..100 {
            let mut genome = original.clone();
            let mut r = rng(seed);
            apply_events(&mut genome, &config, &[], &mut r, events);
            if genome != original {
                differ_count += 1;
            }
        }
        assert!(
            differ_count >= 80,
            "at least 80% must differ at {events} event(s); got {differ_count}/100"
        );
    }
}

#[test]
fn vm_variety_test_non_noop_instructions_after_mutations() {
    use crate::genome::{BackendDef, VmInstruction};
    // After 1000 mutation passes on the same genome, non-Noop instructions must exist.
    let mut config = SimulationConfig::default().mutation;
    config.per_unit_rate = 1.0;
    config.body_per_unit_rate = 1.0;

    let mut genome = v3alpha1_founder_genome();
    for seed in 0u64..1000 {
        let mut r = rng(seed);
        apply_events(&mut genome, &config, &[], &mut r, 3);
    }
    let has_non_noop = genome.nodes().iter().any(|n| {
        if let BackendDef::Vm(ref vm) = n.backend_def() {
            vm.program.iter().any(|i| !matches!(i, VmInstruction::Noop))
        } else {
            false
        }
    });
    assert!(
        has_non_noop,
        "after 1000 mutations, VM programs must contain non-Noop instructions"
    );
}

#[test]
fn stress_parseability_10000_chained_mutations() {
    // 100 copies x 100 generations of mutation, all must pass parseability.
    let mut config = SimulationConfig::default().mutation;
    config.per_unit_rate = 1.0;
    config.body_per_unit_rate = 1.0;

    for copy in 0u64..100 {
        let mut genome = v3alpha1_founder_genome();
        for gen in 0u64..100 {
            let mut r = rng(copy * 1000 + gen);
            apply_events(&mut genome, &config, &[], &mut r, 3);
        }
        assert!(
            genome.validate().is_ok(),
            "parseability violated for copy {} after 100 generations",
            copy
        );
    }
}

#[test]
fn engine_domain_and_operator_counters_reconcile_to_global_totals() {
    let mut config = SimulationConfig::default().mutation;
    config.per_unit_rate = 1.0;
    config.body_per_unit_rate = 1.0;

    let mut genome = v3alpha1_founder_genome();
    let mut rng = rng(123);
    let summary = apply_events(&mut genome, &config, &[], &mut rng, 5);

    let attempted_by_domain: u32 = summary.attempted_by_domain.values().sum();
    let applied_by_domain: u32 = summary.applied_by_domain.values().sum();
    let attempted_by_operator: u32 = summary.attempted_by_operator.values().sum();
    let applied_by_operator: u32 = summary.applied_by_operator.values().sum();
    let skipped_by_operator: u32 = summary.skipped_by_operator.values().sum();

    // Domain-level attempts include domain-skips (no applicable operator).
    assert_eq!(attempted_by_domain, summary.attempted_events);
    assert_eq!(applied_by_domain, summary.applied_events);
    // Operator-level attempts exclude domain-skips (no operator was selected).
    // Domain-level skips: events attempted where no operator could be selected
    // (e.g., restricted mode with no decreasing operator for a domain).
    assert!(
        attempted_by_operator <= summary.attempted_events,
        "operator attempts cannot exceed total attempts"
    );
    assert_eq!(applied_by_operator, summary.applied_events);
    assert!(
        skipped_by_operator <= summary.skipped_events,
        "operator skips cannot exceed total skips"
    );
}

#[test]
fn engine_attempted_counters_cover_all_domains_and_hit_each_domain_operator_surface() {
    let mut config = SimulationConfig::default().mutation;
    config.per_unit_rate = 1.0;
    config.body_per_unit_rate = 1.0;

    let mut domain_hits = std::collections::HashMap::<MutationDomain, u64>::new();
    let mut operator_hits = std::collections::HashMap::<MutationOperator, u64>::new();

    for seed in 0u64..20_000 {
        let mut genome = crate::creature::founder::vm_decision_founder_genome();
        let mut r = rng(seed);
        let summary = apply_events(&mut genome, &config, &[], &mut r, 1);
        for (domain, count) in summary.attempted_by_domain {
            *domain_hits.entry(domain).or_insert(0) += count as u64;
        }
        for (operator, count) in summary.attempted_by_operator {
            *operator_hits.entry(operator).or_insert(0) += count as u64;
        }
    }

    for domain in BrainDomain::ALL.map(MutationDomain::from) {
        assert!(
            domain_hits.get(&domain).copied().unwrap_or(0) > 0,
            "expected attempted events for domain {:?}",
            domain
        );
    }

    let mut attempted_domains = std::collections::HashSet::new();
    for operator in operator_hits.keys().copied() {
        attempted_domains.insert(operator.domain());
    }
    for domain in BrainDomain::ALL.map(MutationDomain::from) {
        assert!(
            attempted_domains.contains(&domain),
            "expected at least one attempted operator in domain {:?}",
            domain
        );
    }
}

#[test]
fn engine_live_operators_record_every_applied_event_in_the_operator_funnel() {
    let mut config = SimulationConfig::default().mutation;
    config.per_unit_rate = 1.0;
    config.body_per_unit_rate = 1.0;
    for seed in 0..100 {
        let mut genome = v3alpha1_founder_genome();
        let summary = apply_events(&mut genome, &config, &[], &mut rng(seed), 1);
        let funnel_applied: u64 = summary
            .operator_funnel_by_operator
            .values()
            .map(|funnel| funnel.applied)
            .sum();
        assert_eq!(funnel_applied, u64::from(summary.applied_events));
    }
}

#[test]
fn engine_mesh_layer_fires_less_than_node_internal() {
    let mut config = SimulationConfig::default().mutation;
    config.per_unit_rate = 1.0;
    config.body_per_unit_rate = 1.0;
    // mesh_layer_probability defaults to 0.2

    let mut topology_attempts: u64 = 0;
    let mut total_attempts: u64 = 0;
    for seed in 0u64..20_000 {
        let mut genome = v3alpha1_founder_genome();
        let mut r = rng(seed);
        let summary = apply_events(&mut genome, &config, &[], &mut r, 1);
        topology_attempts += summary
            .attempted_by_domain
            .get(&MutationDomain::Topology)
            .copied()
            .unwrap_or(0) as u64;
        total_attempts += summary.attempted_events as u64;
    }
    let topology_ratio = topology_attempts as f64 / total_attempts as f64;
    assert!(
        topology_ratio < 0.30,
        "topology should be ~20% of attempts; got {:.1}%",
        topology_ratio * 100.0,
    );
    assert!(
        topology_ratio > 0.10,
        "topology should be ~20% of attempts; got {:.1}%",
        topology_ratio * 100.0,
    );
}

#[test]
fn engine_mesh_layer_probability_zero_never_selects_topology() {
    let mut config = SimulationConfig::default().mutation;
    config.per_unit_rate = 1.0;
    config.body_per_unit_rate = 1.0;
    config.mesh_layer_probability = 0.0;

    for seed in 0u64..1000 {
        let mut genome = v3alpha1_founder_genome();
        let mut r = rng(seed);
        let summary = apply_events(&mut genome, &config, &[], &mut r, 1);
        assert_eq!(
            summary
                .attempted_by_domain
                .get(&MutationDomain::Topology)
                .copied()
                .unwrap_or(0),
            0,
            "topology must never be selected with mesh_layer_probability=0 at seed {}",
            seed,
        );
    }
}

#[test]
fn engine_mesh_layer_probability_one_always_selects_topology() {
    let mut config = SimulationConfig::default().mutation;
    config.per_unit_rate = 1.0;
    config.body_per_unit_rate = 1.0;
    config.mesh_layer_probability = 1.0;

    for seed in 0u64..1000 {
        let mut genome = v3alpha1_founder_genome();
        let mut r = rng(seed);
        let summary = apply_events(&mut genome, &config, &[], &mut r, 1);
        assert_eq!(
            summary
                .attempted_by_domain
                .get(&MutationDomain::Topology)
                .copied()
                .unwrap_or(0),
            1,
            "topology must always be selected with mesh_layer_probability=1 at seed {}",
            seed,
        );
    }
}

#[test]
fn apply_topology_event_adds_pass_through_detour() {
    use crate::genome::BackendDef;
    use crate::mutation::topology::TopologyOperator;
    use crate::mutation::types::TargetReachability;

    let config = SimulationConfig::default().mutation;

    let mut genome = v3alpha1_founder_genome();
    let before_nodes = genome.nodes().len();
    let mut r = rng(10_001);
    let (reachability, _) = apply_event(
        &mut genome,
        TopologyOperator::AddNode.into(),
        &mut TargetSelector::reachable_only(&[], 0.0),
        &mut r,
        &config,
        &crate::config::test_sensor_context(1),
    )
    .expect("AddNode should apply");

    assert_eq!(reachability, TargetReachability::Unreachable);
    assert_eq!(genome.nodes().len(), before_nodes + 1);

    let newborn = genome.nodes().last().expect("newborn node must exist");
    match newborn.backend_def() {
        BackendDef::Vm(vm) => assert_eq!(vm.program, vec![crate::genome::VmInstruction::Halt]),
        BackendDef::Graph(graph) => assert_eq!(
            graph,
            &crate::genome::cgp::CgpGraphBackendDef::new_with_fixed_outputs()
        ),
    }
    assert!(newborn.input_refs().is_empty());
}

#[test]
fn engine_pressure_disabled_does_not_restrict() {
    use crate::mutation::types::ComplexityEffect;

    let mut config = SimulationConfig::default().mutation;
    config.per_unit_rate = 1.0;
    config.body_per_unit_rate = 1.0;
    config.genome_size_pressure_enabled = false;
    config.genome_size_cap = 1; // absurdly low cap

    // Even with a cap of 1, if pressure is disabled, increasing operators must still appear.
    let mut has_increasing = false;
    for seed in 0u64..5000 {
        let mut genome = v3alpha1_founder_genome();
        let mut r = rng(seed);
        let summary = apply_events(&mut genome, &config, &[], &mut r, 1);
        for (op, &count) in &summary.attempted_by_operator {
            if count > 0 && op.complexity_effect() == ComplexityEffect::Increasing {
                has_increasing = true;
            }
        }
        if has_increasing {
            break;
        }
    }
    assert!(
        has_increasing,
        "with pressure disabled, increasing operators must still be selected"
    );
}

#[test]
fn engine_pressure_at_cap_selects_only_decreasing() {
    use crate::mutation::types::ComplexityEffect;

    let mut config = SimulationConfig::default().mutation;
    config.per_unit_rate = 1.0;
    config.body_per_unit_rate = 1.0;
    config.genome_size_pressure_enabled = true;
    config.genome_size_cap = 1; // founder genome is well above 1

    for seed in 0u64..2000 {
        let mut genome = v3alpha1_founder_genome();
        let mut r = rng(seed);
        let summary = apply_events(&mut genome, &config, &[], &mut r, 1);
        for (op, &count) in &summary.attempted_by_operator {
            if count > 0 {
                assert_eq!(
                    op.complexity_effect(),
                    ComplexityEffect::Decreasing,
                    "at cap, only Decreasing operators allowed; got {:?} (seed {})",
                    op,
                    seed
                );
            }
        }
    }
}

/// Under restricted size pressure the Graph arm admits decreasing operators
/// only (T25.F08): every Graph operator an event tried, the one it kept and
/// every one it discarded for want of a site, is decreasing.
#[test]
fn restricted_pressure_admits_decreasing_graph_operators_only() {
    let mut config = SimulationConfig::default().mutation;
    config.per_unit_rate = 1.0;
    config.body_per_unit_rate = 1.0;
    config.genome_size_pressure_enabled = true;
    config.genome_size_cap = 1;

    let mut graph_events = 0;
    for seed in 0u64..512 {
        let mut genome = v3alpha1_founder_genome();
        let summary = apply_events(&mut genome, &config, &[0, 1, 2], &mut rng(seed), 4);
        for event in summary
            .events
            .iter()
            .filter(|event| event.domain == MutationDomain::Graph)
        {
            graph_events += 1;
            let tried = event
                .operator
                .into_iter()
                .chain(event.discarded.iter().map(|&(operator, _)| operator));
            for operator in tried {
                assert!(
                    operator.complexity_effect().is_decreasing(),
                    "restricted Graph arm admitted {operator:?} (seed {seed})"
                );
            }
        }
    }
    assert!(graph_events > 0, "the Graph arm was drawn");
}

#[test]
fn engine_restricted_vm_mutations_can_apply() {
    // Restricted VM events should be able to select and apply a Decreasing operator.
    let mut config = SimulationConfig::default().mutation;
    config.per_unit_rate = 1.0;
    config.body_per_unit_rate = 1.0;
    config.genome_size_pressure_enabled = true;
    config.genome_size_cap = 1;
    config.mesh_layer_probability = 0.0; // force node-internal only

    let mut vm_attempted: u64 = 0;
    let mut vm_applied: u64 = 0;
    for seed in 0u64..3000 {
        let mut genome = crate::creature::founder::vm_decision_founder_genome();
        let mut r = rng(seed);
        let summary = apply_events(&mut genome, &config, &[], &mut r, 1);
        vm_attempted += summary
            .attempted_by_domain
            .get(&MutationDomain::Vm)
            .copied()
            .unwrap_or(0) as u64;
        vm_applied += summary
            .applied_by_domain
            .get(&MutationDomain::Vm)
            .copied()
            .unwrap_or(0) as u64;
    }
    assert!(
        vm_attempted > 0,
        "VM domain must be attempted at least once over 3000 seeds"
    );
    assert!(
        vm_applied > 0,
        "VM domain should apply at least once when restricted"
    );
}

#[test]
fn engine_does_not_record_operator_no_applicable_skips() {
    let mut config = SimulationConfig::default().mutation;
    config.per_unit_rate = 1.0;
    config.body_per_unit_rate = 1.0;

    let mut operator_no_applicable_skips: u64 = 0;
    for seed in 0u64..2_000 {
        let mut genome = v3alpha1_founder_genome();
        let mut r = rng(seed);
        let summary = apply_events(&mut genome, &config, &[], &mut r, 1);
        for by_reason in summary.skip_reasons_by_operator.values() {
            operator_no_applicable_skips += by_reason
                .get(&MutationSkipReason::NoApplicableTarget)
                .copied()
                .unwrap_or(0) as u64;
        }
    }

    assert_eq!(
        operator_no_applicable_skips, 0,
        "operator-attributed NoApplicableTarget skips should be eliminated by applicability-aware selection"
    );
}

#[test]
fn engine_accounting_invariant_holds_with_decreasing_skips() {
    // When events are skipped due to no Decreasing operators (e.g. VM),
    // the accounting invariant must still hold.
    let mut config = SimulationConfig::default().mutation;
    config.per_unit_rate = 1.0;
    config.body_per_unit_rate = 1.0;
    config.genome_size_pressure_enabled = true;
    config.genome_size_cap = 1;

    for seed in 0u64..200 {
        let mut genome = v3alpha1_founder_genome();
        let mut r = rng(seed);
        let summary = apply_events(&mut genome, &config, &[], &mut r, 5);
        assert_eq!(
            summary.attempted_events,
            summary.applied_events + summary.skipped_events,
            "accounting invariant violated at seed {} with decreasing-only restriction",
            seed
        );
    }
}

#[test]
fn engine_pressure_accounting_invariant_holds_when_restricted() {
    let mut config = SimulationConfig::default().mutation;
    config.per_unit_rate = 1.0;
    config.body_per_unit_rate = 1.0;
    config.genome_size_pressure_enabled = true;
    config.genome_size_cap = 1;

    for seed in 0u64..100 {
        let mut genome = v3alpha1_founder_genome();
        let mut r = rng(seed);
        let summary = apply_events(&mut genome, &config, &[], &mut r, 5);
        assert_eq!(
            summary.attempted_events,
            summary.applied_events + summary.skipped_events,
            "accounting invariant violated at seed {} with pressure enabled",
            seed
        );
    }
}

#[test]
fn engine_pressure_preserves_parseability_when_restricted() {
    let mut config = SimulationConfig::default().mutation;
    config.per_unit_rate = 1.0;
    config.body_per_unit_rate = 1.0;
    config.genome_size_pressure_enabled = true;
    config.genome_size_cap = 1;

    for seed in 0u64..50 {
        let mut genome = v3alpha1_founder_genome();
        let mut r = rng(seed);
        apply_events(&mut genome, &config, &[], &mut r, 4);
        assert!(
            genome.validate().is_ok(),
            "parseability violated at seed {} with pressure enabled",
            seed
        );
    }
}

#[test]
fn engine_with_bias_1_targets_only_reachable_vm_nodes() {
    use crate::contracts::NodeId;
    use crate::genome::{BackendDef, CreatureGenome, NodeGenome, VmBackendDef, VmInstruction};

    // Build a 3-node genome: entry=0 -> 1, node 2 is unreachable.
    // All three are VM backends so VM domain mutations can target any.
    let genome = CreatureGenome::new(
        NodeId::new(0),
        vec![
            NodeGenome::new(
                NodeId::new(0),
                vec![],
                BackendDef::Vm(VmBackendDef {
                    register_count: 1,
                    constants: vec![1.0],
                    program: vec![VmInstruction::Halt],
                }),
                vec![RouteTarget {
                    target_id: NodeId::new(1),
                    slot: 0,
                    gate_bias: 0.0,
                }],
            ),
            NodeGenome::new(
                NodeId::new(1),
                vec![],
                BackendDef::Vm(VmBackendDef {
                    register_count: 1,
                    constants: vec![2.0],
                    program: vec![VmInstruction::Halt],
                }),
                vec![],
            ),
            NodeGenome::new(
                NodeId::new(2),
                vec![],
                BackendDef::Vm(VmBackendDef {
                    register_count: 1,
                    constants: vec![99.0],
                    program: vec![VmInstruction::Halt],
                }),
                vec![],
            ),
        ],
        crate::creature::founder::default_founder_body(),
    );

    // Reachable set: only nodes 0 and 1 (sorted).
    let reachable: &[usize] = &[0, 1];

    let mut config = SimulationConfig::default().mutation;
    config.per_unit_rate = 1.0;
    config.body_per_unit_rate = 1.0;
    // Force node-internal layer only (VM/Graph/InputRef).
    config.mesh_layer_probability = 0.0;
    // Set all biases to 1.0 — always pick reachable when available.
    config.reachable_bias.topology = 1.0;
    config.reachable_bias.vm = 1.0;
    config.reachable_bias.graph = 1.0;
    config.reachable_bias.input_ref = 1.0;

    // Run many mutations, snapshot node 2 each time.
    let node2_original = genome.nodes()[2].clone();
    let mut node2_ever_changed = false;
    for seed in 0u64..500 {
        let mut g = genome.clone();
        let mut r = rng(seed);
        let summary = apply_events(&mut g, &config, reachable, &mut r, 1);
        if summary.applied_events > 0 && g.nodes()[2] != node2_original {
            node2_ever_changed = true;
            break;
        }
    }
    assert!(
        !node2_ever_changed,
        "with bias=1.0, unreachable node 2 must never be targeted by VM mutations"
    );
}

#[test]
fn engine_pressure_restricted_deletions_bias_toward_unreachable_nodes() {
    use crate::contracts::NodeId;
    use crate::genome::{BackendDef, CreatureGenome, NodeGenome, VmBackendDef, VmInstruction};

    // Build a 3-node VM genome: entry=0 -> 1, node 2 is unreachable.
    // Each node has 2 instructions so VmDeleteInstruction is always applicable.
    let genome = CreatureGenome::new(
        NodeId::new(0),
        vec![
            NodeGenome::new(
                NodeId::new(0),
                vec![],
                BackendDef::Vm(VmBackendDef {
                    register_count: 1,
                    constants: vec![1.0],
                    program: vec![VmInstruction::Noop, VmInstruction::Halt],
                }),
                vec![RouteTarget {
                    target_id: NodeId::new(1),
                    slot: 0,
                    gate_bias: 0.0,
                }],
            ),
            NodeGenome::new(
                NodeId::new(1),
                vec![],
                BackendDef::Vm(VmBackendDef {
                    register_count: 1,
                    constants: vec![2.0],
                    program: vec![VmInstruction::Noop, VmInstruction::Halt],
                }),
                vec![],
            ),
            NodeGenome::new(
                NodeId::new(2),
                vec![],
                BackendDef::Vm(VmBackendDef {
                    register_count: 1,
                    constants: vec![99.0],
                    program: vec![VmInstruction::Noop, VmInstruction::Halt],
                }),
                vec![],
            ),
        ],
        crate::creature::founder::default_founder_body(),
    );

    let reachable: &[usize] = &[0, 1];

    let mut config = SimulationConfig::default().mutation;
    config.per_unit_rate = 1.0;
    config.body_per_unit_rate = 1.0;
    config.mesh_layer_probability = 0.0;
    config.genome_size_pressure_enabled = true;
    config.genome_size_cap = 1;
    config.reachable_bias.vm = 1.0;

    let mut reachable_targets = 0u64;
    let mut unreachable_targets = 0u64;
    for seed in 0u64..3000 {
        let mut g = genome.clone();
        let mut r = rng(seed);
        let summary = apply_events(&mut g, &config, reachable, &mut r, 1);
        reachable_targets += summary.reachable_target_events as u64;
        unreachable_targets += summary.unreachable_target_events as u64;
    }

    assert!(
        reachable_targets + unreachable_targets > 0,
        "expected at least one reachability-classified mutation event"
    );
    assert!(
        unreachable_targets > reachable_targets,
        "restricted deletions should favor unreachable targets under inverted pressure bias; reachable={}, unreachable={}",
        reachable_targets,
        unreachable_targets
    );
}

// ── T11.F19 / T11.F20: the per-unit supply rule ─────────────────────────

/// Both chromosomes at `rate`.
fn per_unit_config(rate: f64) -> MutationConfig {
    MutationConfig {
        per_unit_rate: rate,
        body_per_unit_rate: rate,
        ..MutationConfig::default()
    }
}

/// The default rule on the founder, each chromosome at its own rate: the
/// brain's 80 units at `per_unit_rate` (0.485 / 87) and the body's 7 genes at
/// `body_per_unit_rate`, so `80 × per_unit_rate + 7 × body_per_unit_rate`
/// requested events per birth, with each Binomial's spread.
#[test]
fn per_unit_supply_founder_mean_matches_rate_times_genome_size() {
    let config = MutationConfig::default();
    let units = ChromosomeUnits::of(&v3alpha1_founder_genome());
    assert_eq!((units.brain, units.body), (80, 7));
    let expected = config.per_unit_rate * f64::from(units.brain)
        + config.body_per_unit_rate * f64::from(units.body);
    let mut random = rng(20_260_914);
    let births = 200_000u32;
    let mut events = 0u64;
    let mut zero = 0u32;
    for _ in 0..births {
        let count = requested_event_count(config.per_unit_rate, units.brain, &mut random)
            + requested_event_count(config.body_per_unit_rate, units.body, &mut random);
        events += u64::from(count);
        zero += u32::from(count == 0);
    }
    // Fixed seed and tolerances wider than six standard errors at this sample size.
    assert!((events as f64 / f64::from(births) - expected).abs() < 0.015);
    let expected_zero = (1.0 - config.per_unit_rate).powi(units.brain as i32)
        * (1.0 - config.body_per_unit_rate).powi(units.body as i32);
    assert!((f64::from(zero) / f64::from(births) - expected_zero).abs() < 0.01);
}

/// Every birth on the per-unit rule with rate 0.0 is a clone.
#[test]
fn per_unit_supply_rate_zero_returns_zero_summary() {
    let config = per_unit_config(0.0);
    let mut genome = v3alpha1_founder_genome();
    let before = genome.clone();
    let summary = MutationEngine::apply_mutations(&mut genome, &config, &[], &mut rng(7)).0;
    assert_eq!(summary.attempted_events, 0);
    assert_eq!(summary.applied_events, 0);
    assert_eq!(summary.skipped_events, 0);
    assert_eq!(genome, before);
}

proptest::proptest! {
    /// `0 <= requested <= units` for the caller-supplied unit count, and the
    /// endpoints are exact.
    #[test]
    fn per_unit_supply_is_bounded_by_the_unit_count(
        seed in proptest::prelude::any::<u64>(), units in 0u32..400, rate in 0.0f64..=1.0,
    ) {
        let config = per_unit_config(rate);
        let requested = requested_event_count(config.per_unit_rate, units, &mut rng(seed));
        proptest::prop_assert!(requested <= units);
        proptest::prop_assert_eq!(requested_event_count(0.0, units, &mut rng(seed)), 0);
        proptest::prop_assert_eq!(requested_event_count(1.0, units, &mut rng(seed)), units);
    }

    /// The engine attempts exactly the drawn brain count on the brain's
    /// units, then at most the body's units of body events, every one
    /// applied, and the accounting invariant holds.
    #[test]
    fn per_unit_supply_engine_accounting(
        seed in proptest::prelude::any::<u64>(), rate in 0.0f64..=0.05,
    ) {
        let config = per_unit_config(rate);
        let founder = v3alpha1_founder_genome();
        let requested = requested_event_count(config.per_unit_rate, founder.brain_units(), &mut rng(seed));
        let summary = MutationEngine::apply_mutations(&mut founder.clone(), &config, &[], &mut rng(seed)).0;
        let body = summary.attempted_by_domain.get(&MutationDomain::Body).copied().unwrap_or(0);
        proptest::prop_assert_eq!(summary.attempted_events - body, requested);
        proptest::prop_assert!(body <= BodyGenome::UNITS);
        proptest::prop_assert_eq!(summary.applied_by_domain.get(&MutationDomain::Body).copied().unwrap_or(0), body);
        proptest::prop_assert_eq!(summary.attempted_events, summary.applied_events + summary.skipped_events);
    }

    /// The production entry point is the unit-count entry point on the
    /// genome's own chromosome units: same summary, same child, same stream.
    #[test]
    fn production_supply_draws_on_the_genome_s_own_size(
        seed in proptest::prelude::any::<u64>(), rate in 0.0f64..=0.05,
    ) {
        let config = per_unit_config(rate);
        let founder = v3alpha1_founder_genome();
        let (mut own, mut explicit) = (founder.clone(), founder.clone());
        let (mut own_rng, mut explicit_rng) = (rng(seed), rng(seed));
        let own_summary = MutationEngine::apply_mutations_in(&mut own, &config, &crate::creature::body::default_body_ranges(), &[], ParentExecuted::NONE, &mut own_rng, &crate::config::test_sensor_context(1)).0;
        let explicit_summary = MutationEngine::apply_mutations_on_units(&mut explicit, ChromosomeUnits::of(&founder), &config, &crate::creature::body::default_body_ranges(), &[], ParentExecuted::NONE, &mut explicit_rng, &crate::config::test_sensor_context(1)).0;
        proptest::prop_assert_eq!(own_summary.attempted_events, explicit_summary.attempted_events);
        proptest::prop_assert_eq!(own_summary.applied_events, explicit_summary.applied_events);
        proptest::prop_assert_eq!(own_summary.events, explicit_summary.events);
        proptest::prop_assert_eq!(own, explicit);
        proptest::prop_assert_eq!(own_rng.gen::<u64>(), explicit_rng.gen::<u64>());
    }

    /// The requested count depends on the supplied units, the rate, and the
    /// stream, never on the genome it mutates: the instruments' draw on a
    /// fixed unit count is the same whatever the walked genome's size.
    #[test]
    fn a_supplied_unit_count_ignores_the_genome_size(
        seed in proptest::prelude::any::<u64>(), units in 0u32..200, rate in 0.0f64..=0.05,
    ) {
        let config = per_unit_config(rate);
        let expected = requested_event_count(config.per_unit_rate, units, &mut rng(seed));
        for mut genome in [v3alpha1_founder_genome(), core_and_junk_genome()] {
            let summary = MutationEngine::apply_mutations_on_units(&mut genome, crate::mutation::engine::ChromosomeUnits { brain: units, body: 0 }, &config, &crate::creature::body::default_body_ranges(), &[], ParentExecuted::NONE, &mut rng(seed), &crate::config::test_sensor_context(1)).0;
            proptest::prop_assert_eq!(summary.attempted_events, expected);
        }
    }
}

/// Rate 1.0 on N units requests exactly N events, the retired min = max = N
/// at trigger 1.0 (T11.F20).
#[test]
fn rate_one_on_n_units_requests_exactly_n_events() {
    let config = per_unit_config(1.0);
    for events in [0u32, 1, 3, 6] {
        let summary = apply_events(
            &mut v3alpha1_founder_genome(),
            &config,
            &[],
            &mut rng(u64::from(events)),
            events,
        );
        assert_eq!(summary.attempted_events, events);
        assert_eq!(
            summary.attempted_events,
            summary.applied_events + summary.skipped_events
        );
    }
}

// ── T11.F17: executed-biased targeting ───────────────────────────────────

/// A two-node executed core (entry chained to one successor) plus three
/// disconnected junk nodes carrying distinct VM constants.
fn core_and_junk_genome() -> CreatureGenome {
    let vm_node = |id: u32, constant: f32, target: Option<u32>| {
        NodeGenome::new(
            NodeId::new(id),
            vec![InputReference::World(WorldInputKey::FoodHere {
                type_idx: crate::config::OrdinaryFoodTypeId::default(),
            })],
            BackendDef::Vm(crate::genome::VmBackendDef {
                register_count: 4,
                constants: vec![constant],
                program: vec![
                    crate::genome::VmInstruction::LoadConst {
                        dst: 0,
                        const_idx: 0,
                    },
                    crate::genome::VmInstruction::Halt,
                ],
            }),
            target.map_or_else(Vec::new, |id| {
                vec![RouteTarget {
                    target_id: NodeId::new(id),
                    slot: 0,
                    gate_bias: 0.0,
                }]
            }),
        )
    };
    CreatureGenome::new(
        NodeId::new(0),
        vec![
            vm_node(0, 1.0, Some(1)),
            vm_node(1, 2.0, None),
            vm_node(2, 3.0, None),
            vm_node(3, 4.0, None),
            vm_node(4, 5.0, None),
        ],
        crate::creature::founder::default_founder_body(),
    )
}

/// Requested events per birth under [`node_internal_config`].
const NODE_INTERNAL_EVENTS: u32 = 4;

/// Node-internal events only, at rate 1.0 so [`NODE_INTERNAL_EVENTS`] units
/// request exactly that many events.
fn node_internal_config(executed_bias: f64) -> MutationConfig {
    MutationConfig {
        per_unit_rate: 1.0,
        body_per_unit_rate: 1.0,
        mesh_layer_probability: 0.0,
        executed_bias,
        ..SimulationConfig::default().mutation
    }
}

#[test]
fn full_executed_bias_leaves_junk_nodes_untouched_and_counts_every_target() {
    let subject = core_and_junk_genome();
    let config = node_internal_config(1.0);
    let mut mutated_core = 0;
    for seed in 0..60 {
        let mut genome = subject.clone();
        let summary = MutationEngine::apply_mutations_on_units(
            &mut genome,
            crate::mutation::engine::ChromosomeUnits {
                brain: NODE_INTERNAL_EVENTS,
                body: 0,
            },
            &config,
            &crate::creature::body::default_body_ranges(),
            &[0, 1],
            ParentExecuted::Indices(&[0, 1]),
            &mut rng(seed),
            &crate::config::test_sensor_context(1),
        )
        .0;
        assert_eq!(
            genome.nodes()[2..],
            subject.nodes()[2..],
            "seed {seed}: junk nodes are never targeted at executed bias 1.0"
        );
        assert_eq!(
            summary.executed_target_events,
            summary.applied_events - summary.not_applicable_events,
            "seed {seed}: every applied targeted event landed on an executed node"
        );
        mutated_core += u32::from(genome.nodes()[..2] != subject.nodes()[..2]);
    }
    assert!(
        mutated_core > 0,
        "the core must actually receive mutations in this fixture"
    );
}

#[test]
fn zero_executed_bias_reaches_junk_nodes_in_the_same_fixture() {
    let subject = core_and_junk_genome();
    let config = node_internal_config(0.0);
    let mut junk_hits = 0;
    let mut off_core_targets = 0;
    for seed in 0..60 {
        let mut genome = subject.clone();
        let summary = MutationEngine::apply_mutations_on_units(
            &mut genome,
            crate::mutation::engine::ChromosomeUnits {
                brain: NODE_INTERNAL_EVENTS,
                body: 0,
            },
            &config,
            &crate::creature::body::default_body_ranges(),
            &[0, 1],
            ParentExecuted::Indices(&[0, 1]),
            &mut rng(seed),
            &crate::config::test_sensor_context(1),
        )
        .0;
        junk_hits += u32::from(genome.nodes()[2..] != subject.nodes()[2..]);
        // The counter reports membership, so without the layer some targeted
        // events still land on the core and some land off it.
        off_core_targets +=
            summary.applied_events - summary.not_applicable_events - summary.executed_target_events;
    }
    assert!(
        junk_hits > 0,
        "without the executed layer, junk nodes are ordinary targets"
    );
    assert!(
        off_core_targets > 0,
        "without the executed layer, targets land outside the executed core"
    );
}

/// While every eligible node is one the parent executed, the draw and its RNG
/// consumption are exactly the pre-T11.F17 ones. A single-event birth from an
/// all-executed parent therefore always matches; a multi-event birth can
/// diverge, because an earlier event that adds a mesh node leaves the later
/// events with an eligible node the parent never executed. That is the
/// intended behavior and the reason a founder's births are not *all*
/// byte-identical to before this feature.
#[test]
fn an_all_executed_eligible_set_reproduces_the_pre_feature_draw_byte_for_byte() {
    let founder = v3alpha1_founder_genome();
    let reachable = crate::genome::analysis::mesh_reachable_nodes(&founder);
    let all_nodes: Vec<usize> = (0..founder.nodes().len()).collect();
    assert_eq!(
        reachable, all_nodes,
        "the founder's whole mesh is reachable"
    );
    let production = SimulationConfig::default().mutation;
    let single_event = MutationConfig {
        per_unit_rate: 1.0,
        body_per_unit_rate: 1.0,
        ..production.clone()
    };

    // Rate 1.0 on one unit is exactly one event; production draws on the
    // founder's own size.
    for (config, units) in [(&single_event, 1), (&production, founder.genome_size())] {
        let plain = MutationConfig {
            executed_bias: 0.0,
            ..config.clone()
        };
        let mut divergent = 0;
        for seed in 0..3_000 {
            let mut with_layer = founder.clone();
            let mut layer_rng = rng(seed);
            let summary = MutationEngine::apply_mutations_on_units(
                &mut with_layer,
                crate::mutation::engine::ChromosomeUnits {
                    brain: units,
                    body: 0,
                },
                config,
                &crate::creature::body::default_body_ranges(),
                &reachable,
                ParentExecuted::Indices(&all_nodes),
                &mut layer_rng,
                &crate::config::test_sensor_context(1),
            )
            .0;

            let mut without_layer = founder.clone();
            let mut plain_rng = rng(seed);
            MutationEngine::apply_mutations_on_units(
                &mut without_layer,
                crate::mutation::engine::ChromosomeUnits {
                    brain: units,
                    body: 0,
                },
                &plain,
                &crate::creature::body::default_body_ranges(),
                &reachable,
                ParentExecuted::NONE,
                &mut plain_rng,
                &crate::config::test_sensor_context(1),
            );
            // Same offspring *and* the same position in the RNG stream.
            let identical =
                with_layer == without_layer && layer_rng.gen::<u64>() == plain_rng.gen::<u64>();
            if identical {
                assert_eq!(
                    summary.executed_target_events, summary.reachable_target_events,
                    "seed {seed}: every target of an all-executed parent is executed"
                );
                continue;
            }
            divergent += 1;
            assert!(
                summary.applied_events >= 2,
                "seed {seed}: only a later event in a multi-event birth can diverge"
            );
        }
        if units == 1 {
            assert_eq!(divergent, 0, "single-event births never diverge");
        } else {
            assert!(
                divergent > 0,
                "the production sweep must exercise mid-birth mesh growth"
            );
            assert!(
                divergent < 60,
                "divergence is confined to mesh-growing multi-event births, got {divergent}/3000"
            );
        }
    }
}

#[test]
fn size_pressure_restriction_disables_the_executed_layer() {
    let subject = core_and_junk_genome();
    let restricted = MutationConfig {
        genome_size_pressure_enabled: true,
        genome_size_cap: 1,
        ..node_internal_config(1.0)
    };
    let reference = MutationConfig {
        executed_bias: 0.0,
        ..restricted.clone()
    };
    let mut differed_without_pressure = 0;
    for seed in 0..40 {
        let mut restricted_child = subject.clone();
        let mut restricted_rng = rng(seed);
        let summary = MutationEngine::apply_mutations_on_units(
            &mut restricted_child,
            crate::mutation::engine::ChromosomeUnits {
                brain: NODE_INTERNAL_EVENTS,
                body: 0,
            },
            &restricted,
            &crate::creature::body::default_body_ranges(),
            &[0, 1],
            ParentExecuted::Indices(&[0, 1]),
            &mut restricted_rng,
            &crate::config::test_sensor_context(1),
        )
        .0;
        let mut reference_child = subject.clone();
        let mut reference_rng = rng(seed);
        let reference_summary = MutationEngine::apply_mutations_on_units(
            &mut reference_child,
            crate::mutation::engine::ChromosomeUnits {
                brain: NODE_INTERNAL_EVENTS,
                body: 0,
            },
            &reference,
            &crate::creature::body::default_body_ranges(),
            &[0, 1],
            ParentExecuted::Indices(&[0, 1]),
            &mut reference_rng,
            &crate::config::test_sensor_context(1),
        )
        .0;
        assert_eq!(
            restricted_child, reference_child,
            "seed {seed}: under restriction the executed bias is 0.0"
        );
        assert_eq!(restricted_rng.gen::<u64>(), reference_rng.gen::<u64>());
        assert_eq!(
            summary.executed_target_events,
            reference_summary.executed_target_events
        );

        // Without size pressure the same seed does take the executed layer.
        let mut unpressured = subject.clone();
        MutationEngine::apply_mutations_on_units(
            &mut unpressured,
            crate::mutation::engine::ChromosomeUnits {
                brain: NODE_INTERNAL_EVENTS,
                body: 0,
            },
            &node_internal_config(1.0),
            &crate::creature::body::default_body_ranges(),
            &[0, 1],
            ParentExecuted::Indices(&[0, 1]),
            &mut rng(seed),
            &crate::config::test_sensor_context(1),
        );
        differed_without_pressure += u32::from(unpressured != restricted_child);
    }
    assert!(
        differed_without_pressure > 0,
        "the fixture must distinguish restricted from unrestricted targeting"
    );
}

#[test]
fn a_zero_event_birth_never_resolves_the_parent_dispatch_record() {
    let calls = std::cell::Cell::new(0_u32);
    let query = |_window: u64| {
        calls.set(calls.get() + 1);
        vec![0]
    };
    let mut config = SimulationConfig::default().mutation;
    config.disable_supply();
    let mut genome = v3alpha1_founder_genome();
    let summary = MutationEngine::apply_mutations_in(
        &mut genome,
        &config,
        &crate::creature::body::default_body_ranges(),
        &[0],
        ParentExecuted::Query(&query),
        &mut rng(1),
        &crate::config::test_sensor_context(1),
    )
    .0;
    assert_eq!(summary.attempted_events, 0);
    assert_eq!(summary.executed_target_events, 0);
    assert_eq!(calls.get(), 0, "a zero-event birth never calls the query");
}

#[test]
fn a_birth_with_events_asks_the_parent_query_once_for_the_configured_window() {
    let windows = std::cell::RefCell::new(Vec::new());
    let query = |window: u64| {
        windows.borrow_mut().push(window);
        vec![0]
    };
    let config = MutationConfig {
        per_unit_rate: 1.0,
        body_per_unit_rate: 1.0,
        ..SimulationConfig::default().mutation
    };
    let mut genome = v3alpha1_founder_genome();
    let summary = MutationEngine::apply_mutations_in(
        &mut genome,
        &config,
        &crate::creature::body::default_body_ranges(),
        &[0],
        ParentExecuted::Query(&query),
        &mut rng(1),
        &crate::config::test_sensor_context(1),
    )
    .0;
    assert!(summary.attempted_events > 0);
    assert_eq!(*windows.borrow(), vec![config.executed_window_ticks]);
}

#[test]
fn production_supply_keeps_all_operator_families_enabled() {
    let config = MutationConfig::default();
    assert!(config.mesh_layer_probability > 0.0 && config.mesh_layer_probability < 1.0);
    assert!(!config.genome_size_pressure_enabled);
    assert!(TopologyOperator::ALL.iter().all(|op| op.weight() > 0));
    assert!(VmOperator::ALL.iter().all(|op| op.weight() > 0));
    assert!(GraphOperator::ALL.iter().all(|op| op.weight() > 0));
    assert!(InputRefOperator::ALL.iter().all(|op| op.weight() > 0));
}

/// A configuration that draws exactly one node-internal event per birth.
fn single_node_internal_event_config() -> MutationConfig {
    let mut config = SimulationConfig::default().mutation;
    config.per_unit_rate = 1.0;
    config.body_per_unit_rate = 1.0;
    config.mesh_layer_probability = 0.0;
    config
}

/// The first seed in `0..2_000` whose single event lands on `domain`, with
/// that birth's summary.
fn first_event_in_domain(
    genome: &CreatureGenome,
    config: &MutationConfig,
    domain: MutationDomain,
) -> MutationSummary {
    for seed in 0u64..2_000 {
        let summary = apply_events(&mut genome.clone(), config, &[0], &mut rng(seed), 1);
        if summary
            .events
            .first()
            .is_some_and(|event| event.domain == domain)
        {
            return summary;
        }
    }
    panic!("no seed drew the {domain:?} domain");
}

/// T13.F03 re-pin: this fixture used to assert that every decreasing Graph
/// operator selected the edgeless module and only then reported no site.
/// The applicable set is now empty for all of them, so the event is a
/// no-eligible-node skip carrying no pick at all.
#[test]
fn a_module_with_no_applicable_site_is_never_selected() {
    // Size pressure at the cap leaves only decreasing Graph operators, and an
    // edgeless Graph node offers none of them a site.
    let mut config = single_node_internal_event_config();
    config.genome_size_pressure_enabled = true;
    config.genome_size_cap = 1;
    let genome = single_graph_genome_with_inputs(vec![]);
    let summary = first_event_in_domain(&genome, &config, MutationDomain::Graph);
    assert_eq!(summary.attempted_events, 1);
    assert_eq!(summary.skipped_events, 1);
    let [event] = &summary.events[..] else {
        panic!("one event: {:?}", summary.events);
    };
    assert_eq!(event.domain, MutationDomain::Graph);
    assert_eq!(event.operator, None);
    assert_eq!(event.target, None);
    assert_eq!(
        event.outcome,
        MutationEventOutcome::Skipped(MutationSkipReason::NoApplicableTarget)
    );
    // Every operator of the domain was tried and thrown away, and none of
    // them drew a node before doing so.
    assert!(!event.discarded.is_empty());
    assert!(event
        .discarded
        .iter()
        .all(|&(operator, _)| operator.domain() == MutationDomain::Graph));
    assert!(
        event.discarded.iter().all(|&(_, pick)| pick.is_none()),
        "no operator selected a module it cannot apply to: {:?}",
        event.discarded
    );
    let operators: BTreeSet<MutationOperator> = event
        .discarded
        .iter()
        .map(|&(operator, _)| operator)
        .collect();
    assert_eq!(
        operators.len(),
        event.discarded.len(),
        "no operator retried"
    );
}

/// The other half of the flip: beside the edgeless module, a module that has
/// an edge takes every edge operator's event.
#[test]
fn an_edge_operator_selects_the_module_that_has_an_edge() {
    let config = single_node_internal_event_config();
    let mut genome = single_graph_genome_with_inputs(vec![]);
    let mut edged = genome.nodes()[0].clone();
    edged.node_id = NodeId::new(1);
    let BackendDef::Graph(def) = edged.backend_edit().1 else {
        panic!("fixture must be a Graph module");
    };
    def.push_edge(
        EdgeSurface::SinkInput(0),
        GraphEdge::new(
            GraphSource::SharedMemory {
                slot: 0,
                previous: false,
            },
            0.5,
        ),
    );
    genome.append_node(edged);

    let edge_operators = [
        MutationOperator::Graph(GraphOperator::RemoveGraphEdge),
        MutationOperator::Graph(GraphOperator::RetargetGraphEdge),
        MutationOperator::Graph(GraphOperator::AlterGraphEdgeWeight),
    ];
    let mut applied = 0;
    for seed in 0u64..2_000 {
        let summary = apply_events(&mut genome.clone(), &config, &[0], &mut rng(seed), 1);
        for event in &summary.events {
            let Some(operator) = event.operator else {
                continue;
            };
            if !edge_operators.contains(&operator) {
                continue;
            }
            assert!(event.outcome.is_applied(), "{event:?}");
            assert_eq!(
                event.target,
                Some(NodeId::new(1)),
                "an edge operator must reach the module that has the edge: {event:?}"
            );
            applied += 1;
        }
    }
    assert!(applied > 0, "no seed drew an edge operator");
}

#[test]
fn an_event_with_no_eligible_node_records_no_target() {
    // The same domain on a genome carrying no Graph node: nothing is ever
    // selected, so the record carries no target at all.
    let config = single_node_internal_event_config();
    let genome = CreatureGenome::new(
        NodeId::new(0),
        vec![NodeGenome::new(
            NodeId::new(0),
            Vec::new(),
            BackendDef::Vm(crate::genome::VmBackendDef {
                register_count: 1,
                constants: Vec::new(),
                program: vec![crate::genome::VmInstruction::Halt],
            }),
            Vec::new(),
        )],
        crate::creature::founder::default_founder_body(),
    );
    let summary = first_event_in_domain(&genome, &config, MutationDomain::Graph);
    let [event] = &summary.events[..] else {
        panic!("one event: {:?}", summary.events);
    };
    assert_eq!(event.domain, MutationDomain::Graph);
    assert_eq!(event.operator, None);
    assert_eq!(event.target, None);
    assert_eq!(
        event.outcome,
        MutationEventOutcome::Skipped(MutationSkipReason::NoApplicableTarget)
    );
    assert!(!event.discarded.is_empty());
    assert!(
        event.discarded.iter().all(|&(_, pick)| pick.is_none()),
        "nothing was ever selected: {:?}",
        event.discarded
    );
}

/// T13.F03 re-pin: the discarded edge operators no longer carry the edgeless
/// module as their pick, because they never select it. The T13.F01 fact the
/// fixture exists for — a discard survives the retry that applied — is
/// unchanged.
#[test]
fn a_discarded_operator_stays_visible_when_a_later_operator_applied() {
    // An edgeless Graph node offers the edge operators no site, so they are
    // discarded without a pick; the engine then retries another Graph
    // operator, which applies.
    let config = single_node_internal_event_config();
    let genome = single_graph_genome_with_inputs(vec![]);
    let mut seen = 0;
    let mut edge_operator_discarded = 0;
    for seed in 0u64..2_000 {
        let summary = apply_events(&mut genome.clone(), &config, &[0], &mut rng(seed), 1);
        let Some(event) = summary.events.first() else {
            continue;
        };
        if event.domain != MutationDomain::Graph
            || !event.outcome.is_applied()
            || event.discarded.is_empty()
        {
            continue;
        }
        seen += 1;
        assert!(
            event.operator.is_some(),
            "an applied event names its operator"
        );
        assert!(
            event
                .discarded
                .iter()
                .all(
                    |&(operator, pick)| operator.domain() == MutationDomain::Graph
                        && pick.is_none()
                ),
            "no discarded operator selected the edgeless module: {event:?}"
        );
        edge_operator_discarded += u32::from(event.discarded.iter().any(|&(operator, _)| {
            matches!(
                operator,
                MutationOperator::Graph(GraphOperator::RemoveGraphEdge)
                    | MutationOperator::Graph(GraphOperator::RetargetGraphEdge)
                    | MutationOperator::Graph(GraphOperator::AlterGraphEdgeWeight)
                    | MutationOperator::Graph(GraphOperator::CopyNodeInputs)
            )
        }));
    }
    assert!(seen > 0, "no seed applied after discarding an operator");
    assert!(
        edge_operator_discarded > 0,
        "no applied event discarded an operator that needs an edge"
    );
}

#[test]
fn an_applied_event_records_the_node_the_genome_carried_before_it() {
    let config = forced_topology_config();
    let founder = v3alpha1_founder_genome();
    let before: Vec<NodeId> = founder.nodes().iter().map(|node| node.node_id).collect();
    let mut applied = 0;
    for seed in 0u64..200 {
        let summary = apply_events(&mut founder.clone(), &config, &[0], &mut rng(seed), 1);
        for event in &summary.events {
            if let Some(target) = event.target {
                assert!(before.contains(&target), "{event:?}");
            }
            if event.outcome.is_applied() {
                applied += 1;
                assert!(event.operator.is_some());
            }
        }
    }
    assert!(applied > 0, "the fixture must apply some events");
}

proptest::proptest! {
    /// Every attempted event leaves exactly one record, and the records
    /// reconcile with the applied/skipped totals and each operator's funnel.
    #[test]
    fn event_records_agree_with_the_totals_and_the_operator_funnels(
        seed in proptest::prelude::any::<u64>(),
        events in 1u32..12,
        mesh_layer in 0.0f64..=1.0,
        restricted in proptest::prelude::any::<bool>(),
    ) {
        let base = SimulationConfig::default().mutation;
        let config = MutationConfig {
            per_unit_rate: 1.0,
            body_per_unit_rate: 1.0,
            mesh_layer_probability: mesh_layer,
            genome_size_pressure_enabled: restricted,
            genome_size_cap: if restricted { 1 } else { base.genome_size_cap },
            ..base
        };
        let summary = apply_events(
            &mut v3alpha1_founder_genome(), &config, &[0], &mut rng(seed), events);

        proptest::prop_assert_eq!(summary.events.len(), summary.attempted_events as usize);
        let applied = summary.events.iter().filter(|e| e.outcome.is_applied()).count();
        proptest::prop_assert_eq!(applied, summary.applied_events as usize);
        proptest::prop_assert_eq!(
            summary.events.len() - applied, summary.skipped_events as usize);

        for (&operator, funnel) in &summary.operator_funnel_by_operator {
            let owned: Vec<_> = summary.events.iter()
                .filter(|e| e.operator == Some(operator)).collect();
            proptest::prop_assert_eq!(owned.len() as u64, funnel.attempted);
            proptest::prop_assert_eq!(
                owned.iter().filter(|e| e.outcome.is_applied()).count() as u64, funnel.applied);
            proptest::prop_assert_eq!(
                owned.iter().filter(|e| !e.outcome.is_applied()).count() as u64, funnel.skipped);
        }
        // A record naming no operator is a domain-exhausted skip, and it is
        // the only kind of record that carries no operator.
        for event in &summary.events {
            // Every discarded operator belongs to the event's domain, is
            // discarded at most once, and never repeats the accepted operator.
            let mut seen = std::collections::BTreeSet::new();
            for &(operator, _) in &event.discarded {
                proptest::prop_assert_eq!(operator.domain(), event.domain);
                proptest::prop_assert!(seen.insert(operator));
                proptest::prop_assert_ne!(Some(operator), event.operator);
            }
            if event.operator.is_none() {
                // A domain-exhausted event discarded every operator it tried
                // and carries the first node any of them selected.
                proptest::prop_assert!(!event.discarded.is_empty());
                proptest::prop_assert_eq!(
                    event.target, event.discarded.iter().find_map(|&(_, pick)| pick));
            }
            proptest::prop_assert!(event.operator.is_some() || matches!(
                event.outcome,
                MutationEventOutcome::Skipped(MutationSkipReason::NoApplicableTarget)));
            proptest::prop_assert_eq!(
                event.operator.map(MutationOperator::domain).unwrap_or(event.domain),
                event.domain);
        }
    }
}

/// A rejected event restores the draft and reports nothing, so its
/// inheritance mapping never reaches the birth's (T29.F01 invariant 5).
#[test]
fn a_rejected_event_restores_the_draft_and_reports_no_mapping() {
    use crate::genome::cgp::{ComputeNode, ComputeNodeKind};
    let mut original = single_graph_genome_with_inputs(vec![]);
    let BackendDef::Graph(def) = original.node_mut(0).unwrap().into_backend_edit().1 else {
        unreachable!()
    };
    let _ = def.append_compute_node(ComputeNode::new(
        ComputeNodeKind::Add,
        vec![GraphEdge::new(
            GraphSource::SharedMemory {
                slot: 0,
                previous: false,
            },
            0.5,
        )],
    ));
    let mut config = SimulationConfig::default().mutation;
    config.per_unit_rate = 1.0;
    config.body_per_unit_rate = 1.0;
    // A duplicate node id fails the parseability gate after the edit.
    original.append_node(original.nodes()[0].clone());
    let before = original.clone();
    assert_eq!(
        apply_event(
            &mut original,
            GraphOperator::AlterGraphEdgeWeight.into(),
            &mut TargetSelector::reachable_only(&[0], 1.0),
            &mut rng(9),
            &config,
            &crate::config::test_sensor_context(1)
        ),
        Err(MutationSkipReason::ParseabilityViolation)
    );
    assert_eq!(original, before);
}
