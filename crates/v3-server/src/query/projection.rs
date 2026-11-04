//! Projection-backed read model.

use crate::query::cache::{build_barrier_mask, build_food_density_planes};
use crate::query::spatial_index::{CreatureTileIndex, DEFAULT_TILE_SIZE};
use crate::state::{build_ws_frame, SimHandle, WsFrame};

/// Published query-side snapshot.
#[derive(Clone, Debug)]
pub struct ProjectionSnapshot {
    pub projection_revision: u64,
    pub world_static_revision: u64,
    /// The `world_static_revision` of the last static change other than a
    /// barrier-only one (dimensions, food types, fertility; T28.F02): a
    /// client holding a full `world_static` at or past it can take a
    /// barrier-only change as a mask update.
    pub static_base_revision: u64,
    pub ws_frame: WsFrame,
    pub food_density_planes: Box<[f32]>,
    pub food_fertility_u8: std::sync::Arc<[u8]>,
    /// Shared with the previous snapshot while no barrier changes (T28.F03),
    /// so retained snapshots and sessions holding it share one mask.
    pub barrier_mask: std::sync::Arc<[u8]>,
    pub creature_tile_index: CreatureTileIndex,
}

/// Mutable store for the latest published projection snapshot.
#[derive(Debug)]
pub struct ProjectionStore {
    projection_revision: u64,
    world_static_revision: u64,
    static_base_revision: u64,
    snapshot: ProjectionSnapshot,
}

/// What a publication changed of the world's static content (T28.F02).
/// Either change advances the one `world_static_revision`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorldStaticChange {
    Unchanged,
    /// Only the barrier mask changed.
    Barriers,
    /// Dimensions, food types or fertility changed, or the publisher forced
    /// an invalidation.
    Full,
}

/// Revisions and static-content change information produced by a projection publish.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use = "projection publications must be forwarded to interested transport sessions"]
pub(crate) struct ProjectionPublication {
    pub(crate) projection_revision: u64,
    pub(crate) world_static_change: WorldStaticChange,
}

impl ProjectionStore {
    /// Build an initial projection from the provided simulation handle.
    #[must_use]
    pub fn from_handle(handle: &SimHandle) -> Self {
        Self::new(build_ws_frame(handle))
    }

    /// Build an initial projection from a materialized websocket frame.
    #[must_use]
    pub fn new(frame: WsFrame) -> Self {
        let snapshot = ProjectionSnapshot::from_ws_frame(1, 1, 1, frame);

        Self {
            projection_revision: snapshot.projection_revision,
            world_static_revision: snapshot.world_static_revision,
            static_base_revision: snapshot.static_base_revision,
            snapshot,
        }
    }

    /// Publish a new projection from an already-built websocket frame,
    /// telling a barrier-only change apart from a full static change.
    pub(crate) fn publish_ws_frame(
        &mut self,
        frame: WsFrame,
        force_world_static_invalidation: bool,
    ) -> ProjectionPublication {
        self.projection_revision += 1;
        let mut next_snapshot = ProjectionSnapshot::from_ws_frame(
            self.projection_revision,
            self.world_static_revision,
            self.static_base_revision,
            frame,
        );
        let same_barriers = self.snapshot.barrier_mask == next_snapshot.barrier_mask;
        if same_barriers {
            next_snapshot.barrier_mask = std::sync::Arc::clone(&self.snapshot.barrier_mask);
        }
        let world_static_change = if force_world_static_invalidation
            || !same_static_base(&self.snapshot, &next_snapshot)
        {
            WorldStaticChange::Full
        } else if !same_barriers {
            WorldStaticChange::Barriers
        } else {
            WorldStaticChange::Unchanged
        };
        if world_static_change != WorldStaticChange::Unchanged {
            self.world_static_revision += 1;
            next_snapshot.world_static_revision = self.world_static_revision;
        }
        if world_static_change == WorldStaticChange::Full {
            self.static_base_revision = self.world_static_revision;
            next_snapshot.static_base_revision = self.static_base_revision;
        }
        self.snapshot = next_snapshot;

        ProjectionPublication {
            projection_revision: self.snapshot.projection_revision,
            world_static_change,
        }
    }

    /// Borrow the currently published snapshot.
    #[must_use]
    pub fn current(&self) -> &ProjectionSnapshot {
        &self.snapshot
    }
}

impl ProjectionSnapshot {
    #[must_use]
    pub fn from_ws_frame(
        projection_revision: u64,
        world_static_revision: u64,
        static_base_revision: u64,
        ws_frame: WsFrame,
    ) -> Self {
        let food_density_planes = build_food_density_planes(&ws_frame.frame);
        let food_fertility_u8 = ws_frame.frame.food_fertility_u8.clone();
        let barrier_mask = build_barrier_mask(&ws_frame.frame).into();
        let creature_tile_index =
            CreatureTileIndex::build(DEFAULT_TILE_SIZE, &ws_frame.frame.creatures);

        Self {
            projection_revision,
            world_static_revision,
            static_base_revision,
            food_density_planes,
            food_fertility_u8,
            barrier_mask,
            creature_tile_index,
            ws_frame,
        }
    }
}

/// Whether the static content apart from the barrier mask is unchanged.
fn same_static_base(current: &ProjectionSnapshot, next: &ProjectionSnapshot) -> bool {
    current.ws_frame.frame.width == next.ws_frame.frame.width
        && current.ws_frame.frame.height == next.ws_frame.frame.height
        && current.ws_frame.frame.food_types == next.ws_frame.frame.food_types
        && current.food_fertility_u8 == next.food_fertility_u8
}

#[cfg(test)]
mod tests {
    use crate::state::{
        BarrierCell, CreatureSnapshot, FoodCell, FoodTypeSnapshot, FramePayload, HealthPayload,
        LastTickActions, SimulationStatus, StatusPayload, WsFrame,
    };

    use super::{ProjectionSnapshot, ProjectionStore, WorldStaticChange};

    fn sample_ws_frame() -> WsFrame {
        WsFrame {
            tick: 12,
            status: StatusPayload {
                state: SimulationStatus::Paused,
                population: 1,
                mean_energy: 5.0,
                last_tick_actions: LastTickActions {
                    move_count: 0,
                    eat: 0,
                    reproduce: 0,
                    noop: 0,
                    steal: 0,
                    give: 0,
                    pick_up: 0,
                    place: 0,
                    predation_kills: 0,
                },
                reproduction_actions_attempted_total: 0,
                reproduction_actions_spawned_total: 0,
                reproduction_actions_rejected_total: 0,
                predation_actions_attempted_total: 0,
                predation_actions_transferred_total: 0,
                predation_actions_rejected_total: 0,
                predation_kills_total: 0,
                give_actions_attempted_total: 0,
                give_actions_transferred_total: 0,
                give_actions_rejected_total: 0,
                last_tick_compute_total_mean: 0.0,
                last_tick_compute_total_min: 0.0,
                last_tick_compute_total_max: 0.0,
                last_tick_compute_vm_mean: 0.0,
                last_tick_compute_graph_mean: 0.0,
                last_tick_food_occupancy_depletion_mean: 0.0,
                last_tick_food_occupancy_depletion_occupied_cells: 0,
                last_tick_food_growth_suppressed_by_occupancy_depletion: 0.0,
                last_tick_food_cells_with_type_inhibition: 0,
                last_tick_food_growth_suppressed_by_type_inhibition: 0.0,
            },
            frame: FramePayload {
                width: 2,
                height: 2,
                creatures: vec![CreatureSnapshot {
                    id: 1,
                    x: 0,
                    y: 0,
                    energy: 10.0,
                    generation: 1,
                    phenotype_rgb: [1, 2, 3],
                }],
                food_types: vec![
                    FoodTypeSnapshot {
                        type_idx: 0,
                        name: "Primary".to_string(),
                        color: "#22c55e".to_string(),
                        growth_inhibitor: 0.2,
                    },
                    FoodTypeSnapshot {
                        type_idx: 1,
                        name: "Secondary".to_string(),
                        color: "#0ea5e9".to_string(),
                        growth_inhibitor: 0.3,
                    },
                ],
                food: vec![
                    FoodCell {
                        x: 0,
                        y: 0,
                        type_idx: 0,
                        density: 0.5,
                    },
                    FoodCell {
                        x: 1,
                        y: 1,
                        type_idx: 1,
                        density: 1.0,
                    },
                ],
                barriers: vec![BarrierCell { x: 1, y: 0 }],
                food_fertility_u8: vec![7u8; 4].into(),
            },
            health: HealthPayload {
                population: 1,
                mean_energy: 5.0,
                last_tick_food_occupancy_depletion_mean: 0.0,
                last_tick_food_occupancy_depletion_occupied_cells: 0,
                last_tick_food_growth_suppressed_by_occupancy_depletion: 0.0,
                last_tick_food_cells_with_type_inhibition: 0,
                last_tick_food_growth_suppressed_by_type_inhibition: 0.0,
                mutation_events_attempted_total: 0,
                mutation_events_applied_total: 0,
                mutation_events_skipped_total: 0,
                mutation_events_attempted_total_by_domain: Default::default(),
                mutation_events_applied_total_by_domain: Default::default(),
                mutation_events_attempted_total_by_operator: Default::default(),
                mutation_events_applied_total_by_operator: Default::default(),
                mutation_events_skipped_total_by_operator: Default::default(),
                mutation_operator_funnel_total_by_operator: Default::default(),
                mutation_skip_reasons_total_by_operator: Default::default(),
                mutation_added_node_input_classes_total_by_operator: Default::default(),
                mutation_added_node_world_inputs_total_by_operator: Default::default(),
                vm_live_read_world_inputs_current: Default::default(),
                mutation_target_reachability_total: Default::default(),
                mutation_value_totals_by_operator: Default::default(),
                mutation_outcome_summary: Default::default(),
                reproduction_actions_attempted_total: 0,
                reproduction_actions_spawned_total: 0,
                reproduction_actions_rejected_total: 0,
                reproduction_actions_rejected_total_by_reason: Default::default(),
                reproduction_actions_rejected_invalid_target_total_by_cause: Default::default(),
                reproduction_actions_rejected_invalid_target_avoidable_total_by_reader_state:
                    Default::default(),
                mutation_events_skipped_total_by_reason: Default::default(),
                move_actions_blocked_total_by_cause: Default::default(),
                move_actions_blocked_avoidable_total_by_reader_state: Default::default(),
                move_attempts_with_barrier_neighbor_total_by_reader_state: Default::default(),
                move_blocked_barrier_with_barrier_neighbor_total_by_reader_state: Default::default(
                ),
                reproduction_attempts_with_barrier_neighbor_total_by_reader_state: Default::default(
                ),
                reproduction_invalid_target_barrier_with_barrier_neighbor_total_by_reader_state:
                    Default::default(),
                predation_actions_attempted_total: 0,
                predation_actions_transferred_total: 0,
                predation_actions_rejected_total: 0,
                predation_kills_total: 0,
                predation_actions_by_result: Default::default(),
                give_actions_attempted_total: 0,
                give_actions_transferred_total: 0,
                give_actions_rejected_total: 0,
                give_actions_by_result: Default::default(),
                genome_complexity_mean: 0.0,
                genome_complexity_min: 0,
                genome_complexity_max: 0,
                deaths_total: 0,
                deaths_total_by_cause: Default::default(),
                food_total_density_by_type: Vec::new(),
                generation_mean: 0.0,
                generation_max: 0,
                genome_size_mean: 0.0,
                lineages_alive: 0,
                lineages_effective: 0.0,
                world_inputs_read_mean: 0.0,
                plasticity_changes_total: 0,
                shared_memory_writes_changed_total: 0,
                creature_ticks_total: 0,
            },
            predation_events: Vec::new(),
        }
    }

    #[test]
    fn projection_snapshot_builds_typed_density_planes() {
        let snapshot = ProjectionSnapshot::from_ws_frame(7, 3, 3, sample_ws_frame());

        assert_eq!(snapshot.food_density_planes.len(), 8);
        assert_eq!(&snapshot.food_density_planes[..4], &[0.5, 0.0, 0.0, 0.0]);
        assert_eq!(&snapshot.food_density_planes[4..], &[0.0, 0.0, 0.0, 1.0]);
        assert_eq!(snapshot.barrier_mask.len(), 1);
        assert_eq!(snapshot.food_fertility_u8.len(), 4);
    }

    #[test]
    fn world_static_revision_changes_when_growth_inhibitor_changes() {
        let initial = sample_ws_frame();
        let mut updated = sample_ws_frame();
        updated.frame.food_types[1].growth_inhibitor = 0.6;

        let mut store = ProjectionStore::new(initial);
        let publication = store.publish_ws_frame(updated, false);

        assert_eq!(publication.projection_revision, 2);
        assert_eq!(publication.world_static_change, WorldStaticChange::Full);
        assert_eq!(store.current().world_static_revision, 2);
    }

    #[test]
    fn forced_world_static_invalidation_advances_static_revision_for_identical_content() {
        // Arrange
        let mut store = ProjectionStore::new(sample_ws_frame());

        // Act
        let publication = store.publish_ws_frame(sample_ws_frame(), true);

        // Assert
        assert_eq!(publication.projection_revision, 2);
        assert_eq!(store.current().world_static_revision, 2);
        assert_eq!(publication.world_static_change, WorldStaticChange::Full);
    }

    /// A barrier-only change advances the one revision and leaves the base
    /// at the last full change; a later full change moves the base to it.
    #[test]
    fn a_barrier_only_change_advances_the_revision_and_keeps_the_base() {
        let mut store = ProjectionStore::new(sample_ws_frame());
        let mut walled = sample_ws_frame();
        walled.frame.barriers.push(BarrierCell { x: 0, y: 1 });

        let publication = store.publish_ws_frame(walled.clone(), false);
        assert_eq!(publication.world_static_change, WorldStaticChange::Barriers);
        assert_eq!(store.current().world_static_revision, 2);
        assert_eq!(store.current().static_base_revision, 1);

        let walled_mask = std::sync::Arc::clone(&store.current().barrier_mask);
        let unchanged = store.publish_ws_frame(walled.clone(), false);
        assert_eq!(unchanged.world_static_change, WorldStaticChange::Unchanged);
        assert_eq!(store.current().world_static_revision, 2);
        assert!(
            std::sync::Arc::ptr_eq(&walled_mask, &store.current().barrier_mask),
            "a publication changing no barrier shares the previous mask (T28.F03)"
        );

        walled.frame.food_types[1].growth_inhibitor = 0.6;
        let full = store.publish_ws_frame(walled, false);
        assert_eq!(full.world_static_change, WorldStaticChange::Full);
        assert_eq!(store.current().world_static_revision, 3);
        assert_eq!(store.current().static_base_revision, 3);
    }
}
