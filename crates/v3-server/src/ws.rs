use axum::extract::ws::{Message, WebSocket};
use axum::extract::{State, WebSocketUpgrade};
use futures_util::{SinkExt, StreamExt};
use tokio::sync::broadcast;
use tracing::warn;

use crate::query::cache::view_intersects_dirty_rect;
use crate::query::projection::WorldStaticChange;
use crate::state::AppState;
use crate::transport::protocol::{
    build_status_event_payload, build_world_static_payload, decode_client_message_binary,
    decode_client_message_text, encode_server_message, ServerMessage, PROTOCOL_VERSION,
};
use crate::transport::session::{ProjectionNotice, StaticDelivery};
use crate::transport::session_registry::SessionId;
use crate::transport::view_assembler::{assemble_detail_payload, assemble_overview_payload};

pub async fn ws_handler(
    ws: WebSocketUpgrade,
    State(app): State<AppState>,
) -> impl axum::response::IntoResponse {
    ws.on_upgrade(|socket| handle_socket(socket, app))
}

async fn handle_socket(socket: WebSocket, app: AppState) {
    let session_id = {
        app.sessions
            .write()
            .expect("session registry lock poisoned")
            .insert()
    };
    let mut rx = app.ws_tx.subscribe();
    let (mut sender, mut receiver) = socket.split();

    loop {
        tokio::select! {
            biased;
            maybe_message = receiver.next() => {
                match maybe_message {
                    Some(Ok(message)) => {
                        match handle_client_message(&app, session_id, message) {
                            ClientMessageOutcome::Continue => {}
                            ClientMessageOutcome::Close => break,
                            ClientMessageOutcome::Send(batch) => {
                                for bytes in batch {
                                    if sender.send(Message::Binary(bytes)).await.is_err() {
                                        return;
                                    }
                                }
                            }
                        }
                    }
                    Some(Err(_)) | None => break,
                }
            }
            notice = rx.recv() => {
                // A lagged receiver dropped notices, a static change among
                // them perhaps: it resumes from a primed batch (T28.F02).
                let notice = match notice {
                    Ok(notice) => Ok(notice),
                    Err(broadcast::error::RecvError::Lagged(_)) => Ok(PRIMED_NOTICE),
                    Err(closed) => Err(closed),
                };
                match notice {
                    Ok(notice) => {
                        let Some(batch) = build_server_message_batch(&app, session_id, notice) else {
                            continue;
                        };

                        let mut failed = false;
                        for bytes in batch {
                            if sender.send(Message::Binary(bytes)).await.is_err() {
                                failed = true;
                                break;
                            }
                        }
                        if failed {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        }
    }

    let _ = app
        .sessions
        .write()
        .expect("session registry lock poisoned")
        .remove(session_id);
}

/// The notice a primed batch answers: the full view and a full
/// `world_static`, whatever was published before.
const PRIMED_NOTICE: ProjectionNotice = ProjectionNotice {
    projection_revision: 0,
    dirty_rect: None,
    world_static_change: WorldStaticChange::Full,
};

enum ClientMessageOutcome {
    Continue,
    Send(Vec<Vec<u8>>),
    Close,
}

fn handle_client_message(
    app: &AppState,
    session_id: SessionId,
    message: Message,
) -> ClientMessageOutcome {
    let decoded = match message {
        Message::Text(text) => decode_client_message_text(&text).ok(),
        Message::Binary(bytes) => decode_client_message_binary(&bytes).ok(),
        Message::Close(_) => return ClientMessageOutcome::Close,
        Message::Ping(_) | Message::Pong(_) => return ClientMessageOutcome::Continue,
    };

    let Some(decoded) = decoded else {
        return ClientMessageOutcome::Continue;
    };
    let should_prime = matches!(
        decoded,
        crate::transport::protocol::ClientMessage::SubscribeView { .. }
    );

    let _ = app
        .sessions
        .write()
        .expect("session registry lock poisoned")
        .apply_client_message(session_id, decoded);
    if should_prime {
        if let Some(batch) = build_server_message_batch(app, session_id, PRIMED_NOTICE) {
            return ClientMessageOutcome::Send(batch);
        }
    }

    ClientMessageOutcome::Continue
}

fn build_server_message_batch(
    app: &AppState,
    session_id: SessionId,
    notice: ProjectionNotice,
) -> Option<Vec<Vec<u8>>> {
    let snapshot = {
        app.projection
            .read()
            .expect("projection lock poisoned")
            .current()
            .clone()
    };
    let perf = app.perf.read().expect("perf lock poisoned").clone();
    let (delivery, static_delivery) = {
        let mut sessions = app
            .sessions
            .write()
            .expect("session registry lock poisoned");
        let subscription = sessions.active_subscription(session_id)?;
        let view_needed = notice
            .dirty_rect
            .is_none_or(|dirty_rect| view_intersects_dirty_rect(&subscription, dirty_rect));
        if !view_needed && notice.world_static_change == WorldStaticChange::Unchanged {
            return None;
        }
        let delivery = if view_needed {
            sessions.prepare_frame_delivery(
                session_id,
                ProjectionNotice {
                    projection_revision: snapshot
                        .projection_revision
                        .max(notice.projection_revision),
                    ..notice
                },
            )
        } else {
            None
        };
        let static_delivery = sessions.prepare_static_delivery(
            session_id,
            notice.world_static_change,
            snapshot.world_static_revision,
            snapshot.static_base_revision,
        );
        (delivery, static_delivery)
    };
    let mut messages = Vec::new();
    if let Some(delivery) = delivery {
        messages.push(ServerMessage::Status {
            protocol_version: PROTOCOL_VERSION.to_string(),
            projection_revision: snapshot.projection_revision,
            world_static_revision: snapshot.world_static_revision,
            tick: snapshot.ws_frame.tick,
            payload: build_status_event_payload(&snapshot, &perf, app.ws_tx.receiver_count()),
        });
        messages.push(ServerMessage::Health {
            protocol_version: PROTOCOL_VERSION.to_string(),
            projection_revision: snapshot.projection_revision,
            world_static_revision: snapshot.world_static_revision,
            tick: snapshot.ws_frame.tick,
            payload: snapshot.ws_frame.health.clone(),
        });
        messages.push(match delivery.subscription.zoom_tier {
            crate::transport::protocol::ZoomTier::Overview => ServerMessage::ViewOverview {
                protocol_version: PROTOCOL_VERSION.to_string(),
                request_id: delivery.request_id,
                projection_revision: snapshot.projection_revision,
                world_static_revision: snapshot.world_static_revision,
                tick: snapshot.ws_frame.tick,
                payload: assemble_overview_payload(&snapshot, &delivery.subscription),
            },
            crate::transport::protocol::ZoomTier::Detail
            | crate::transport::protocol::ZoomTier::Inspect => ServerMessage::ViewDetail {
                protocol_version: PROTOCOL_VERSION.to_string(),
                request_id: delivery.request_id,
                projection_revision: snapshot.projection_revision,
                world_static_revision: snapshot.world_static_revision,
                tick: snapshot.ws_frame.tick,
                payload: assemble_detail_payload(&snapshot, &delivery.subscription),
            },
        });
    }
    match static_delivery {
        Some(StaticDelivery::Full) => messages.push(ServerMessage::WorldStatic {
            protocol_version: PROTOCOL_VERSION.to_string(),
            projection_revision: snapshot.projection_revision,
            world_static_revision: snapshot.world_static_revision,
            tick: snapshot.ws_frame.tick,
            payload: build_world_static_payload(&snapshot),
        }),
        Some(StaticDelivery::Barriers) => messages.push(ServerMessage::WorldBarriers {
            protocol_version: PROTOCOL_VERSION.to_string(),
            projection_revision: snapshot.projection_revision,
            world_static_revision: snapshot.world_static_revision,
            tick: snapshot.ws_frame.tick,
            barrier_mask: snapshot.barrier_mask.to_vec(),
        }),
        None => {}
    }
    if messages.is_empty() {
        return None;
    }

    let mut encoded = Vec::with_capacity(messages.len());
    for message in messages {
        match encode_server_message(&message) {
            Ok(bytes) => encoded.push(bytes),
            Err(error) => {
                warn!(
                    ?error,
                    session_id,
                    projection_revision = snapshot.projection_revision,
                    "failed to encode websocket message batch"
                );
                return None;
            }
        }
    }

    Some(encoded)
}

#[cfg(test)]
mod tests {
    use v3_core::config::SimulationConfig;
    use v3_core::contracts::Position;

    use super::{build_server_message_batch, PRIMED_NOTICE};
    use crate::query::projection::WorldStaticChange;
    use crate::state::{build_ws_frame, AppState};
    use crate::transport::protocol::{ClientMessage, ServerMessage, ZoomTier};
    use crate::transport::session::ProjectionNotice;
    use crate::transport::session_registry::SessionId;

    fn subscribed_session(app: &AppState) -> SessionId {
        let mut sessions = app.sessions.write().unwrap();
        let session_id = sessions.insert();
        sessions
            .apply_client_message(
                session_id,
                ClientMessage::SubscribeView {
                    request_id: 1,
                    x: 0,
                    y: 0,
                    width: 8,
                    height: 8,
                    canvas_width: 320,
                    canvas_height: 240,
                    zoom_tier: ZoomTier::Overview,
                },
            )
            .unwrap();
        session_id
    }

    /// The static messages of the batch `notice` builds for `session_id`:
    /// `true` for a full `world_static`, `false` for `world_barriers`.
    fn static_messages(
        app: &AppState,
        session_id: SessionId,
        notice: ProjectionNotice,
    ) -> Vec<bool> {
        build_server_message_batch(app, session_id, notice)
            .unwrap_or_default()
            .iter()
            .filter_map(|bytes| match rmp_serde::from_slice(bytes).unwrap() {
                ServerMessage::WorldStatic { .. } => Some(true),
                ServerMessage::WorldBarriers { .. } => Some(false),
                _ => None,
            })
            .collect()
    }

    /// Flip the barrier on `pos`, publish the frame and return the notice it
    /// broadcast.
    async fn toggle_barrier(app: &AppState, pos: Position) -> ProjectionNotice {
        let mut handle = app.sim.lock().await;
        let walled = handle.sim.world.is_barrier(pos);
        handle.sim.world.set_barrier(pos, !walled);
        app.publish_ws_frame(build_ws_frame(&handle));
        ProjectionNotice {
            projection_revision: app.projection.read().unwrap().current().projection_revision,
            dirty_rect: None,
            world_static_change: WorldStaticChange::Barriers,
        }
    }

    /// T28.F02: a session that missed a full static change and then sees a
    /// barrier edit is sent a full `world_static`; one current with the base
    /// is sent the mask alone.
    #[tokio::test]
    async fn a_session_behind_the_static_base_gets_a_full_world_static_for_a_barrier_edit() {
        let mut config = SimulationConfig::default();
        config.world.width = 16;
        config.world.height = 16;
        config.population.initial_creatures = 0;
        let app = AppState::from_config(config, 0);
        let session_id = subscribed_session(&app);
        assert_eq!(static_messages(&app, session_id, PRIMED_NOTICE), [true]);
        let cell = Position::new(3, 3);

        let barriers = toggle_barrier(&app, cell).await;
        assert_eq!(static_messages(&app, session_id, barriers), [false]);

        // A forced full change this session never receives.
        {
            let handle = app.sim.lock().await;
            app.publish_startup_ws_frame(build_ws_frame(&handle));
        }
        let barriers = toggle_barrier(&app, cell).await;
        assert_eq!(static_messages(&app, session_id, barriers), [true]);

        let barriers = toggle_barrier(&app, cell).await;
        assert_eq!(static_messages(&app, session_id, barriers), [false]);
    }
}
