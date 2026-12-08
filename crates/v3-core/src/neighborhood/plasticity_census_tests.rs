use std::collections::BTreeSet;

use super::*;
use crate::config::FounderProfile;
use crate::contracts::votes::VoteSink;
use crate::contracts::NodeId;
use crate::contracts::OutcomeChannel;
use crate::creature::founder::founder_genome;
use crate::genome::analysis::mesh_reachable_nodes;
use crate::genome::cgp::test_support::plastic_node;
use crate::genome::cgp::{
    validate_graph, CgpGraphBackendDef, ComputeNode, ComputeNodeKind, EdgeOccurrence, GraphEdge,
    GraphInvariantViolation, GraphSource, OutputSinkKind,
};
use crate::genome::{BackendDef, CreatureGenome, Learning, NodeGenome, RewardModulationConfig};
use crate::runtime::state::GraphRuntimeState;

/// A reward-modulated learning listening to `channel`.
fn listening(rule: HebbianRule, channel: OutcomeChannel) -> Learning {
    Learning {
        modulation: Some(RewardModulationConfig {
            reward_source: channel,
            trace_decay: 0.5,
            expectation_rate: 0.0,
        }),
        ..plastic(rule, false, false)
    }
}

fn plastic(rule: HebbianRule, reward_modulated: bool, lamarckian: bool) -> Learning {
    Learning {
        rule,
        learning_rate: 0.1,
        weight_clamp: 2.0,
        lamarckian,
        modulation: reward_modulated.then_some(RewardModulationConfig {
            reward_source: OutcomeChannel::EnergyDelta,
            trace_decay: 0.5,
            expectation_rate: 0.0,
        }),
        retention: 1.0,
    }
}

fn node(plasticity: Option<Learning>, weights: &[f32]) -> ComputeNode {
    plastic_node(
        ComputeNodeKind::Add,
        weights
            .iter()
            .enumerate()
            .map(|(slot, &weight)| {
                GraphEdge::new(
                    GraphSource::SharedMemory {
                        slot: slot as u8,
                        previous: false,
                    },
                    weight,
                )
            })
            .collect(),
        plasticity,
    )
}

fn genome_of(def: CgpGraphBackendDef) -> CreatureGenome {
    CreatureGenome::new(
        NodeId::new(0),
        vec![NodeGenome::new(
            NodeId::new(0),
            vec![],
            BackendDef::Graph(def),
            vec![],
        )],
        crate::creature::founder::default_founder_body(),
    )
}

fn graph_genome(compute_nodes: Vec<ComputeNode>) -> CreatureGenome {
    genome_of(CgpGraphBackendDef::new_with_fixed_outputs().with_compute_nodes(compute_nodes))
}

/// The learned state of `genome` with its plastic slots of mesh node 0, in
/// canonical order, set to `learned` (the backend visited), or unvisited
/// when `learned` is `None`.
fn learned_state(genome: &CreatureGenome, learned: Option<&[f32]>) -> GraphRuntimeState {
    let mut state =
        GraphRuntimeState::for_genome(genome, &crate::genome::learning::Seeds::default());
    for (slot, &value) in learned.unwrap_or(&[]).iter().enumerate() {
        state.learned.set_slot(0, slot, value, 0.0);
    }
    state
}

fn census_of(
    genome: &CreatureGenome,
    reachable: &[usize],
    learned: Option<&[f32]>,
) -> PlasticityCensus {
    let state = learned_state(genome, learned);
    PlasticityCensus::observe([(reachable, state.learned())])
}

const HEBBIAN: usize = 0;
const REWARD: usize = 1;
const COMPUTE: usize = 0;
const SINK: usize = 1;

#[test]
fn every_attribute_key_is_distinct() {
    let rules: BTreeSet<_> = HebbianRule::ALL.iter().map(|rule| rule.as_key()).collect();
    assert_eq!(rules.len(), HebbianRule::ALL.len());
    assert_eq!(
        HebbianRule::ALL.map(HebbianRule::as_key),
        ["classic", "oja", "anti_hebb", "covariance"]
    );
    for (index, &rule) in HebbianRule::ALL.iter().enumerate() {
        assert_eq!(rule as usize, index);
    }
    for keys in [LEARNING_KEYS, SURFACE_KEYS, INHERITANCE_KEYS] {
        assert_ne!(keys[0], keys[1]);
    }
    assert_eq!(
        REWARD_SOURCE_KEYS,
        [
            "energy_delta",
            "action_success",
            "damage_delta",
            "offspring_success"
        ]
    );
    assert_eq!(
        REWARD_SOURCE_KEYS,
        OutcomeChannel::ALL.map(OutcomeChannel::as_key)
    );
    let channels: BTreeSet<_> = REWARD_SOURCE_KEYS.into_iter().collect();
    assert_eq!(channels.len(), REWARD_SOURCE_KEYS.len());
}

#[test]
fn the_founder_carries_no_plasticity() {
    let genome = founder_genome(
        FounderProfile::default(),
        crate::creature::founder::default_founder_body(),
    );
    let reachable = mesh_reachable_nodes(&genome);
    let census = census_of(&genome, &reachable, None);
    assert_eq!(census.creatures, 1);
    assert_eq!(census.carriers, 0);
    assert_eq!(
        census,
        PlasticityCensus {
            creatures: 1,
            ..PlasticityCensus::default()
        }
    );
}

#[test]
fn drift_and_clamp_read_the_learned_weights() {
    let config = plastic(HebbianRule::Classic, false, false);
    let genome = graph_genome(vec![node(Some(config), &[0.5, -0.25, 1.0])]);
    let census = census_of(&genome, &[0], Some(&[0.75, -2.0, 1.0]));

    let row = census.edges[HEBBIAN][COMPUTE];
    assert_eq!(census.carriers, 1);
    assert_eq!(row.edges, 3);
    // 0.25 + 1.75 + 0; every term is exact in binary.
    assert_eq!(row.drift_sum, 2.0);
    assert_eq!(row.at_clamp, 1);
}

/// An uninitialized edge (its backend never visited, no seed) is counted
/// but exposes no learned value: no drift and never at its clamp, even
/// when its genomic weight is beyond the clamp.
#[test]
fn an_uninitialized_edge_has_no_drift_and_is_never_at_its_clamp() {
    let config = plastic(HebbianRule::Classic, false, false);
    let genome = graph_genome(vec![node(Some(config), &[5.0])]);
    let census = census_of(&genome, &[0], None);
    let row = census.edges[HEBBIAN][COMPUTE];
    assert_eq!((census.carriers, row.edges, row.at_clamp), (1, 1, 0));
    assert_eq!(row.drift_sum, 0.0);
}

/// The census reads the stored clamp, which I1 keeps in `[0.01, 10]`: a
/// clamp beyond it is rejected at the load boundary instead of being
/// normalized by the reader.
#[test]
fn an_out_of_range_clamp_is_rejected_at_the_load_boundary() {
    let def = crate::genome::cgp::test_support::def_with_compute_json(
        r#"[{"kind":"Add","inputs":[{"source":{"ComputeNode":0},"own_weight":0.0,"learning":{"rule":"Oja","learning_rate":0.1,"weight_clamp":50.0,"lamarckian":false,"retention":1.0}}]}]"#,
    );
    let node = genome_of(def).nodes()[0].clone();
    assert_eq!(
        validate_graph(&node),
        Err(GraphInvariantViolation::PlasticityOutOfRange)
    );
}

#[test]
fn edges_land_in_their_pathway_surface_rule_and_inheritance() {
    let mut genome = graph_genome(vec![
        node(
            Some(plastic(HebbianRule::Covariance, true, true)),
            &[0.1, 0.2],
        ),
        node(None, &[0.3, 0.4, 0.5]),
        node(Some(plastic(HebbianRule::Oja, false, false)), &[0.6]),
    ]);
    let BackendDef::Graph(def) = genome.node_mut(0).unwrap().into_backend_edit().1 else {
        unreachable!()
    };
    let vote = def.sink_surface(OutputSinkKind::ActionVote(VoteSink::Eat));
    def.push_edge(vote, GraphEdge::new(GraphSource::ComputeNode(0), 1.0));
    def.edge_mut(EdgeOccurrence::new(vote, 0))
        .set_learning(Some(plastic(HebbianRule::Oja, true, false)));
    let census = census_of(&genome, &[0], None);
    assert_eq!(census.carriers, 1);
    assert_eq!(census.edges[REWARD][COMPUTE].edges, 2);
    assert_eq!(census.edges[HEBBIAN][COMPUTE].edges, 1);
    assert_eq!(census.edges[REWARD][SINK].edges, 1);
    assert_eq!(census.edges[HEBBIAN][SINK].edges, 0);
    assert_eq!(census.edges_by_rule, [0, 2, 0, 2]);
    assert_eq!(census.edges_by_inheritance, [2, 2]);
}

#[test]
fn unreachable_nodes_are_not_read() {
    let config = plastic(HebbianRule::Classic, false, false);
    let genome = graph_genome(vec![node(Some(config), &[0.5])]);
    let census = census_of(&genome, &[], Some(&[2.0]));
    assert_eq!(
        census,
        PlasticityCensus {
            creatures: 1,
            ..PlasticityCensus::default()
        }
    );
}

#[test]
fn carriers_count_creatures_not_edges() {
    let config = plastic(HebbianRule::AntiHebb, false, true);
    let carrier = graph_genome(vec![node(Some(config), &[0.1, 0.2])]);
    let plain = graph_genome(vec![node(None, &[0.1])]);
    let carrier_state = learned_state(&carrier, None);
    let plain_state = learned_state(&plain, None);
    let census = PlasticityCensus::observe([
        ([0].as_slice(), carrier_state.learned()),
        ([0].as_slice(), carrier_state.learned()),
        ([0].as_slice(), plain_state.learned()),
    ]);
    assert_eq!((census.creatures, census.carriers), (3, 2));
    assert_eq!(census.edges[HEBBIAN][COMPUTE].edges, 4);
    assert_eq!(census.edges_by_inheritance, [0, 4]);
}

/// The keyed readers the telemetry export walks name every cell, rule and
/// inheritance in key order with its own count, and the surface totals sum
/// both pathways of each surface.
#[test]
fn the_keyed_readers_carry_every_count_under_its_key() {
    let cell = |edges, drift_sum, at_clamp| PlasticEdges {
        edges,
        drift_sum,
        at_clamp,
    };
    let census = PlasticityCensus {
        creatures: 4,
        carriers: 3,
        edges: [
            [cell(1, 0.5, 2), cell(2, 0.25, 3)],
            [cell(3, 0.125, 5), cell(4, 2.0, 7)],
        ],
        edges_by_rule: [11, 12, 13, 14],
        edges_by_inheritance: [21, 22],
        edges_by_source: [31, 32, 33],
        scales: [
            LearnedScales {
                scales: 41,
                drift_sum: 0.5,
                at_bound: 1,
            },
            LearnedScales {
                scales: 42,
                drift_sum: 1.5,
                at_bound: 2,
            },
        ],
        edges_by_retention: std::array::from_fn(|bin| RetentionCell {
            count: 50 + bin as u64,
            ..RetentionCell::default()
        }),
        scales_by_retention: std::array::from_fn(|bin| RetentionCell {
            count: 60 + bin as u64,
            ..RetentionCell::default()
        }),
        edges_by_reward_source: [[71, 72], [73, 74], [75, 76], [77, 78]],
        scales_by_reward_source: [81, 82, 83, 84],
    };

    let cells: Vec<_> = census.cells().collect();
    assert_eq!(
        cells,
        vec![
            ("hebbian", "compute", cell(1, 0.5, 2)),
            ("hebbian", "sink", cell(2, 0.25, 3)),
            ("reward_modulated", "compute", cell(3, 0.125, 5)),
            ("reward_modulated", "sink", cell(4, 2.0, 7)),
        ]
    );
    let rules: Vec<_> = census.rule_counts().collect();
    assert_eq!(
        rules,
        vec![
            ("classic", 11),
            ("oja", 12),
            ("anti_hebb", 13),
            ("covariance", 14)
        ]
    );
    assert_eq!(
        census.reward_source_cells().collect::<Vec<_>>(),
        vec![
            ("energy_delta", "compute", 71),
            ("energy_delta", "sink", 72),
            ("action_success", "compute", 73),
            ("action_success", "sink", 74),
            ("damage_delta", "compute", 75),
            ("damage_delta", "sink", 76),
            ("offspring_success", "compute", 77),
            ("offspring_success", "sink", 78),
        ]
    );
    assert_eq!(
        census.reward_source_scales().collect::<Vec<_>>(),
        vec![
            ("energy_delta", 81),
            ("action_success", 82),
            ("damage_delta", 83),
            ("offspring_success", 84),
        ]
    );
    assert_eq!(
        census.source_counts().collect::<Vec<_>>(),
        vec![("lone", 31), ("own", 32), ("member_default", 33)]
    );
    let scales: Vec<_> = census.scale_cells().collect();
    assert_eq!(
        scales,
        vec![
            ("darwinian", census.scales[0]),
            ("lamarckian", census.scales[1])
        ]
    );
    let inheritance: Vec<_> = census.inheritance_counts().collect();
    assert_eq!(inheritance, vec![("darwinian", 21), ("lamarckian", 22)]);
    let retention = |cells: Vec<(&'static str, RetentionCell)>| -> Vec<(&str, u64)> {
        cells
            .into_iter()
            .map(|(key, cell)| (key, cell.count))
            .collect()
    };
    assert_eq!(
        retention(census.edge_retention_cells().collect()),
        RETENTION_KEYS.into_iter().zip(50..).collect::<Vec<_>>()
    );
    assert_eq!(
        retention(census.scale_retention_cells().collect()),
        RETENTION_KEYS.into_iter().zip(60..).collect::<Vec<_>>()
    );
    // Every term is exact in binary.
    let totals: Vec<_> = census.surface_totals().collect();
    assert_eq!(totals, vec![("compute", 0.625, 7), ("sink", 2.25, 10)]);
}

/// T25.F12 invariant 11: member learners count by source, an unchanged
/// modifier under a nonzero genomic scale drifts 0, a crediting `Static`
/// member adds no edge, and a learned scale counts once per bundle by its
/// `scale_learning`'s `lamarckian`, with its drift and bound.
#[test]
fn member_learners_and_learned_scales_are_censused_by_source_and_scale() {
    use crate::contracts::votes::DirectedVoteKind;
    use crate::contracts::WorldInputKey;
    use crate::genome::cgp::LearningSlot;
    use crate::genome::learning::{LearnableId, LearnableKey, Seeds};
    use crate::genome::{HebbianRule, MemberPolicy};

    let lamarckian = Learning {
        rule: HebbianRule::Classic,
        learning_rate: 0.1,
        weight_clamp: 1.5,
        lamarckian: true,
        modulation: None,
        retention: 1.0,
    };
    let mut def = CgpGraphBackendDef::new_with_fixed_outputs();
    let id = def.add_ring_bundle(0, DirectedVoteKind::Move, 0);
    def.bundle_mut(id).set_scale(0.5);
    def.bundle_mut(id)
        .set_slot(LearningSlot::Scale, Some(lamarckian));
    def.bundle_mut(id)
        .set_slot(LearningSlot::MemberDefault, Some(lamarckian));
    let members: Vec<EdgeOccurrence> = def.members(id).collect();
    def.edge_mut(members[0]).set_weight(0.25);
    def.edge_mut(members[0])
        .set_policy(MemberPolicy::Own(lamarckian));
    for &member in &members[1..3] {
        def.edge_mut(member).set_policy(MemberPolicy::Inherit);
        def.edge_mut(member).set_credits(true);
    }
    def.edge_mut(members[3]).set_credits(true);
    // The `Own` learner's seed is its genomic modifier; the scale is seeded
    // past its clamp.
    let seeds: Seeds = [
        (LearnableKey::Edge(members[0]), 0.25),
        (LearnableKey::Scale(id), 4.0),
    ]
    .into_iter()
    .map(|(key, value)| (LearnableId { node: 0, key }, value))
    .collect();
    let genome = CreatureGenome::new(
        NodeId::new(0),
        vec![NodeGenome::new(
            NodeId::new(0),
            vec![crate::contracts::InputReference::World(
                WorldInputKey::NeighborBarrierRing,
            )],
            BackendDef::Graph(def),
            vec![],
        )],
        crate::creature::founder::default_founder_body(),
    );
    let state = GraphRuntimeState::for_genome(&genome, &seeds);
    let census = PlasticityCensus::observe([(&[0usize][..], state.learned())]);

    assert_eq!(census.edges_by_source, [0, 1, 2]);
    assert_eq!(census.carriers, 1);
    let sink_cell = census.edges[0][1];
    assert_eq!(sink_cell.edges, 3);
    assert_eq!(sink_cell.drift_sum, 0.0, "the unchanged modifier");
    assert_eq!(sink_cell.at_clamp, 0);
    let [darwinian, lamarckian_scales] = census.scales;
    assert_eq!(darwinian, LearnedScales::default());
    assert_eq!(lamarckian_scales.scales, 1, "once per bundle");
    // Seeded at 4, clamped to the bound 1.5 at construction: its birth
    // value, so no lifetime drift (T25.F09).
    assert_eq!(lamarckian_scales.drift_sum, 0.0);
    assert_eq!(lamarckian_scales.at_bound, 1);
}

/// T25.F12 invariant 11: a reachable bundle whose only learner is its scale
/// makes its creature a carrier, with one learned scale and no edge
/// learner.
#[test]
fn a_scale_only_bundle_makes_a_carrier_without_edge_learners() {
    use crate::contracts::votes::DirectedVoteKind;
    use crate::contracts::{InputReference, WorldInputKey};
    use crate::genome::cgp::LearningSlot;

    let mut def = CgpGraphBackendDef::new_with_fixed_outputs();
    let id = def.add_ring_bundle(0, DirectedVoteKind::Move, 0);
    def.bundle_mut(id).set_scale(0.5);
    def.bundle_mut(id).set_slot(
        LearningSlot::Scale,
        Some(plastic(HebbianRule::Classic, false, false)),
    );
    let genome = CreatureGenome::new(
        NodeId::new(0),
        vec![NodeGenome::new(
            NodeId::new(0),
            vec![InputReference::World(WorldInputKey::NeighborBarrierRing)],
            BackendDef::Graph(def),
            vec![],
        )],
        crate::creature::founder::default_founder_body(),
    );
    let state = GraphRuntimeState::for_genome(&genome, &crate::genome::learning::Seeds::default());
    let census = PlasticityCensus::observe([(&[0usize][..], state.learned())]);

    assert_eq!(census.carriers, 1);
    let scales: u64 = census.scales.iter().map(|cell| cell.scales).sum();
    assert_eq!(scales, 1);
    assert_eq!(census.edges_by_source, [0, 0, 0]);
    assert!(census.edges.iter().flatten().all(|cell| cell.edges == 0));
}

/// The retention bins (T25.F09 invariant 7) are exhaustive over `[0, 1]`:
/// exactly 1 is `none`, the largest f32 below 1 is in `1e-3`, 0 in `1`, and
/// each decade boundary's two f32 neighbors fall on either side by their
/// exact deficit.
#[test]
fn retention_bins_cover_every_admitted_retention() {
    assert_eq!(RETENTION_KEYS, ["none", "1e-3", "1e-2", "1e-1", "1"]);
    assert_eq!(retention_index(1.0), 0);
    assert_eq!(retention_index(f32::from_bits(1.0f32.to_bits() - 1)), 1);
    assert_eq!(retention_index(0.0), 4);
    for (decade, below, at_or_above) in [(1e-3f64, 1, 2), (1e-2, 2, 3), (1e-1, 3, 4)] {
        // The f32 nearest `1 − 10⁻ᵏ` and its neighbors bracket the boundary.
        let near = (1.0 - decade) as f32;
        let candidates = [
            f32::from_bits(near.to_bits() - 1),
            near,
            f32::from_bits(near.to_bits() + 1),
        ];
        let mut sides = [false, false];
        for retention in candidates {
            let deficit = 1.0 - f64::from(retention);
            let expected = if deficit < decade { below } else { at_or_above };
            sides[usize::from(deficit >= decade)] = true;
            assert_eq!(retention_index(retention), expected, "{retention}");
        }
        assert_eq!(sides, [true, true], "both sides of {decade} are tested");
    }
}

/// An edge and a scale slot land in their retention bin: `count` every
/// entry, `initialized`, drift from birth and at-bound over initialized
/// ones only.
#[test]
fn edges_and_scales_are_censused_by_retention_bin_with_birth_drift() {
    use crate::contracts::votes::DirectedVoteKind;
    use crate::contracts::{InputReference, WorldInputKey};
    use crate::genome::cgp::LearningSlot;
    use crate::genome::MemberPolicy;

    for (retention, bin) in [
        (1.0, 0),
        (f32::from_bits(1.0f32.to_bits() - 1), 1),
        (0.995, 2),
        (0.95, 3),
        (0.0, 4),
    ] {
        let mut def = CgpGraphBackendDef::new_with_fixed_outputs();
        let id = def.add_ring_bundle(0, DirectedVoteKind::Move, 0);
        def.bundle_mut(id).set_scale(0.5);
        let members: Vec<EdgeOccurrence> = def.members(id).collect();
        let config = Learning {
            retention,
            ..plastic(HebbianRule::Classic, false, false)
        };
        def.bundle_mut(id)
            .set_slot(LearningSlot::Scale, Some(config));
        def.edge_mut(members[0])
            .set_policy(MemberPolicy::Own(config));
        def.edge_mut(members[1]).set_credits(true);
        let genome = CreatureGenome::new(
            NodeId::new(0),
            vec![NodeGenome::new(
                NodeId::new(0),
                vec![InputReference::World(WorldInputKey::NeighborBarrierRing)],
                BackendDef::Graph(def),
                vec![],
            )],
            crate::creature::founder::default_founder_body(),
        );
        let unvisited =
            GraphRuntimeState::for_genome(&genome, &crate::genome::learning::Seeds::default());
        let census = PlasticityCensus::observe([(&[0usize][..], unvisited.learned())]);
        let mut expected = [RetentionCell::default(); 5];
        expected[bin] = RetentionCell {
            count: 1,
            ..RetentionCell::default()
        };
        assert_eq!(census.edges_by_retention, expected, "{retention}");
        expected[bin].count = 1;
        assert_eq!(census.scales_by_retention, expected, "{retention}");

        let mut visited =
            GraphRuntimeState::for_genome(&genome, &crate::genome::learning::Seeds::default());
        visited.learned.set_slot(0, 0, -2.0, 0.0);
        visited.learned.set_scale(0, 0, 1.25);
        let census = PlasticityCensus::observe([(&[0usize][..], visited.learned())]);
        let edges = census.edges_by_retention[bin];
        assert_eq!((edges.count, edges.initialized, edges.at_bound), (1, 1, 1));
        assert_eq!(edges.drift_sum, 2.0, "|-2 - 0| from the birth modifier");
        let scales = census.scales_by_retention[bin];
        assert_eq!(
            (scales.count, scales.initialized, scales.at_bound),
            (1, 1, 0)
        );
        assert_eq!(scales.drift_sum, 0.75);
        assert_eq!(census.scales[0].drift_sum, 0.75);
    }
}

/// A one-node genome reading the barrier ring, so ring bundles can attach.
fn ring_genome(def: CgpGraphBackendDef) -> CreatureGenome {
    use crate::contracts::{InputReference, WorldInputKey};
    CreatureGenome::new(
        NodeId::new(0),
        vec![NodeGenome::new(
            NodeId::new(0),
            vec![InputReference::World(WorldInputKey::NeighborBarrierRing)],
            BackendDef::Graph(def),
            vec![],
        )],
        crate::creature::founder::default_founder_body(),
    )
}

/// T31.F01 invariants 1–3: a reward-modulated learner counts under the
/// channel its effective learning listens to, an edge also under its
/// surface; a lone edge, an `Own` member, an `Inherit` member reading its
/// bundle's `member_default`, and the bundle's scale each count once, and
/// pure Hebbian learners count under no channel.
#[test]
fn reward_modulated_learners_count_under_their_channel_and_surface() {
    use crate::contracts::votes::DirectedVoteKind;
    use crate::genome::cgp::LearningSlot;
    use crate::genome::MemberPolicy;

    let mut def = CgpGraphBackendDef::new_with_fixed_outputs().with_compute_nodes(vec![
        node(
            Some(listening(HebbianRule::Oja, OutcomeChannel::DamageDelta)),
            &[0.1, 0.2],
        ),
        node(Some(plastic(HebbianRule::Classic, false, false)), &[0.3]),
    ]);
    let vote = def.sink_surface(OutputSinkKind::ActionVote(VoteSink::Eat));
    def.push_edge(vote, GraphEdge::new(GraphSource::ComputeNode(0), 1.0));
    def.edge_mut(EdgeOccurrence::new(vote, 0))
        .set_learning(Some(listening(
            HebbianRule::Classic,
            OutcomeChannel::ActionSuccess,
        )));
    let id = def.add_ring_bundle(0, DirectedVoteKind::Move, 0);
    def.bundle_mut(id).set_scale(0.5);
    def.bundle_mut(id).set_slot(
        LearningSlot::Scale,
        Some(listening(
            HebbianRule::Classic,
            OutcomeChannel::OffspringSuccess,
        )),
    );
    def.bundle_mut(id).set_slot(
        LearningSlot::MemberDefault,
        Some(listening(
            HebbianRule::Covariance,
            OutcomeChannel::EnergyDelta,
        )),
    );
    let members: Vec<EdgeOccurrence> = def.members(id).collect();
    def.edge_mut(members[0])
        .set_policy(MemberPolicy::Own(listening(
            HebbianRule::AntiHebb,
            OutcomeChannel::DamageDelta,
        )));
    def.edge_mut(members[1]).set_policy(MemberPolicy::Inherit);
    let census = census_of(&ring_genome(def), &[0], None);

    assert_eq!(
        census.edges_by_reward_source,
        [[0, 1], [0, 1], [2, 1], [0, 0]],
        "[channel][surface]"
    );
    assert_eq!(census.scales_by_reward_source, [0, 0, 0, 1]);
    assert_eq!(census.edges[REWARD][COMPUTE].edges, 2);
    assert_eq!(census.edges[REWARD][SINK].edges, 3);
    assert_eq!(census.edges[HEBBIAN][COMPUTE].edges, 1);
    assert_eq!(census.edges_by_rule, [2, 2, 1, 1]);
}

/// A learning draw: none, pure Hebbian, or listening to a channel.
fn learning_draw() -> impl proptest::strategy::Strategy<Value = Option<Learning>> {
    use proptest::prelude::*;
    let rule = proptest::sample::select(HebbianRule::ALL.to_vec());
    let channel = proptest::option::of(proptest::sample::select(OutcomeChannel::ALL.to_vec()));
    proptest::option::of((rule, channel)).prop_map(|draw| {
        draw.map(|(rule, channel)| match channel {
            Some(channel) => listening(rule, channel),
            None => plastic(rule, false, false),
        })
    })
}

/// A bundle member's policy draw.
fn policy_draw() -> impl proptest::strategy::Strategy<Value = crate::genome::MemberPolicy> {
    use crate::genome::MemberPolicy;
    use proptest::prelude::*;
    prop_oneof![
        Just(MemberPolicy::Static),
        Just(MemberPolicy::Inherit),
        learning_draw().prop_map(|own| own.map_or(MemberPolicy::Static, MemberPolicy::Own)),
    ]
}

proptest::proptest! {
    /// T31.F01 invariant 4, whatever learners are drawn: on each surface
    /// the channels partition the reward-modulated pathway's edges, and the
    /// channels count exactly the modulated scale learners, at most every
    /// scale learner.
    #[test]
    fn the_channels_partition_the_reward_modulated_learners(
        nodes in proptest::collection::vec((learning_draw(), 1usize..4), 0..4),
        sinks in proptest::collection::vec(learning_draw(), 0..4),
        bundles in proptest::collection::vec(
            (learning_draw(), learning_draw(), policy_draw()),
            0..=4,
        ),
    ) {
        use crate::contracts::votes::DirectedVoteKind;
        use crate::genome::cgp::LearningSlot;

        let mut def = CgpGraphBackendDef::new_with_fixed_outputs().with_compute_nodes(
            nodes
                .iter()
                .map(|&(learning, edges)| node(learning, &vec![0.5; edges]))
                .collect(),
        );
        let vote = def.sink_surface(OutputSinkKind::ActionVote(VoteSink::Eat));
        let leaf = GraphSource::SharedMemory { slot: 0, previous: false };
        for (index, &learning) in sinks.iter().enumerate() {
            def.push_edge(vote, GraphEdge::new(leaf, 1.0));
            def.edge_mut(EdgeOccurrence::new(vote, index)).set_learning(learning);
        }
        let kinds = [
            DirectedVoteKind::Move,
            DirectedVoteKind::Reproduce,
            DirectedVoteKind::StealEnergy,
            DirectedVoteKind::GiveEnergy,
        ];
        let mut modulated_scales = [0u64; crate::contracts::OUTCOME_CHANNEL_COUNT];
        for (&kind, &(scale, member_default, policy)) in kinds.iter().zip(&bundles) {
            let id = def.add_ring_bundle(0, kind, 0);
            def.bundle_mut(id).set_scale(0.5);
            def.bundle_mut(id).set_slot(LearningSlot::Scale, scale);
            def.bundle_mut(id).set_slot(LearningSlot::MemberDefault, member_default);
            let first = def.members(id).next().expect("a ring bundle has members");
            def.edge_mut(first).set_policy(policy);
            if let Some(modulation) = scale.and_then(|scale| scale.modulation) {
                modulated_scales[modulation.reward_source as usize] += 1;
            }
        }
        let census = census_of(&ring_genome(def), &[0], None);

        for surface in [COMPUTE, SINK] {
            let by_channel: u64 = census
                .edges_by_reward_source
                .iter()
                .map(|row| row[surface])
                .sum();
            proptest::prop_assert_eq!(by_channel, census.edges[REWARD][surface].edges);
        }
        proptest::prop_assert_eq!(census.scales_by_reward_source, modulated_scales);
        let scales: u64 = census.scales.iter().map(|cell| cell.scales).sum();
        proptest::prop_assert!(census.scales_by_reward_source.iter().sum::<u64>() <= scales);
    }
}
