//! T30.F05: route resolution and the slot and gate facts, moved from
//! `runtime::routing` and `mutation::topology`, with the route compositions.
use proptest::prelude::*;

use crate::contracts::{NodeId, RouteTarget, MAX_GATE_SLOTS};
use crate::creature::founder::default_founder_body;
use crate::genome::cgp::GraphSource;
use crate::genome::learning::InheritanceMapping;
use crate::genome::routes::{
    detour_node, effective_gate_score, free_gate_slot, gate_slot_score, losing_bias,
    lowest_unused_slot, resolve_gated_route, static_incumbent, writes_gate, GateSource,
    RouteEditError,
};
use crate::genome::{BackendDef, CreatureGenome, NodeGenome, VmBackendDef, VmInstruction};

#[test]
fn gated_route_empty_targets_returns_none() {
    let gates = [0.0; MAX_GATE_SLOTS];
    assert_eq!(resolve_gated_route(&[], &gates), None);
}

#[test]
fn gated_route_single_target_skips_scoring() {
    let targets = [RouteTarget {
        target_id: NodeId::new(5),
        slot: 0,
        gate_bias: -99.0,
    }];
    let gates = [0.0; MAX_GATE_SLOTS];
    assert_eq!(
        resolve_gated_route(&targets, &gates),
        Some((0, NodeId::new(5)))
    );
}

#[test]
fn gated_route_picks_highest_effective_score() {
    let targets = [
        RouteTarget {
            target_id: NodeId::new(1),
            slot: 0,
            gate_bias: 0.0,
        },
        RouteTarget {
            target_id: NodeId::new(2),
            slot: 1,
            gate_bias: 0.0,
        },
    ];
    let mut gates = [0.0; MAX_GATE_SLOTS];
    gates[1] = 1.0;
    assert_eq!(
        resolve_gated_route(&targets, &gates),
        Some((1, NodeId::new(2)))
    );
}

#[test]
fn gated_route_bias_plus_runtime() {
    let targets = [
        RouteTarget {
            target_id: NodeId::new(1),
            slot: 0,
            gate_bias: 2.0,
        },
        RouteTarget {
            target_id: NodeId::new(2),
            slot: 1,
            gate_bias: -1.0,
        },
    ];
    let mut gates = [0.0; MAX_GATE_SLOTS];
    gates[1] = 4.0; // effective: -1.0 + 4.0 = 3.0 > 2.0
    assert_eq!(
        resolve_gated_route(&targets, &gates),
        Some((1, NodeId::new(2)))
    );
}

#[test]
fn gated_route_first_target_wins_ties() {
    let targets = [
        RouteTarget {
            target_id: NodeId::new(1),
            slot: 0,
            gate_bias: 0.0,
        },
        RouteTarget {
            target_id: NodeId::new(2),
            slot: 1,
            gate_bias: 0.0,
        },
    ];
    let gates = [0.0; MAX_GATE_SLOTS];
    assert_eq!(
        resolve_gated_route(&targets, &gates),
        Some((0, NodeId::new(1)))
    );
}

#[test]
fn gated_route_out_of_range_slot_gets_zero_runtime() {
    let targets = [
        RouteTarget {
            target_id: NodeId::new(1),
            slot: 0,
            gate_bias: 0.0,
        },
        RouteTarget {
            target_id: NodeId::new(2),
            slot: 200,
            gate_bias: 1.0,
        },
    ];
    let gates = [0.0; MAX_GATE_SLOTS];
    assert_eq!(
        resolve_gated_route(&targets, &gates),
        Some((1, NodeId::new(2)))
    );
}

// --- lowest_unused_slot tests ---

#[test]
fn lowest_unused_slot_finds_gap() {
    let targets = vec![
        RouteTarget {
            target_id: NodeId::new(1),
            slot: 0,
            gate_bias: 0.0,
        },
        RouteTarget {
            target_id: NodeId::new(2),
            slot: 2,
            gate_bias: 0.0,
        },
    ];
    assert_eq!(lowest_unused_slot(&targets), Some(1));
}

#[test]
fn lowest_unused_slot_empty_returns_zero() {
    assert_eq!(lowest_unused_slot(&[]), Some(0));
}

#[test]
fn lowest_unused_slot_all_used() {
    let targets: Vec<RouteTarget> = (0..MAX_GATE_SLOTS as u8)
        .map(|s| RouteTarget {
            target_id: NodeId::new(s as u32),
            slot: s,
            gate_bias: 0.0,
        })
        .collect();
    assert_eq!(lowest_unused_slot(&targets), None);
}

#[test]
fn lowest_unused_slot_first_slot_taken() {
    let targets = vec![RouteTarget {
        target_id: NodeId::new(1),
        slot: 0,
        gate_bias: 0.0,
    }];
    assert_eq!(lowest_unused_slot(&targets), Some(1));
}

#[test]
fn the_margin_steps_below_a_rounded_difference() {
    // `0.1 - 1.0 + 1.0` rounds above `0.1` in f32, so the ulp step is needed.
    let incumbent = std::hint::black_box(0.1f32);
    assert!(incumbent - 1.0 + 1.0 > incumbent);
    let bias = losing_bias(incumbent);
    assert!(bias < incumbent - 1.0);
    assert!(bias + 1.0 <= incumbent);
    assert_eq!(losing_bias(0.0), -1.0);
}

#[test]
fn the_margin_starts_one_unit_below_where_f32_spacing_reaches_two() {
    // At 2^24 the spacing above is 2 and below is 1: `incumbent - 1.0` is
    // exact, while a start at or above the incumbent rounds back onto it.
    let incumbent = 16_777_216.0f32;
    assert_eq!(losing_bias(incumbent), 16_777_215.0);
    assert_eq!(losing_bias(-incumbent), -16_777_218.0);
}

proptest! {
    #[test]
    fn a_unit_range_gate_never_selects_the_branch_and_a_larger_one_can(
        incumbent in prop_oneof![Just(0.1f32), -1.0e3f32..1.0e3f32],
        gate_value in -1.0f32..=1.0f32,
    ) {
        let bias = losing_bias(incumbent);
        prop_assert!(bias + 1.0 <= incumbent);
        let targets = [
            RouteTarget { target_id: NodeId::new(1), slot: 0, gate_bias: incumbent },
            RouteTarget { target_id: NodeId::new(0), slot: 1, gate_bias: bias },
        ];
        let mut gates = [0.0; MAX_GATE_SLOTS];
        gates[1] = gate_value;
        prop_assert_eq!(resolve_gated_route(&targets, &gates).map(|(i, _)| i), Some(0));
        gates[1] = 2.0;
        prop_assert_eq!(resolve_gated_route(&targets, &gates).map(|(i, _)| i), Some(1));
    }

    #[test]
    fn static_incumbent_uses_highest_bias_and_earliest_tie(bias in -1000f32..1000f32) {
        let targets = [
            RouteTarget { target_id: NodeId::new(1), slot: 0, gate_bias: bias - 1.0 },
            RouteTarget { target_id: NodeId::new(2), slot: 1, gate_bias: bias },
            RouteTarget { target_id: NodeId::new(3), slot: 2, gate_bias: bias },
        ];
        prop_assert_eq!(static_incumbent(&targets), Some(1));
        prop_assert_eq!(static_incumbent(&[]), None);
    }
}

#[test]
fn all_nan_candidates_keep_the_earliest_entry() {
    let targets = [
        RouteTarget {
            target_id: NodeId::new(4),
            slot: 0,
            gate_bias: f32::NAN,
        },
        RouteTarget {
            target_id: NodeId::new(5),
            slot: 1,
            gate_bias: f32::NAN,
        },
    ];
    assert_eq!(
        resolve_gated_route(&targets, &[0.0; MAX_GATE_SLOTS]),
        Some((0, NodeId::new(4)))
    );
}

#[test]
fn the_effective_score_adds_the_slot_score_and_zero_past_the_slots() {
    let mut scores = [0.0; MAX_GATE_SLOTS];
    scores[2] = 1.5;
    assert_eq!(gate_slot_score(&scores, 2), 1.5);
    assert_eq!(gate_slot_score(&scores, MAX_GATE_SLOTS as u8), 0.0);
    let target = RouteTarget {
        target_id: NodeId::new(1),
        slot: 2,
        gate_bias: -0.5,
    };
    assert_eq!(effective_gate_score(&target, &scores), 1.0);
}

fn vm_node(id: u32, targets: &[(u32, u8, f32)], program: Vec<VmInstruction>) -> NodeGenome {
    NodeGenome::new(
        NodeId::new(id),
        vec![],
        BackendDef::Vm(VmBackendDef {
            register_count: 2,
            constants: vec![],
            program,
        }),
        targets
            .iter()
            .map(|&(target, slot, gate_bias)| RouteTarget {
                target_id: NodeId::new(target),
                slot,
                gate_bias,
            })
            .collect(),
    )
}

fn halt_vm() -> BackendDef {
    vm_node(0, &[], vec![VmInstruction::Halt])
        .backend_def()
        .clone()
}

fn two_node_genome() -> CreatureGenome {
    CreatureGenome::new(
        NodeId::new(0),
        vec![
            vm_node(0, &[(1, 0, 0.25)], vec![VmInstruction::Halt]),
            vm_node(1, &[], vec![VmInstruction::Halt]),
        ],
        default_founder_body(),
    )
}

#[test]
fn writes_gate_and_free_gate_slot_skip_written_and_used_slots() {
    let node = vm_node(
        0,
        &[(1, 0, 0.0)],
        vec![
            VmInstruction::WriteRouteGate { slot: 1, src: 0 },
            VmInstruction::Halt,
        ],
    );
    assert!(writes_gate(node.backend_def(), 1));
    assert!(!writes_gate(node.backend_def(), 0));
    assert_eq!(free_gate_slot(&node), Some(2));
}

#[test]
fn a_route_branch_adds_the_slot_target_detour_and_gate_write() {
    let mut genome = two_node_genome();
    genome
        .add_route_branch(0, NodeId::new(2), GateSource::Register(1), halt_vm())
        .unwrap();
    let source = &genome.nodes[0];
    assert_eq!(
        source.targets[1],
        RouteTarget {
            target_id: NodeId::new(2),
            slot: 1,
            gate_bias: 0.25,
        }
    );
    let BackendDef::Vm(vm) = source.backend_def() else {
        unreachable!()
    };
    assert_eq!(
        vm.program,
        vec![
            VmInstruction::WriteRouteGate { slot: 1, src: 1 },
            VmInstruction::Halt,
        ]
    );
    assert_eq!(
        genome.nodes[2],
        detour_node(NodeId::new(2), NodeId::new(1), halt_vm())
    );
}

#[test]
fn a_feedback_route_adds_a_losing_target_on_the_free_slot() {
    let mut genome = two_node_genome();
    genome
        .add_feedback_route(0, NodeId::new(0), GateSource::Register(0))
        .unwrap();
    assert_eq!(
        genome.nodes[0].targets[1],
        RouteTarget {
            target_id: NodeId::new(0),
            slot: 1,
            gate_bias: losing_bias(0.25),
        }
    );
    assert!(writes_gate(genome.nodes[0].backend_def(), 1));
    assert_eq!(genome.nodes.len(), 2);
}

#[test]
fn a_splice_routes_the_target_through_a_new_detour() {
    let mut genome = two_node_genome();
    let (detour, _) = genome.splice_node(0, 0, NodeId::new(2), halt_vm()).unwrap();
    assert_eq!(detour, 2, "the detour is appended");
    assert_eq!(genome.nodes[0].targets[0].target_id, NodeId::new(2));
    assert_eq!(
        genome.nodes[2],
        detour_node(NodeId::new(2), NodeId::new(1), halt_vm())
    );
}

#[test]
fn a_rejected_route_edit_writes_nothing() {
    let base = two_node_genome();
    let graph_source = GateSource::Graph(GraphSource::SharedMemory {
        slot: 0,
        previous: false,
    });
    type RouteEdit = fn(&mut CreatureGenome) -> Result<InheritanceMapping, RouteEditError>;
    let cases: [(RouteEditError, RouteEdit); 7] = [
        (RouteEditError::NodeOutOfRange, |g| {
            g.add_route_branch(5, NodeId::new(2), GateSource::Register(0), halt_vm())
        }),
        (RouteEditError::NotSingleRoute, |g| {
            g.add_route_branch(1, NodeId::new(2), GateSource::Register(0), halt_vm())
        }),
        (RouteEditError::NodeIdInUse, |g| {
            g.add_route_branch(0, NodeId::new(1), GateSource::Register(0), halt_vm())
        }),
        (RouteEditError::GateSource, |g| {
            g.add_route_branch(0, NodeId::new(2), GateSource::Register(2), halt_vm())
        }),
        (RouteEditError::NoIncumbent, |g| {
            g.add_feedback_route(1, NodeId::new(0), GateSource::Register(0))
        }),
        (RouteEditError::UnknownDestination, |g| {
            g.add_feedback_route(0, NodeId::new(9), GateSource::Register(0))
        }),
        (RouteEditError::TargetOutOfRange, |g| {
            g.splice_node(0, 1, NodeId::new(2), halt_vm())
                .map(|(_, inheritance)| inheritance)
        }),
    ];
    for (expected, edit) in cases {
        let mut genome = base.clone();
        assert_eq!(edit(&mut genome).map(|_| ()), Err(expected));
        assert_eq!(genome, base);
    }
    let mut genome = base.clone();
    assert_eq!(
        genome
            .add_feedback_route(0, NodeId::new(0), graph_source)
            .map(|_| ()),
        Err(RouteEditError::GateSource)
    );
    assert_eq!(genome, base);
}
