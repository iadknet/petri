use super::*;
use crate::config::FounderProfile;
use crate::contracts::NodeId;
use crate::creature::founder::founder_genome;
use crate::genome::analysis::mesh_reachable_nodes;
use crate::genome::cgp::test_support::add_bundle_on;
use crate::genome::cgp::{BundleBirth, BundleSource, GraphEdge, Wiring};
use crate::genome::{NodeGenome, VmBackendDef};
use std::collections::BTreeSet;

fn census_of(genomes: &[CreatureGenome]) -> DriveCensus {
    let reachable: Vec<Vec<usize>> = genomes.iter().map(mesh_reachable_nodes).collect();
    DriveCensus::observe(
        genomes
            .iter()
            .zip(&reachable)
            .map(|(genome, reachable)| (genome, reachable.as_slice())),
    )
}

fn memory(slot: u8) -> GraphSource {
    GraphSource::SharedMemory {
        slot,
        previous: false,
    }
}

fn wire(def: &mut CgpGraphBackendDef, sink: VoteSink, source: GraphSource, weight: f32) {
    let surface = def.sink_surface(OutputSinkKind::ActionVote(sink));
    def.push_edge(surface, GraphEdge::new(source, weight));
}

/// A `Plain` memory bundle on `sink` at `scale`, every member's own weight
/// set to `own`, so each member's genomic weight is `scale + own` (pattern
/// 1). Returns the member count.
fn plain_bundle(def: &mut CgpGraphBackendDef, sink: VoteSink, scale: f32, own: f32) -> u64 {
    let birth = BundleBirth {
        field_set: 0,
        wiring: Wiring::Plain { sink },
        scale,
    };
    let id = add_bundle_on(def, &[], BundleSource::Memory { previous: false }, birth);
    let members: Vec<_> = def.members(id).collect();
    for &occurrence in &members {
        def.edge_mut(occurrence).set_weight(own);
    }
    members.len() as u64
}

fn graph_genome(def: CgpGraphBackendDef) -> CreatureGenome {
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

#[test]
fn the_founder_carries_four_fanouts_of_sixteen_edges_and_no_drive() {
    for profile in [FounderProfile::default()] {
        let census = census_of(&[founder_genome(
            profile,
            crate::creature::founder::default_founder_body(),
        )]);
        assert_eq!(census.fanout_totals(), (4, 16), "{profile:?}");
        let [moves, reproduce, steal, give, pick_up, place] = census.kinds;
        assert_eq!((moves.fanouts, moves.fanout_edges), (3, 12));
        assert_eq!((reproduce.fanouts, reproduce.fanout_edges), (1, 4));
        assert_eq!((steal.fanouts, steal.fanout_edges), (0, 0));
        assert_eq!((give.fanouts, give.fanout_edges), (0, 0));
        assert_eq!((pick_up.fanouts, pick_up.fanout_edges), (0, 0));
        assert_eq!((place.fanouts, place.fanout_edges), (0, 0));
        for row in census.kinds {
            assert_eq!(row.drive_carriers, 0);
            assert_eq!(row.drive_edges + row.drive_vm_paths, 0);
        }
    }
}

#[test]
fn drive_edges_are_signed_and_floored_and_vm_paths_unsigned() {
    let mut def = CgpGraphBackendDef::new_with_fixed_outputs();
    let drive = DirectedVoteKind::Move.drive();
    wire(&mut def, drive, memory(0), 0.5);
    wire(&mut def, drive, memory(1), -0.25);
    wire(&mut def, drive, memory(2), 1e-4);
    // A second positive edge makes the sign split asymmetric.
    wire(&mut def, drive, memory(3), 0.75);
    let graph = graph_genome(def);
    let vm = CreatureGenome::new(
        NodeId::new(0),
        vec![NodeGenome::new(
            NodeId::new(0),
            vec![],
            BackendDef::Vm(VmBackendDef {
                register_count: 1,
                constants: vec![],
                program: vec![
                    VmInstruction::AddVote {
                        sink: DirectedVoteKind::StealEnergy.drive().index() as u8,
                        src: 0,
                    },
                    VmInstruction::AddVote {
                        sink: VoteSink::Directed(DirectedVoteKind::StealEnergy, 3).index() as u8,
                        src: 0,
                    },
                ],
            }),
            vec![],
        )],
        crate::creature::founder::default_founder_body(),
    );
    let empty = CreatureGenome::new(
        NodeId::new(0),
        vec![],
        crate::creature::founder::default_founder_body(),
    );
    let census = census_of(&[graph, vm, empty]);
    assert_eq!(census.creatures, 3);
    let moves = census.kinds[DirectedVoteKind::Move.index()];
    assert_eq!(
        (
            moves.drive_carriers,
            moves.drive_edges,
            moves.drive_edges_positive,
            moves.drive_edges_negative,
            moves.drive_vm_paths
        ),
        (1, 3, 2, 1, 0)
    );
    let steal = census.kinds[DirectedVoteKind::StealEnergy.index()];
    assert_eq!((steal.drive_carriers, steal.drive_vm_paths), (1, 1));
    assert_eq!(
        census.kinds[DirectedVoteKind::Reproduce.index()],
        KindDrives::default()
    );
}

#[test]
fn a_fanout_needs_one_source_and_sign_into_two_direction_sinks_on_one_node() {
    let mut def = CgpGraphBackendDef::new_with_fixed_outputs();
    // Fan-out: memory(0) positive into Move(0) twice and Move(2): 3 edges.
    wire(
        &mut def,
        VoteSink::Directed(DirectedVoteKind::Move, 0),
        memory(0),
        0.5,
    );
    wire(
        &mut def,
        VoteSink::Directed(DirectedVoteKind::Move, 0),
        memory(0),
        0.7,
    );
    wire(
        &mut def,
        VoteSink::Directed(DirectedVoteKind::Move, 2),
        memory(0),
        0.5,
    );
    // Not one: the opposite sign into a third direction, a lone edge, the
    // drive, another kind, and a floored weight.
    wire(
        &mut def,
        VoteSink::Directed(DirectedVoteKind::Move, 4),
        memory(0),
        -0.5,
    );
    wire(
        &mut def,
        VoteSink::Directed(DirectedVoteKind::Move, 5),
        memory(1),
        0.5,
    );
    wire(&mut def, DirectedVoteKind::Move.drive(), memory(1), 0.5);
    wire(
        &mut def,
        VoteSink::Directed(DirectedVoteKind::Reproduce, 5),
        memory(1),
        0.5,
    );
    wire(
        &mut def,
        VoteSink::Directed(DirectedVoteKind::Move, 6),
        memory(1),
        1e-4,
    );
    let census = census_of(&[graph_genome(def)]);
    let moves = census.kinds[DirectedVoteKind::Move.index()];
    assert_eq!(
        (moves.fanout_creatures, moves.fanouts, moves.fanout_edges),
        (1, 1, 3)
    );
    assert_eq!(census.kinds[DirectedVoteKind::Reproduce.index()].fanouts, 0);
}

#[test]
fn unreachable_nodes_are_not_read() {
    let mut def = CgpGraphBackendDef::new_with_fixed_outputs();
    wire(&mut def, DirectedVoteKind::Move.drive(), memory(0), 0.5);
    let genome = graph_genome(def);
    let census = DriveCensus::observe([(&genome, &[][..])]);
    assert_eq!(census.creatures, 1);
    assert_eq!(census.kinds[0], KindDrives::default());
}

#[test]
fn a_weight_exactly_at_the_floor_carries_no_path() {
    let mut def = CgpGraphBackendDef::new_with_fixed_outputs();
    let drive = DirectedVoteKind::Move.drive();
    wire(&mut def, drive, memory(0), PATH_WEIGHT_FLOOR);
    wire(&mut def, drive, memory(1), -PATH_WEIGHT_FLOOR);
    wire(
        &mut def,
        VoteSink::Directed(DirectedVoteKind::Move, 0),
        memory(2),
        PATH_WEIGHT_FLOOR,
    );
    wire(
        &mut def,
        VoteSink::Directed(DirectedVoteKind::Move, 1),
        memory(2),
        PATH_WEIGHT_FLOOR,
    );
    let census = census_of(&[graph_genome(def)]);
    assert_eq!(
        census.kinds[DirectedVoteKind::Move.index()],
        KindDrives::default(),
        "the floor is exclusive: |w| must exceed it"
    );
}

/// A member on a drive is read by its genomic weight `scale + own`: a
/// silent member (own 0) of a carrying bundle is a positive path, a bundle
/// term outweighing an opposite modifier signs it positive, and terms that
/// cancel carry no path.
#[test]
fn plain_members_on_a_drive_are_signed_by_their_composed_weight() {
    let mut def = CgpGraphBackendDef::new_with_fixed_outputs();
    let silent = plain_bundle(&mut def, DirectedVoteKind::Move.drive(), 1.0, 0.0);
    let outweighed = plain_bundle(&mut def, DirectedVoteKind::Reproduce.drive(), 1.0, -0.3);
    plain_bundle(&mut def, DirectedVoteKind::StealEnergy.drive(), 0.5, -0.5);
    let census = census_of(&[graph_genome(def)]);
    let read = |kind: DirectedVoteKind| {
        let row = census.kinds[kind.index()];
        (
            row.drive_carriers,
            row.drive_edges,
            row.drive_edges_positive,
            row.drive_edges_negative,
        )
    };
    assert!(silent > 0, "a memory bank has members");
    assert_eq!(read(DirectedVoteKind::Move), (1, silent, silent, 0));
    assert_eq!(
        read(DirectedVoteKind::Reproduce),
        (1, outweighed, outweighed, 0)
    );
    assert_eq!(read(DirectedVoteKind::StealEnergy), (0, 0, 0, 0));
}

/// A bundle is not a fan-out (T25.F03): two `Move` bundles reading the same
/// ring channels at different offsets send each channel to two directions,
/// which as independent edges is eight fan-outs, and as members is none.
#[test]
fn a_bundle_is_not_a_fanout() {
    use crate::contracts::{InputReference, WorldInputKey};
    let mut grouped = CgpGraphBackendDef::new_with_fixed_outputs();
    for offset in [0, 3] {
        let id = grouped.add_ring_bundle(0, DirectedVoteKind::Move, offset);
        grouped.bundle_mut(id).set_scale(1.0);
    }
    let mut independent = CgpGraphBackendDef::new_with_fixed_outputs();
    for offset in [0u8, 3] {
        for channel in 0..8u8 {
            wire(
                &mut independent,
                VoteSink::Directed(DirectedVoteKind::Move, (channel + offset) % 8),
                GraphSource::InputLeaf {
                    ref_idx: 0,
                    sub_idx: u16::from(channel),
                },
                1.0,
            );
        }
    }
    let ring = vec![InputReference::World(WorldInputKey::NeighborBarrierRing)];
    let with_refs = |def| {
        let mut genome = graph_genome(def);
        *genome.node_mut(0).unwrap().input_refs_mut() = ring.clone();
        genome
    };
    let moves = |def| census_of(&[with_refs(def)]).kinds[DirectedVoteKind::Move.index()];
    let edges = moves(independent);
    assert_eq!((edges.fanouts, edges.fanout_edges), (8, 16));
    let members = moves(grouped);
    assert_eq!((members.fanouts, members.fanout_edges), (0, 0));
}

/// A `DirectionPair` bundle's members (T25.F04) send one source to six
/// directions each, yet are no fan-out; its facts members on the drive,
/// born with own weight 0, are drive edges once the bundle carries.
#[test]
fn pair_members_are_drive_edges_and_not_a_fanout() {
    use crate::contracts::{InputReference, WorldInputKey};
    let area = InputReference::World(WorldInputKey::AreaOccupancySummary);
    let mut def = CgpGraphBackendDef::new_with_fixed_outputs();
    let id = def.add_pair_bundle(
        0,
        0,
        crate::contracts::pair_layout(&area, 0),
        DirectedVoteKind::Move,
        2,
    );
    def.bundle_mut(id).set_scale(1.0);
    let facts = def
        .sink(OutputSinkKind::ActionVote(DirectedVoteKind::Move.drive()))
        .inputs
        .iter()
        .filter(|edge| edge.membership().is_some())
        .count() as u64;
    let mut genome = graph_genome(def);
    *genome.node_mut(0).unwrap().input_refs_mut() = vec![area];
    let moves = census_of(&[genome]).kinds[DirectedVoteKind::Move.index()];
    assert!(facts > 0, "the pair's facts sit on the drive");
    assert_eq!((moves.fanouts, moves.fanout_edges), (0, 0));
    assert_eq!(
        (
            moves.drive_carriers,
            moves.drive_edges,
            moves.drive_edges_positive
        ),
        (1, facts, facts)
    );
}

/// The census before the one-pass rewrite (T30.F12 made every node hold the
/// whole catalog, so it scanned all sinks once per kind): the reference the
/// one-pass census must match on every population.
fn reference_census(genome: &CreatureGenome, reachable: &[usize]) -> DriveCensus {
    fn node_fanouts(
        def: &CgpGraphBackendDef,
        refs: &[crate::contracts::InputReference],
        kind: DirectedVoteKind,
    ) -> (u64, u64) {
        let mut by_source: HashMap<(GraphSource, bool), (BTreeSet<u8>, u64)> = HashMap::new();
        for sink in def.output_sinks() {
            let OutputSinkKind::ActionVote(vote) = sink.kind else {
                continue;
            };
            let Some((sink_kind, d)) = DirectedVoteKind::of_sink(vote) else {
                continue;
            };
            if sink_kind != kind {
                continue;
            }
            for edge in sink
                .inputs
                .iter()
                .filter(|edge| edge.membership().is_none())
            {
                let weight = def.edge_weight(edge, sink.kind, refs);
                if !carries(weight) {
                    continue;
                }
                let entry = by_source.entry((edge.source(), weight > 0.0)).or_default();
                entry.0.insert(d);
                entry.1 += 1;
            }
        }
        by_source
            .values()
            .filter(|(directions, _)| directions.len() >= 2)
            .fold((0, 0), |(fanouts, edges), (_, count)| {
                (fanouts + 1, edges + count)
            })
    }
    let mut census = DriveCensus {
        creatures: 1,
        ..DriveCensus::default()
    };
    let mut one = [KindDrives::default(); KINDS];
    for node in reachable.iter().filter_map(|&idx| genome.nodes().get(idx)) {
        match node.backend_def() {
            BackendDef::Graph(def) => {
                let refs = node.input_refs();
                for kind in DirectedVoteKind::ALL {
                    let row = &mut one[kind.index()];
                    let drive = def.sink(OutputSinkKind::ActionVote(kind.drive()));
                    let weights = drive
                        .inputs
                        .iter()
                        .map(|edge| def.edge_weight(edge, drive.kind, refs));
                    for weight in weights.filter(|&weight| carries(weight)) {
                        row.drive_edges += 1;
                        if weight > 0.0 {
                            row.drive_edges_positive += 1;
                        } else {
                            row.drive_edges_negative += 1;
                        }
                    }
                    let (fanouts, edges) = node_fanouts(def, refs, kind);
                    row.fanouts += fanouts;
                    row.fanout_edges += edges;
                }
            }
            BackendDef::Vm(vm) => {
                for instruction in &vm.program {
                    if let VmInstruction::AddVote { sink, .. } = instruction {
                        if let Some(VoteSink::Drive(kind)) =
                            VoteSink::from_index(usize::from(*sink))
                        {
                            one[kind.index()].drive_vm_paths += 1;
                        }
                    }
                }
            }
        }
    }
    for (total, row) in census.kinds.iter_mut().zip(one) {
        total.drive_carriers = u64::from(row.drive_edges + row.drive_vm_paths > 0);
        total.fanout_creatures = u64::from(row.fanouts > 0);
        total.drive_edges = row.drive_edges;
        total.drive_edges_positive = row.drive_edges_positive;
        total.drive_edges_negative = row.drive_edges_negative;
        total.drive_vm_paths = row.drive_vm_paths;
        total.fanouts = row.fanouts;
        total.fanout_edges = row.fanout_edges;
    }
    census
}

/// One random node: Graph edges as (catalog vote sink, memory slot,
/// previous, weight) and `Plain` memory bundles as (catalog vote sink,
/// scale, members' own weight), or a VM program of `AddVote` sinks.
#[derive(Debug, Clone)]
enum ArbNode {
    Graph(Vec<(usize, u8, bool, f32)>, Vec<(usize, f32, f32)>),
    Vm(Vec<u8>),
}

fn arb_node() -> impl proptest::strategy::Strategy<Value = ArbNode> {
    use crate::contracts::votes::VOTE_SINK_COUNT;
    use proptest::prelude::*;
    // Weights straddle the floor and both signs so carrying and sign split;
    // a bundle's scale and own weight draw alike, so a composed weight can
    // carry, cancel or overturn its modifier's sign.
    let weight = || {
        prop_oneof![
            Just(PATH_WEIGHT_FLOOR),
            Just(-PATH_WEIGHT_FLOOR),
            Just(0.0f32),
            -1.0f32..1.0,
        ]
    };
    let edges = prop::collection::vec((0..VOTE_SINK_COUNT, 0u8..3, any::<bool>(), weight()), 0..40);
    let bundles = prop::collection::vec((0..VOTE_SINK_COUNT, weight(), weight()), 0..3);
    prop_oneof![
        3 => (edges, bundles).prop_map(|(edges, bundles)| ArbNode::Graph(edges, bundles)),
        1 => prop::collection::vec(0u8..(VOTE_SINK_COUNT as u8 + 4), 0..12).prop_map(ArbNode::Vm),
    ]
}

fn build_genome(nodes: &[ArbNode]) -> CreatureGenome {
    let nodes = nodes
        .iter()
        .enumerate()
        .map(|(i, node)| {
            let backend = match node {
                ArbNode::Graph(edges, bundles) => {
                    let mut def = CgpGraphBackendDef::new_with_fixed_outputs();
                    let sink = |index| VoteSink::from_index(index).expect("catalog index");
                    for &(index, slot, previous, weight) in edges {
                        wire(
                            &mut def,
                            sink(index),
                            GraphSource::SharedMemory { slot, previous },
                            weight,
                        );
                    }
                    for &(index, scale, own) in bundles {
                        plain_bundle(&mut def, sink(index), scale, own);
                    }
                    BackendDef::Graph(def)
                }
                ArbNode::Vm(sinks) => BackendDef::Vm(VmBackendDef {
                    register_count: 1,
                    constants: vec![],
                    program: sinks
                        .iter()
                        .map(|&sink| VmInstruction::AddVote { sink, src: 0 })
                        .collect(),
                }),
            };
            NodeGenome::new(NodeId::new(i as u32), vec![], backend, vec![])
        })
        .collect();
    CreatureGenome::new(
        NodeId::new(0),
        nodes,
        crate::creature::founder::default_founder_body(),
    )
}

proptest::proptest! {
    /// The one-pass census equals the per-kind reference on every wiring,
    /// bundle members on any vote sink included, summed over a population,
    /// with an arbitrary reachable subset.
    #[test]
    fn one_pass_census_matches_the_per_kind_reference(
        creatures in proptest::collection::vec(
            (proptest::collection::vec(arb_node(), 0..4), proptest::collection::vec(proptest::prelude::any::<bool>(), 4)),
            0..6,
        )
    ) {
        let genomes: Vec<(CreatureGenome, Vec<usize>)> = creatures
            .iter()
            .map(|(nodes, keep)| {
                let reachable = (0..nodes.len()).filter(|&i| keep[i]).collect();
                (build_genome(nodes), reachable)
            })
            .collect();
        let census = DriveCensus::observe(genomes.iter().map(|(g, r)| (g, r.as_slice())));
        let mut expected = DriveCensus::default();
        for (genome, reachable) in &genomes {
            let one = reference_census(genome, reachable);
            expected.creatures += one.creatures;
            for (total, row) in expected.kinds.iter_mut().zip(one.kinds) {
                total.drive_carriers += row.drive_carriers;
                total.drive_edges += row.drive_edges;
                total.drive_edges_positive += row.drive_edges_positive;
                total.drive_edges_negative += row.drive_edges_negative;
                total.drive_vm_paths += row.drive_vm_paths;
                total.fanout_creatures += row.fanout_creatures;
                total.fanouts += row.fanouts;
                total.fanout_edges += row.fanout_edges;
            }
        }
        proptest::prop_assert_eq!(census, expected);
    }
}
