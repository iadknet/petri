pub mod action_decode;
pub(crate) mod cgp;
pub(crate) mod dispatch;
pub mod inputs;
pub mod mesh;
pub mod plasticity;
pub(crate) mod routing;
pub mod state;
pub mod trace;
pub mod traced_mesh;
pub mod traced_vm;
pub mod types;
pub mod vm;
pub mod vote_select;
pub use mesh::execute_creature_mesh;
pub use types::{sanitize_f32, MeshOutput, MeshSideOutputs};

#[cfg(test)]
mod cycle_tests;

#[cfg(test)]
mod vote_surface_tests;

#[cfg(test)]
pub(crate) mod vote_test_support;

#[cfg(test)]
mod decision_input_tests;
#[cfg(test)]
mod drive_tests;
#[cfg(test)]
mod pass_loop_tests;

#[cfg(test)]
mod cognition_tests;
