use rand::Rng;

use crate::genome::cgp::CgpGraphBackendDef;
use crate::genome::{BackendDef, VmBackendDef, VmInstruction};

pub(super) fn minimal_vm_backend() -> BackendDef {
    BackendDef::Vm(VmBackendDef {
        register_count: 1,
        constants: vec![],
        program: vec![VmInstruction::Halt],
    })
}

/// A blank graph carries no plastic edge, so it needs no seeds (T25.F06).
pub(super) fn blank_graph_backend() -> BackendDef {
    BackendDef::Graph(CgpGraphBackendDef::new_with_fixed_outputs())
}

/// Draw a detour's backend: either blank backend, with even odds.
pub(super) fn detour_backend(rng: &mut impl Rng) -> BackendDef {
    if rng.gen_bool(0.5) {
        blank_graph_backend()
    } else {
        minimal_vm_backend()
    }
}
