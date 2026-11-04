//! Public transport protocol types for the v3alpha2 cutover.

use serde::{Deserialize, Serialize};

use crate::query::projection::ProjectionSnapshot;
use crate::state::{
    CreatureSnapshot, FoodCell, HealthPayload, LastTickActions, MutationOperatorFunnelPayload,
    MutationOperatorValueTotalsPayload, MutationTargetReachabilityTotalPayload,
    PredationEventSnapshot, SimulationStatus, TransportPerfSnapshot,
};
pub use crate::types::PROTOCOL_VERSION;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum ZoomTier {
    Overview,
    Detail,
    Inspect,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMessage {
    SubscribeView {
        request_id: u64,
        x: u16,
        y: u16,
        width: u16,
        height: u16,
        canvas_width: u16,
        canvas_height: u16,
        zoom_tier: ZoomTier,
    },
    UnsubscribeView,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct PerfPayload {
    pub projection_publish_ms: f64,
    pub ws_frame_publish_ms: f64,
    pub subscriber_count: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct StatusEventPayload {
    pub state: SimulationStatus,
    pub population: usize,
    pub mean_energy: f32,
    pub last_tick_actions: LastTickActions,
    pub reproduction_actions_attempted_total: u64,
    pub reproduction_actions_spawned_total: u64,
    pub reproduction_actions_rejected_total: u64,
    pub predation_actions_attempted_total: u64,
    pub predation_actions_transferred_total: u64,
    pub predation_actions_rejected_total: u64,
    pub predation_kills_total: u64,
    pub predation_actions_by_result: std::collections::HashMap<String, u64>,
    pub give_actions_attempted_total: u64,
    pub give_actions_transferred_total: u64,
    pub give_actions_rejected_total: u64,
    pub give_actions_by_result: std::collections::HashMap<String, u64>,
    pub mutation_events_attempted_total: u64,
    pub mutation_events_applied_total: u64,
    pub mutation_events_skipped_total: u64,
    pub mutation_events_attempted_total_by_domain: std::collections::HashMap<String, u64>,
    pub mutation_events_applied_total_by_domain: std::collections::HashMap<String, u64>,
    pub mutation_events_attempted_total_by_operator: std::collections::HashMap<String, u64>,
    pub mutation_events_applied_total_by_operator: std::collections::HashMap<String, u64>,
    pub mutation_events_skipped_total_by_operator: std::collections::HashMap<String, u64>,
    pub mutation_operator_funnel_total_by_operator:
        std::collections::HashMap<String, MutationOperatorFunnelPayload>,
    pub mutation_skip_reasons_total_by_operator:
        std::collections::HashMap<String, std::collections::HashMap<String, u64>>,
    pub mutation_added_node_input_classes_total_by_operator:
        std::collections::HashMap<String, std::collections::HashMap<String, u64>>,
    pub mutation_added_node_world_inputs_total_by_operator:
        std::collections::HashMap<String, std::collections::HashMap<String, u64>>,
    pub vm_live_read_world_inputs_current: std::collections::HashMap<String, u64>,
    pub mutation_target_reachability_total: MutationTargetReachabilityTotalPayload,
    pub mutation_value_totals_by_operator:
        std::collections::HashMap<String, MutationOperatorValueTotalsPayload>,
    pub mutation_outcome_summary: MutationOperatorValueTotalsPayload,
    pub move_actions_blocked_total_by_cause: std::collections::HashMap<String, u64>,
    pub move_actions_blocked_avoidable_total_by_reader_state:
        std::collections::HashMap<String, u64>,
    pub move_attempts_with_barrier_neighbor_total_by_reader_state:
        std::collections::HashMap<String, u64>,
    pub move_blocked_barrier_with_barrier_neighbor_total_by_reader_state:
        std::collections::HashMap<String, u64>,
    pub reproduction_attempts_with_barrier_neighbor_total_by_reader_state:
        std::collections::HashMap<String, u64>,
    pub reproduction_invalid_target_barrier_with_barrier_neighbor_total_by_reader_state:
        std::collections::HashMap<String, u64>,
    pub reproduction_actions_rejected_invalid_target_total_by_cause:
        std::collections::HashMap<String, u64>,
    pub reproduction_actions_rejected_invalid_target_avoidable_total_by_reader_state:
        std::collections::HashMap<String, u64>,
    pub last_tick_food_occupancy_depletion_mean: f32,
    pub last_tick_food_occupancy_depletion_occupied_cells: u32,
    pub last_tick_food_growth_suppressed_by_occupancy_depletion: f32,
    pub last_tick_food_cells_with_type_inhibition: u32,
    pub last_tick_food_growth_suppressed_by_type_inhibition: f32,
    pub last_tick_compute_energy_total_mean: f32,
    pub last_tick_compute_energy_total_min: f32,
    pub last_tick_compute_energy_total_max: f32,
    pub last_tick_compute_energy_vm_mean: f32,
    pub last_tick_compute_energy_graph_mean: f32,
    pub perf: PerfPayload,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct FoodTypePayload {
    pub type_idx: u16,
    pub name: String,
    pub color: String,
    pub growth_inhibitor: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct WorldStaticPayload {
    pub width: u16,
    pub height: u16,
    pub barrier_mask: Vec<u8>,
    pub food_types: Vec<FoodTypePayload>,
    /// Quantized fertility overlay for primary food type (`type_idx = 0`).
    pub food_fertility_u8: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ViewRectPayload {
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ViewOverviewPayload {
    /// Overview payloads intentionally omit predation events; only detail views
    /// carry exact event locations because overview mode is aggregate-only.
    pub rect: ViewRectPayload,
    pub grid_width: u16,
    pub grid_height: u16,
    pub food: Vec<OverviewFoodCellPayload>,
    pub creature_count_u16: Vec<u16>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct OverviewFoodCellPayload {
    pub bucket_x: u16,
    pub bucket_y: u16,
    pub type_idx: u16,
    pub density: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ViewDetailPayload {
    pub rect: ViewRectPayload,
    pub width: u16,
    pub height: u16,
    pub food: Vec<FoodCell>,
    pub creatures: Vec<CreatureSnapshot>,
    pub predation_events: Vec<PredationEventSnapshot>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage {
    Status {
        protocol_version: String,
        projection_revision: u64,
        world_static_revision: u64,
        tick: u64,
        payload: StatusEventPayload,
    },
    Health {
        protocol_version: String,
        projection_revision: u64,
        world_static_revision: u64,
        tick: u64,
        payload: HealthPayload,
    },
    WorldStatic {
        protocol_version: String,
        projection_revision: u64,
        world_static_revision: u64,
        tick: u64,
        payload: WorldStaticPayload,
    },
    /// A barrier-only static change (T28.F02): the client replaces only its
    /// barrier mask and its `world_static_revision`.
    WorldBarriers {
        protocol_version: String,
        projection_revision: u64,
        world_static_revision: u64,
        tick: u64,
        barrier_mask: Vec<u8>,
    },
    /// A barrier-only static change as the cells that changed since the
    /// mask the session was last sent, at `from_world_static_revision`
    /// (T28.F03). Cell indices are `y * width + x`, ascending.
    WorldBarrierDiff {
        protocol_version: String,
        projection_revision: u64,
        from_world_static_revision: u64,
        world_static_revision: u64,
        tick: u64,
        added: Vec<u32>,
        removed: Vec<u32>,
    },
    ViewOverview {
        protocol_version: String,
        request_id: u64,
        projection_revision: u64,
        world_static_revision: u64,
        tick: u64,
        payload: ViewOverviewPayload,
    },
    ViewDetail {
        protocol_version: String,
        request_id: u64,
        projection_revision: u64,
        world_static_revision: u64,
        tick: u64,
        payload: ViewDetailPayload,
    },
}

#[must_use]
pub fn build_status_event_payload(
    snapshot: &ProjectionSnapshot,
    perf: &TransportPerfSnapshot,
    subscriber_count: usize,
) -> StatusEventPayload {
    let status = &snapshot.ws_frame.status;
    let health = &snapshot.ws_frame.health;

    StatusEventPayload {
        state: status.state,
        population: status.population,
        mean_energy: status.mean_energy,
        last_tick_actions: status.last_tick_actions.clone(),
        reproduction_actions_attempted_total: status.reproduction_actions_attempted_total,
        reproduction_actions_spawned_total: status.reproduction_actions_spawned_total,
        reproduction_actions_rejected_total: status.reproduction_actions_rejected_total,
        predation_actions_attempted_total: status.predation_actions_attempted_total,
        predation_actions_transferred_total: status.predation_actions_transferred_total,
        predation_actions_rejected_total: status.predation_actions_rejected_total,
        predation_kills_total: status.predation_kills_total,
        predation_actions_by_result: health.predation_actions_by_result.clone(),
        give_actions_attempted_total: status.give_actions_attempted_total,
        give_actions_transferred_total: status.give_actions_transferred_total,
        give_actions_rejected_total: status.give_actions_rejected_total,
        give_actions_by_result: health.give_actions_by_result.clone(),
        mutation_events_attempted_total: health.mutation_events_attempted_total,
        mutation_events_applied_total: health.mutation_events_applied_total,
        mutation_events_skipped_total: health.mutation_events_skipped_total,
        mutation_events_attempted_total_by_domain: health
            .mutation_events_attempted_total_by_domain
            .clone(),
        mutation_events_applied_total_by_domain: health
            .mutation_events_applied_total_by_domain
            .clone(),
        mutation_events_attempted_total_by_operator: health
            .mutation_events_attempted_total_by_operator
            .clone(),
        mutation_events_applied_total_by_operator: health
            .mutation_events_applied_total_by_operator
            .clone(),
        mutation_events_skipped_total_by_operator: health
            .mutation_events_skipped_total_by_operator
            .clone(),
        mutation_operator_funnel_total_by_operator: health
            .mutation_operator_funnel_total_by_operator
            .clone(),
        mutation_skip_reasons_total_by_operator: health
            .mutation_skip_reasons_total_by_operator
            .clone(),
        mutation_added_node_input_classes_total_by_operator: health
            .mutation_added_node_input_classes_total_by_operator
            .clone(),
        mutation_added_node_world_inputs_total_by_operator: health
            .mutation_added_node_world_inputs_total_by_operator
            .clone(),
        vm_live_read_world_inputs_current: health.vm_live_read_world_inputs_current.clone(),
        mutation_target_reachability_total: health.mutation_target_reachability_total.clone(),
        mutation_value_totals_by_operator: health.mutation_value_totals_by_operator.clone(),
        mutation_outcome_summary: health.mutation_outcome_summary.clone(),
        move_actions_blocked_total_by_cause: health.move_actions_blocked_total_by_cause.clone(),
        move_actions_blocked_avoidable_total_by_reader_state: health
            .move_actions_blocked_avoidable_total_by_reader_state
            .clone(),
        move_attempts_with_barrier_neighbor_total_by_reader_state: health
            .move_attempts_with_barrier_neighbor_total_by_reader_state
            .clone(),
        move_blocked_barrier_with_barrier_neighbor_total_by_reader_state: health
            .move_blocked_barrier_with_barrier_neighbor_total_by_reader_state
            .clone(),
        reproduction_attempts_with_barrier_neighbor_total_by_reader_state: health
            .reproduction_attempts_with_barrier_neighbor_total_by_reader_state
            .clone(),
        reproduction_invalid_target_barrier_with_barrier_neighbor_total_by_reader_state: health
            .reproduction_invalid_target_barrier_with_barrier_neighbor_total_by_reader_state
            .clone(),
        reproduction_actions_rejected_invalid_target_total_by_cause: health
            .reproduction_actions_rejected_invalid_target_total_by_cause
            .clone(),
        reproduction_actions_rejected_invalid_target_avoidable_total_by_reader_state: health
            .reproduction_actions_rejected_invalid_target_avoidable_total_by_reader_state
            .clone(),
        last_tick_food_occupancy_depletion_mean: status.last_tick_food_occupancy_depletion_mean,
        last_tick_food_occupancy_depletion_occupied_cells: status
            .last_tick_food_occupancy_depletion_occupied_cells,
        last_tick_food_growth_suppressed_by_occupancy_depletion: status
            .last_tick_food_growth_suppressed_by_occupancy_depletion,
        last_tick_food_cells_with_type_inhibition: status.last_tick_food_cells_with_type_inhibition,
        last_tick_food_growth_suppressed_by_type_inhibition: status
            .last_tick_food_growth_suppressed_by_type_inhibition,
        last_tick_compute_energy_total_mean: status.last_tick_compute_total_mean,
        last_tick_compute_energy_total_min: status.last_tick_compute_total_min,
        last_tick_compute_energy_total_max: status.last_tick_compute_total_max,
        last_tick_compute_energy_vm_mean: status.last_tick_compute_vm_mean,
        last_tick_compute_energy_graph_mean: status.last_tick_compute_graph_mean,
        perf: PerfPayload {
            projection_publish_ms: perf.projection_publish_ms,
            ws_frame_publish_ms: perf.ws_frame_publish_ms,
            subscriber_count,
        },
    }
}

#[must_use]
pub fn build_world_static_payload(snapshot: &ProjectionSnapshot) -> WorldStaticPayload {
    WorldStaticPayload {
        width: snapshot.ws_frame.frame.width,
        height: snapshot.ws_frame.frame.height,
        barrier_mask: snapshot.barrier_mask.to_vec(),
        food_types: snapshot
            .ws_frame
            .frame
            .food_types
            .iter()
            .map(|food_type| FoodTypePayload {
                type_idx: food_type.type_idx,
                name: food_type.name.clone(),
                color: food_type.color.clone(),
                growth_inhibitor: food_type.growth_inhibitor,
            })
            .collect(),
        food_fertility_u8: snapshot.food_fertility_u8.to_vec(),
    }
}

pub fn decode_client_message_text(text: &str) -> Result<ClientMessage, serde_json::Error> {
    serde_json::from_str(text)
}

pub fn decode_client_message_binary(
    bytes: &[u8],
) -> Result<ClientMessage, rmp_serde::decode::Error> {
    rmp_serde::from_slice(bytes)
}

pub fn encode_server_message(message: &ServerMessage) -> Result<Vec<u8>, rmp_serde::encode::Error> {
    rmp_serde::to_vec_named(message)
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use v3_core::config::SimulationConfig;
    use v3_core::simulation::{run_tick, seed_simulation};

    use crate::query::cache::build_food_fertility_u8;
    use crate::state::build_ws_frame;
    use crate::state::{
        CreatureSnapshot, FoodCell, LastTickActions, PredationEventSnapshot, SimHandle,
        SimulationStatus,
    };

    use super::{
        ClientMessage, ServerMessage, ViewDetailPayload, ViewRectPayload, ZoomTier,
        PROTOCOL_VERSION,
    };

    #[test]
    fn subscribe_view_json_decodes_to_typed_message() {
        let value = json!({
            "type": "subscribe_view",
            "request_id": 7u64,
            "x": 1u16,
            "y": 2u16,
            "width": 30u16,
            "height": 40u16,
            "canvas_width": 640u16,
            "canvas_height": 480u16,
            "zoom_tier": "detail"
        });

        let decoded: ClientMessage =
            serde_json::from_value(value).expect("client message should deserialize");

        assert_eq!(
            decoded,
            ClientMessage::SubscribeView {
                request_id: 7,
                x: 1,
                y: 2,
                width: 30,
                height: 40,
                canvas_width: 640,
                canvas_height: 480,
                zoom_tier: ZoomTier::Detail,
            }
        );
    }

    #[test]
    fn server_view_detail_roundtrips_through_msgpack() {
        let message = ServerMessage::ViewDetail {
            protocol_version: PROTOCOL_VERSION.to_string(),
            request_id: 9,
            projection_revision: 11,
            world_static_revision: 3,
            tick: 77,
            payload: ViewDetailPayload {
                rect: ViewRectPayload {
                    x: 1,
                    y: 2,
                    width: 4,
                    height: 5,
                },
                width: 4,
                height: 5,
                food: vec![
                    FoodCell {
                        x: 1,
                        y: 2,
                        type_idx: 0,
                        density: 0.5,
                    },
                    FoodCell {
                        x: 1,
                        y: 2,
                        type_idx: 1,
                        density: 0.25,
                    },
                ],
                creatures: vec![CreatureSnapshot {
                    id: 42,
                    x: 3,
                    y: 4,
                    energy: 2.0,
                    generation: 1,
                    phenotype_rgb: [1, 2, 3],
                }],
                predation_events: vec![PredationEventSnapshot {
                    attacker_x: 1,
                    attacker_y: 2,
                    victim_x: 3,
                    victim_y: 4,
                    energy_stolen: 5.0,
                    killed: false,
                }],
            },
        };

        let bytes = rmp_serde::to_vec_named(&message).expect("serialize server message");
        let decoded: ServerMessage =
            rmp_serde::from_slice(&bytes).expect("deserialize server message");

        match decoded {
            ServerMessage::ViewDetail {
                request_id,
                projection_revision,
                world_static_revision,
                tick,
                payload,
                ..
            } => {
                assert_eq!(request_id, 9);
                assert_eq!(projection_revision, 11);
                assert_eq!(world_static_revision, 3);
                assert_eq!(tick, 77);
                assert_eq!(payload.width, 4);
                assert_eq!(payload.creatures.len(), 1);
                assert_eq!(payload.creatures[0].id, 42);
                assert_eq!(payload.food.len(), 2);
                assert_eq!(payload.food[0].type_idx, 0);
                assert_eq!(payload.food[1].type_idx, 1);
            }
            other => panic!("expected view_detail message, got {other:?}"),
        }
    }

    #[test]
    fn server_health_roundtrips_food_depletion_metrics_through_msgpack() {
        let mut sim = seed_simulation(SimulationConfig::default(), 17);
        run_tick(&mut sim, &mut None);
        let cached_fertility_u8 = build_food_fertility_u8(sim.world.food());
        let handle = SimHandle {
            sim,
            status: SimulationStatus::Paused,
            active_trace: None,
            #[cfg(feature = "telemetry")]
            window_trace: None,
            cached_fertility_u8,
        };
        let frame = build_ws_frame(&handle);
        let message = ServerMessage::Health {
            protocol_version: PROTOCOL_VERSION.to_string(),
            projection_revision: 5,
            world_static_revision: 2,
            tick: frame.tick,
            payload: frame.health.clone(),
        };

        let bytes = rmp_serde::to_vec_named(&message).expect("serialize server message");
        let decoded: ServerMessage =
            rmp_serde::from_slice(&bytes).expect("deserialize server message");

        match decoded {
            ServerMessage::Health {
                projection_revision,
                world_static_revision,
                tick,
                payload,
                ..
            } => {
                assert_eq!(projection_revision, 5);
                assert_eq!(world_static_revision, 2);
                assert_eq!(tick, frame.tick);
                assert_eq!(
                    payload.last_tick_food_occupancy_depletion_mean,
                    frame.health.last_tick_food_occupancy_depletion_mean
                );
                assert_eq!(
                    payload.last_tick_food_occupancy_depletion_occupied_cells,
                    frame
                        .health
                        .last_tick_food_occupancy_depletion_occupied_cells
                );
                assert_eq!(
                    payload.last_tick_food_growth_suppressed_by_occupancy_depletion,
                    frame
                        .health
                        .last_tick_food_growth_suppressed_by_occupancy_depletion
                );
                assert_eq!(
                    payload.last_tick_food_cells_with_type_inhibition,
                    frame.health.last_tick_food_cells_with_type_inhibition
                );
                assert_eq!(
                    payload.last_tick_food_growth_suppressed_by_type_inhibition,
                    frame
                        .health
                        .last_tick_food_growth_suppressed_by_type_inhibition
                );
            }
            other => panic!("expected health message, got {other:?}"),
        }
    }

    #[test]
    fn status_payload_keeps_action_shape() {
        let payload = super::StatusEventPayload {
            state: SimulationStatus::Paused,
            population: 1,
            mean_energy: 2.0,
            last_tick_actions: LastTickActions {
                move_count: 1,
                eat: 2,
                reproduce: 3,
                noop: 4,
                steal: 5,
                give: 0,
                pick_up: 0,
                place: 0,
                predation_kills: 6,
            },
            reproduction_actions_attempted_total: 0,
            reproduction_actions_spawned_total: 0,
            reproduction_actions_rejected_total: 0,
            predation_actions_attempted_total: 0,
            predation_actions_transferred_total: 0,
            predation_actions_rejected_total: 0,
            predation_kills_total: 0,
            predation_actions_by_result: Default::default(),
            give_actions_attempted_total: 0,
            give_actions_transferred_total: 0,
            give_actions_rejected_total: 0,
            give_actions_by_result: Default::default(),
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
            mutation_target_reachability_total:
                super::MutationTargetReachabilityTotalPayload::default(),
            mutation_value_totals_by_operator: Default::default(),
            mutation_outcome_summary: Default::default(),
            move_actions_blocked_total_by_cause: Default::default(),
            move_actions_blocked_avoidable_total_by_reader_state: Default::default(),
            move_attempts_with_barrier_neighbor_total_by_reader_state: Default::default(),
            move_blocked_barrier_with_barrier_neighbor_total_by_reader_state: Default::default(),
            reproduction_attempts_with_barrier_neighbor_total_by_reader_state: Default::default(),
            reproduction_invalid_target_barrier_with_barrier_neighbor_total_by_reader_state:
                Default::default(),
            reproduction_actions_rejected_invalid_target_total_by_cause: Default::default(),
            reproduction_actions_rejected_invalid_target_avoidable_total_by_reader_state:
                Default::default(),
            last_tick_food_occupancy_depletion_mean: 0.12,
            last_tick_food_occupancy_depletion_occupied_cells: 3,
            last_tick_food_growth_suppressed_by_occupancy_depletion: 0.7,
            last_tick_food_cells_with_type_inhibition: 4,
            last_tick_food_growth_suppressed_by_type_inhibition: 0.5,
            last_tick_compute_energy_total_mean: 0.0,
            last_tick_compute_energy_total_min: 0.0,
            last_tick_compute_energy_total_max: 0.0,
            last_tick_compute_energy_vm_mean: 0.0,
            last_tick_compute_energy_graph_mean: 0.0,
            perf: super::PerfPayload {
                projection_publish_ms: 0.1,
                ws_frame_publish_ms: 0.2,
                subscriber_count: 3,
            },
        };

        let encoded = serde_json::to_value(payload).expect("serialize status payload");
        assert_eq!(encoded["last_tick_actions"]["move"], 1);
        assert!(
            (encoded["last_tick_food_occupancy_depletion_mean"]
                .as_f64()
                .expect("mean depletion should serialize as f64")
                - 0.12)
                .abs()
                < 1e-6
        );
        assert_eq!(
            encoded["last_tick_food_occupancy_depletion_occupied_cells"],
            3
        );
        assert!(
            (encoded["last_tick_food_growth_suppressed_by_occupancy_depletion"]
                .as_f64()
                .expect("suppressed growth should serialize as f64")
                - 0.7)
                .abs()
                < 1e-6
        );
        assert_eq!(encoded["last_tick_food_cells_with_type_inhibition"], 4);
        assert!(
            (encoded["last_tick_food_growth_suppressed_by_type_inhibition"]
                .as_f64()
                .expect("type inhibition suppression should serialize as f64")
                - 0.5)
                .abs()
                < 1e-6
        );
        assert!(encoded.get("last_tick_compute_total_mean").is_none());
    }
}
