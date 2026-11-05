//! Fixtures shared by the VM mutator's test modules.

use crate::contracts::NodeId;
use crate::genome::{BackendDef, CreatureGenome, NodeGenome, VmBackendDef, VmInstruction};

/// A single-VM-node genome with `register_count` registers, no constants and
/// `program`.
pub(super) fn single_vm_node_genome(
    register_count: u8,
    program: Vec<VmInstruction>,
) -> CreatureGenome {
    CreatureGenome::new(
        NodeId::new(0),
        vec![NodeGenome::new(
            NodeId::new(0),
            vec![],
            BackendDef::Vm(VmBackendDef {
                register_count,
                constants: vec![],
                program,
            }),
            vec![],
        )],
        crate::creature::founder::default_founder_body(),
    )
}
