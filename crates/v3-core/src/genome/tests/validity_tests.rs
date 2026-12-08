//! T30.F05: the genome validity check, moved from the creature domain's
//! parseability gate, with a graph-failure case.
use crate::contracts::{NodeId, RouteTarget};
use crate::creature::founder::{default_founder_body, v3alpha1_founder_genome};
use crate::genome::cgp::{
    CgpGraphBackendDef, ComputeNode, ComputeNodeKind, GraphEdge, GraphInvariantViolation,
    GraphSource,
};
use crate::genome::learning::{HebbianRule, Learning};
use crate::genome::validity::GenomeValidityError;
use crate::genome::{BackendDef, CreatureGenome, NodeGenome, VmBackendDef, VmInstruction};

fn make_minimal_node(id: u32) -> NodeGenome {
    NodeGenome::new(
        NodeId::new(id),
        vec![],
        BackendDef::Vm(VmBackendDef {
            register_count: 1,
            constants: vec![],
            program: vec![VmInstruction::Halt],
        }),
        vec![],
    )
}

/// A Graph node whose one compute node reads a lone edge with a retention
/// outside `[0, 1]` (I1), built through the edge's wire form.
fn out_of_range_graph_node(id: u32) -> NodeGenome {
    let mut wire = serde_json::to_value(GraphEdge::new(
        GraphSource::SharedMemory {
            slot: 0,
            previous: false,
        },
        0.5,
    ))
    .unwrap();
    wire["learning"] = serde_json::to_value(Learning {
        rule: HebbianRule::Classic,
        learning_rate: 0.1,
        weight_clamp: 5.0,
        lamarckian: true,
        modulation: None,
        retention: 2.0,
    })
    .unwrap();
    let edge: GraphEdge = serde_json::from_value(wire).unwrap();
    let mut def = CgpGraphBackendDef::new_with_fixed_outputs();
    let _ = def.append_compute_node(ComputeNode::new(ComputeNodeKind::Add, vec![edge]));
    NodeGenome::new(NodeId::new(id), vec![], BackendDef::Graph(def), vec![])
}

#[test]
fn founder_genome_passes_validity() {
    assert_eq!(v3alpha1_founder_genome().validate(), Ok(()));
}

#[test]
fn empty_node_list_fails() {
    let genome = CreatureGenome::new(NodeId::new(0), vec![], default_founder_body());
    assert_eq!(genome.validate(), Err(GenomeValidityError::EmptyNodeList));
}

#[test]
fn duplicate_node_ids_fail() {
    let genome = CreatureGenome::new(
        NodeId::new(0),
        vec![make_minimal_node(0), make_minimal_node(0)],
        default_founder_body(),
    );
    assert_eq!(
        genome.validate(),
        Err(GenomeValidityError::DuplicateNodeId {
            node_index: 1,
            node_id: NodeId::new(0),
        })
    );
}

#[test]
fn unresolved_entry_node_passes_validity() {
    // entry_node_id resolution is not a validity requirement
    let genome = CreatureGenome::new(
        NodeId::new(99),
        vec![make_minimal_node(0)],
        default_founder_body(),
    );
    assert_eq!(genome.validate(), Ok(()));
}

#[test]
fn dangling_route_targets_pass_validity() {
    // targets may reference non-existent nodes (junk DNA)
    let mut node = make_minimal_node(0);
    node.targets.push(RouteTarget {
        target_id: NodeId::new(999),
        slot: 0,
        gate_bias: 0.0,
    });
    let genome = CreatureGenome::new(NodeId::new(0), vec![node], default_founder_body());
    assert_eq!(genome.validate(), Ok(()));
}

#[test]
fn a_broken_graph_fails_with_its_node_index() {
    let genome = CreatureGenome::new(
        NodeId::new(0),
        vec![make_minimal_node(0), out_of_range_graph_node(1)],
        default_founder_body(),
    );
    assert_eq!(
        genome.validate(),
        Err(GenomeValidityError::Graph {
            node_index: 1,
            violation: GraphInvariantViolation::PlasticityOutOfRange,
        })
    );
}

#[test]
fn a_duplicate_id_is_reported_before_a_broken_graph() {
    let genome = CreatureGenome::new(
        NodeId::new(0),
        vec![out_of_range_graph_node(0), make_minimal_node(0)],
        default_founder_body(),
    );
    assert_eq!(
        genome.validate(),
        Err(GenomeValidityError::DuplicateNodeId {
            node_index: 1,
            node_id: NodeId::new(0),
        })
    );
}
