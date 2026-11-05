//! One node dispatch's inputs (T30.F23): what the mesh loop hands a mode
//! and its backend for one hop, and the one place a dispatch's
//! [`ResolveCtx`] is built from them.

use crate::config::RuntimeConfig;
use crate::contracts::{OUTPUT_SLOT_COUNT, SHARED_MEMORY_SLOTS};
use crate::runtime::inputs::ResolveCtx;
use crate::runtime::types::{MeshSideOutputs, WorkCounters, WriteSurfaces};
use crate::sensors::perception::SensorSnapshot;

/// One node dispatch's reads and per-tick accounts, borrowed for that
/// dispatch and built by the mesh loop once per hop.
///
/// The node, its index, the Graph runtime state and every trace sink stay
/// outside, as the backends' own state.
pub(crate) struct DispatchCtx<'a> {
    pub(crate) sensors: &'a SensorSnapshot,
    pub(crate) config: &'a RuntimeConfig,
    /// The bus: the previous dispatch's output slots, zeros at tick start.
    pub(crate) upstream_slots: &'a [f32; OUTPUT_SLOT_COUNT],
    pub(crate) prev_shared_memory: &'a [f32; SHARED_MEMORY_SLOTS],
    /// Energy consumed this tick before the dispatch.
    pub(crate) energy_consumed: f32,
    /// The creature's energy; the dispatch's charges are taken from it.
    pub(crate) energy: &'a mut f32,
    pub(crate) shared_memory: &'a mut [f32; SHARED_MEMORY_SLOTS],
    pub(crate) side_outputs: &'a mut MeshSideOutputs,
}

/// The accounts a dispatch writes while its [`ResolveCtx`] is live: the
/// fields of the context the resolve context does not borrow.
pub(crate) struct DispatchWrites<'a> {
    pub(crate) shared_memory: &'a mut [f32; SHARED_MEMORY_SLOTS],
    pub(crate) surfaces: &'a mut WriteSurfaces,
    pub(crate) work_counters: &'a mut WorkCounters,
}

impl DispatchCtx<'_> {
    /// The dispatch's input-resolution context at the site's `energy` and
    /// `energy_consumed`, beside the accounts the site may write while it
    /// reads. Nothing commits mid-dispatch, so every read the dispatch
    /// resolves sees one decision state (T19.F05).
    ///
    /// The one constructor of a dispatch's `ResolveCtx`: it borrows only the
    /// side-output fields a dispatch does not write, and lends the rest back.
    #[inline]
    pub(crate) fn resolve_ctx(
        &mut self,
        energy: f32,
        energy_consumed: f32,
    ) -> (ResolveCtx<'_>, DispatchWrites<'_>) {
        let MeshSideOutputs {
            action_queue,
            votes,
            previous_pass_votes,
            commit_counts,
            surfaces,
            work_counters,
            ..
        } = &mut *self.side_outputs;
        let ctx = ResolveCtx {
            sensors: self.sensors,
            upstream_slots: self.upstream_slots,
            energy,
            energy_consumed,
            action_queue,
            votes,
            previous_pass_votes,
            commit_counts,
            mesh_hops: work_counters.mesh_hops,
        };
        let writes = DispatchWrites {
            shared_memory: self.shared_memory,
            surfaces,
            work_counters,
        };
        (ctx, writes)
    }
}
