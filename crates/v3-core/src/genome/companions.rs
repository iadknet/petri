//! Structural facts about a genome's reachable mesh, shared by neighborhood
//! observations and removal-time reproductive-success accounting.

use crate::genome::analysis::{functional_complexity, mesh_reachable_nodes};
use crate::genome::cgp::{GraphSource, NodeClass, OutputSinkKind};
use crate::genome::learning::LearningLayout;
use crate::genome::mesh_annotations::MeshWriteClass;
use crate::genome::vm_isa::VmEffect;
use crate::genome::{BackendDef, CreatureGenome};

/// Structural facts about a genome's reachable mesh, independent of any
/// battery execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StructuralCompanions {
    pub functional_complexity: u32,
    pub reachable_node_count: usize,
    /// Any reachable VM instruction or graph edge reads shared memory
    /// (current or previous tick).
    pub reads_shared_memory: bool,
    /// Any reachable VM instruction or graph sink writes (or clears) shared
    /// memory.
    pub writes_shared_memory: bool,
    /// Any reachable graph compute node's kind is one of the stateful kinds
    /// (`DecayIntegrator`, `Momentum`, `Oscillator`, `AdaptiveGain`).
    pub has_stateful_compute_node: bool,
    /// Any reachable graph node's learning layout is non-empty (T25.F12).
    pub has_plasticity: bool,
}

/// Derive the structural companions for `genome`. Scans every instruction,
/// edge, and sink of every mesh-reachable node (mesh-level reachability, not
/// VM-internal instruction liveness, which T11.F02 owns).
#[must_use]
pub fn structural_companions(genome: &CreatureGenome) -> StructuralCompanions {
    let reachable = mesh_reachable_nodes(genome);
    let mut reads_shared_memory = false;
    let mut writes_shared_memory = false;
    let mut has_stateful_compute_node = false;
    let mut has_plasticity = false;

    for &node_idx in &reachable {
        let Some(node) = genome.nodes.get(node_idx) else {
            continue;
        };
        match &node.backend_def {
            BackendDef::Vm(vm) => {
                for instruction in &vm.program {
                    match instruction.effect() {
                        VmEffect::SharedMemoryRead(_) => reads_shared_memory = true,
                        VmEffect::Write(MeshWriteClass::Memory) => writes_shared_memory = true,
                        VmEffect::None
                        | VmEffect::Branch
                        | VmEffect::Terminal
                        | VmEffect::InputRead
                        | VmEffect::ActionQueueRead
                        | VmEffect::Write(_) => {}
                    }
                }
            }
            BackendDef::Graph(graph) => {
                if !LearningLayout::of(graph, &node.input_refs).is_empty() {
                    has_plasticity = true;
                }
                for compute_node in graph.compute_nodes() {
                    if compute_node.kind.class() == NodeClass::Stateful {
                        has_stateful_compute_node = true;
                    }
                    for edge in &compute_node.inputs {
                        if matches!(edge.source(), GraphSource::SharedMemory { .. }) {
                            reads_shared_memory = true;
                        }
                    }
                }
                for sink in graph.output_sinks() {
                    if sink.inputs.is_empty() {
                        continue;
                    }
                    if matches!(
                        sink.kind,
                        OutputSinkKind::WriteSlot(_) | OutputSinkKind::ClearSlot(_)
                    ) {
                        writes_shared_memory = true;
                    }
                }
            }
        }
    }

    StructuralCompanions {
        functional_complexity: functional_complexity(genome),
        reachable_node_count: reachable.len(),
        reads_shared_memory,
        writes_shared_memory,
        has_stateful_compute_node,
        has_plasticity,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::contracts::NodeId;
    use crate::genome::cgp::{CgpGraphBackendDef, ComputeNode, ComputeNodeKind, GraphEdge};
    use crate::genome::{HebbianRule, Learning, NodeGenome, VmBackendDef, VmInstruction};

    fn vm_genome(program: Vec<VmInstruction>) -> CreatureGenome {
        CreatureGenome::new(
            NodeId::new(1),
            vec![NodeGenome::new(
                NodeId::new(1),
                vec![],
                BackendDef::Vm(VmBackendDef {
                    register_count: 2,
                    constants: vec![],
                    program,
                }),
                vec![],
            )],
            crate::creature::founder::default_founder_body(),
        )
    }

    fn graph_genome(graph: CgpGraphBackendDef) -> CreatureGenome {
        CreatureGenome::new(
            NodeId::new(1),
            vec![NodeGenome::new(
                NodeId::new(1),
                vec![],
                BackendDef::Graph(graph),
                vec![],
            )],
            crate::creature::founder::default_founder_body(),
        )
    }

    #[test]
    fn a_vm_genome_with_no_memory_instructions_reads_and_writes_nothing() {
        let genome = vm_genome(vec![VmInstruction::Noop, VmInstruction::Halt]);
        let companions = structural_companions(&genome);
        assert!(!companions.reads_shared_memory);
        assert!(!companions.writes_shared_memory);
        assert!(!companions.has_stateful_compute_node);
        assert!(!companions.has_plasticity);
    }

    #[test]
    fn load_slot_prev_genome_reads_shared_memory_through_the_genome_api() {
        let genome = vm_genome(vec![VmInstruction::LoadSlotPrev {
            dst: 0,
            slot_idx: 2,
        }]);
        let companions = crate::genome::structural_companions(&genome);
        assert!(companions.reads_shared_memory);
    }

    #[test]
    fn all_vm_memory_forms_remain_structural_even_after_halt() {
        for (instruction, reads, writes) in [
            (
                VmInstruction::LoadSlot {
                    dst: 0,
                    slot_reg: 1,
                },
                true,
                false,
            ),
            (
                VmInstruction::LoadSlotImm {
                    dst: 0,
                    slot_idx: 1,
                },
                true,
                false,
            ),
            (
                VmInstruction::LoadSlotPrev {
                    dst: 0,
                    slot_idx: 1,
                },
                true,
                false,
            ),
            (
                VmInstruction::StoreSlot {
                    slot_reg: 1,
                    src: 0,
                },
                false,
                true,
            ),
            (
                VmInstruction::StoreSlotImm {
                    slot_idx: 1,
                    src: 0,
                },
                false,
                true,
            ),
            (VmInstruction::ClearSlot { slot_idx: 1 }, false, true),
        ] {
            let facts = structural_companions(&vm_genome(vec![VmInstruction::Halt, instruction]));
            assert_eq!(facts.reads_shared_memory, reads);
            assert_eq!(facts.writes_shared_memory, writes);
        }
    }

    #[test]
    fn a_vm_genome_with_load_slot_reads_shared_memory() {
        let genome = vm_genome(vec![VmInstruction::LoadSlotImm {
            dst: 0,
            slot_idx: 3,
        }]);
        let companions = structural_companions(&genome);
        assert!(companions.reads_shared_memory);
        assert!(!companions.writes_shared_memory);
    }

    #[test]
    fn a_vm_genome_with_store_slot_writes_shared_memory() {
        let genome = vm_genome(vec![VmInstruction::StoreSlotImm {
            slot_idx: 3,
            src: 0,
        }]);
        let companions = structural_companions(&genome);
        assert!(!companions.reads_shared_memory);
        assert!(companions.writes_shared_memory);
    }

    #[test]
    fn a_vm_genome_with_clear_slot_writes_shared_memory() {
        let genome = vm_genome(vec![VmInstruction::ClearSlot { slot_idx: 2 }]);
        assert!(structural_companions(&genome).writes_shared_memory);
    }

    #[test]
    fn a_graph_genome_with_no_stateful_structure_reports_nothing() {
        let graph = CgpGraphBackendDef::new_with_fixed_outputs();
        let genome = graph_genome(graph);
        let companions = structural_companions(&genome);
        assert!(!companions.reads_shared_memory);
        assert!(!companions.writes_shared_memory);
        assert!(!companions.has_stateful_compute_node);
        assert!(!companions.has_plasticity);
    }

    #[test]
    fn a_stateful_compute_node_kind_is_reported() {
        let mut graph = CgpGraphBackendDef::new_with_fixed_outputs();
        graph.append_compute_node(ComputeNode::new(
            ComputeNodeKind::DecayIntegrator(0.5),
            vec![],
        ));
        let genome = graph_genome(graph);
        let companions = structural_companions(&genome);
        assert!(companions.has_stateful_compute_node);
        assert!(!companions.has_plasticity);
    }

    #[test]
    fn a_plastic_compute_node_is_reported() {
        let mut graph = CgpGraphBackendDef::new_with_fixed_outputs();
        graph.append_compute_node(crate::genome::cgp::test_support::plastic_node(
            ComputeNodeKind::Add,
            vec![GraphEdge::new(
                GraphSource::InputLeaf {
                    ref_idx: 0,
                    sub_idx: 0,
                },
                1.0,
            )],
            Some(Learning {
                rule: HebbianRule::Classic,
                learning_rate: 0.1,
                weight_clamp: 1.0,
                lamarckian: false,
                modulation: None,
                retention: 1.0,
            }),
        ));
        let genome = graph_genome(graph);
        let companions = structural_companions(&genome);
        assert!(companions.has_plasticity);
        assert!(!companions.has_stateful_compute_node);
    }

    #[test]
    fn a_shared_memory_input_edge_reads_shared_memory() {
        let mut graph = CgpGraphBackendDef::new_with_fixed_outputs();
        graph.append_compute_node(ComputeNode::new(
            ComputeNodeKind::Add,
            vec![GraphEdge::new(
                GraphSource::SharedMemory {
                    slot: 0,
                    previous: false,
                },
                1.0,
            )],
        ));
        let genome = graph_genome(graph);
        assert!(structural_companions(&genome).reads_shared_memory);
    }

    #[test]
    fn a_wired_write_slot_sink_writes_shared_memory_but_an_unwired_one_does_not() {
        let mut graph = CgpGraphBackendDef::new_with_fixed_outputs();
        graph.append_compute_node(ComputeNode::new(ComputeNodeKind::Add, vec![]));
        let sink = graph.sink_surface(OutputSinkKind::WriteSlot(0));
        graph.push_edge(sink, GraphEdge::new(GraphSource::ComputeNode(0), 1.0));
        let genome = graph_genome(graph);
        assert!(structural_companions(&genome).writes_shared_memory);

        let unwired = graph_genome(CgpGraphBackendDef::new_with_fixed_outputs());
        assert!(!structural_companions(&unwired).writes_shared_memory);
    }
}
