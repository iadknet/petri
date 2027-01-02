use axum::extract::ws::{Message, WebSocket};
use axum::extract::{State, WebSocketUpgrade};
use futures_util::{Sink, SinkExt, Stream, StreamExt};
use tokio::sync::broadcast;
use tracing::warn;

use crate::query::cache::{barrier_mask_diff, view_intersects_dirty_rect};
use crate::query::projection::{ProjectionSnapshot, WorldStaticChange};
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
    let (sender, receiver) = socket.split();
    run_session(&app, sender, receiver).await;
}

/// Serves one session from `receiver` to `sender` until either side ends,
/// then removes it from the registry.
async fn run_session<S, R>(app: &AppState, mut sender: S, mut receiver: R)
where
    S: Sink<Message> + Unpin,
    R: Stream<Item = Result<Message, axum::Error>> + Unpin,
{
    let session_id = {
        app.sessions
            .write()
            .expect("session registry lock poisoned")
            .insert()
    };
    let mut rx = app.ws_tx.subscribe();

    // Every exit, a failed send among them, breaks to the cleanup below, so
    // the registry releases the session's retained delivered mask.
    loop {
        let batch = tokio::select! {
            biased;
            maybe_message = receiver.next() => match maybe_message {
                Some(Ok(message)) => match handle_client_message(app, session_id, message) {
                    ClientMessageOutcome::Continue => continue,
                    ClientMessageOutcome::Close => break,
                    ClientMessageOutcome::Send(batch) => batch,
                },
                Some(Err(_)) | None => break,
            },
            notice = rx.recv() => match resume_lagged(notice) {
                Ok(notice) => match build_server_message_batch(app, session_id, notice) {
                    Some(batch) => batch,
                    None => continue,
                },
                Err(_) => break,
            },
        };
        if !send_batch(&mut sender, batch).await {
            break;
        }
    }

    let _ = app
        .sessions
        .write()
        .expect("session registry lock poisoned")
        .remove(session_id);
}

/// Sends `batch` in order; `false` once a send fails.
async fn send_batch<S: Sink<Message> + Unpin>(sender: &mut S, batch: Vec<Vec<u8>>) -> bool {
    for bytes in batch {
        if sender.send(Message::Binary(bytes.into())).await.is_err() {
            return false;
        }
    }
    true
}

/// A lagged receiver dropped notices, a static change among them perhaps:
/// it resumes from a primed batch (T28.F02).
fn resume_lagged(
    notice: Result<ProjectionNotice, broadcast::error::RecvError>,
) -> Result<ProjectionNotice, broadcast::error::RecvError> {
    match notice {
        Err(broadcast::error::RecvError::Lagged(_)) => Ok(PRIMED_NOTICE),
        other => other,
    }
}

/// At least the encoded bytes a `world_barrier_diff` adds over a
/// `world_barriers` message of the same revisions: its extra field names,
/// the `from` revision and the two array headers (T28.F03).
const DIFF_OVERHEAD_BYTES: usize = 64;

/// The most encoded bytes one cell index takes in a diff: MessagePack
/// writes an index above 65,535 as a five-byte `uint32`.
const DIFF_CELL_BYTES: usize = 5;

/// The barrier message for a session last sent `previous` at
/// `from_revision`: a diff when its encoding is no larger than the full
/// mask's (each mask byte takes at least one encoded byte), and the full
/// mask as `world_barriers` otherwise (T28.F03).
fn barrier_message(
    snapshot: &ProjectionSnapshot,
    from_revision: u64,
    previous: &[u8],
) -> ServerMessage {
    let next = &snapshot.barrier_mask;
    let diff = next
        .len()
        .checked_sub(DIFF_OVERHEAD_BYTES)
        .and_then(|budget| barrier_mask_diff(previous, next, budget / DIFF_CELL_BYTES));
    match diff {
        Some(diff) => ServerMessage::WorldBarrierDiff {
            protocol_version: PROTOCOL_VERSION.to_string(),
            projection_revision: snapshot.projection_revision,
            from_world_static_revision: from_revision,
            world_static_revision: snapshot.world_static_revision,
            tick: snapshot.ws_frame.tick,
            added: diff.added,
            removed: diff.removed,
        },
        None => ServerMessage::WorldBarriers {
            protocol_version: PROTOCOL_VERSION.to_string(),
            projection_revision: snapshot.projection_revision,
            world_static_revision: snapshot.world_static_revision,
            tick: snapshot.ws_frame.tick,
            barrier_mask: next.to_vec(),
        },
    }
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
        let static_delivery =
            sessions.prepare_static_delivery(session_id, notice.world_static_change, &snapshot);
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
        Some(StaticDelivery::Barriers {
            from_revision,
            previous,
        }) => messages.push(barrier_message(&snapshot, from_revision, &previous)),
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
    use axum::extract::ws::Message;
    use futures_util::{sink, stream, StreamExt};
    use tokio::sync::broadcast;
    use v3_core::config::SimulationConfig;
    use v3_core::contracts::Position;

    use super::{
        build_server_message_batch, resume_lagged, run_session, DIFF_CELL_BYTES,
        DIFF_OVERHEAD_BYTES, PRIMED_NOTICE,
    };
    use crate::query::cache::barrier_mask_diff;
    use crate::query::projection::WorldStaticChange;
    use crate::state::{build_ws_frame, AppState};
    use crate::transport::protocol::{
        encode_server_message, ClientMessage, ServerMessage, ZoomTier, PROTOCOL_VERSION,
    };
    use crate::transport::session::ProjectionNotice;
    use crate::transport::session_registry::SessionId;

    /// The static message of a batch.
    #[derive(Debug, PartialEq, Eq)]
    enum Static {
        Full,
        Mask,
        Diff {
            from: u64,
            to: u64,
            added: Vec<u32>,
            removed: Vec<u32>,
        },
    }

    /// A `width`-square world with no creatures.
    fn app(width: u16) -> AppState {
        let mut config = SimulationConfig::default();
        config.world.width = width;
        config.world.height = width;
        config.population.initial_creatures = 0;
        AppState::from_config(config, 0)
    }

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

    /// The static messages of the batch `notice` builds for `session_id`.
    fn static_messages(
        app: &AppState,
        session_id: SessionId,
        notice: ProjectionNotice,
    ) -> Vec<Static> {
        build_server_message_batch(app, session_id, notice)
            .unwrap_or_default()
            .iter()
            .filter_map(|bytes| match rmp_serde::from_slice(bytes).unwrap() {
                ServerMessage::WorldStatic { .. } => Some(Static::Full),
                ServerMessage::WorldBarriers { .. } => Some(Static::Mask),
                ServerMessage::WorldBarrierDiff {
                    from_world_static_revision,
                    world_static_revision,
                    added,
                    removed,
                    ..
                } => Some(Static::Diff {
                    from: from_world_static_revision,
                    to: world_static_revision,
                    added,
                    removed,
                }),
                _ => None,
            })
            .collect()
    }

    fn static_revision(app: &AppState) -> u64 {
        app.projection
            .read()
            .unwrap()
            .current()
            .world_static_revision
    }

    /// Flip the barrier on each of `cells`, publish one frame and return the
    /// notice it broadcast.
    async fn toggle_barriers(app: &AppState, cells: &[Position]) -> ProjectionNotice {
        let mut handle = app.sim.lock().await;
        for &pos in cells {
            let walled = handle.sim.world.is_barrier(pos);
            handle.sim.world.set_barrier(pos, !walled);
        }
        app.publish_ws_frame(build_ws_frame(&handle));
        ProjectionNotice {
            projection_revision: app.projection.read().unwrap().current().projection_revision,
            dirty_rect: None,
            world_static_change: WorldStaticChange::Barriers,
        }
    }

    /// T28.F02: a session that missed a full static change and then sees a
    /// barrier edit is sent a full `world_static`; one current with the base
    /// is sent the change alone.
    #[tokio::test]
    async fn a_session_behind_the_static_base_gets_a_full_world_static_for_a_barrier_edit() {
        let app = app(32);
        let session_id = subscribed_session(&app);
        assert_eq!(
            static_messages(&app, session_id, PRIMED_NOTICE),
            [Static::Full]
        );
        let cell = Position::new(3, 3);

        let barriers = toggle_barriers(&app, &[cell]).await;
        assert!(matches!(
            static_messages(&app, session_id, barriers)[..],
            [Static::Diff { .. }]
        ));

        // A forced full change this session never receives.
        {
            let handle = app.sim.lock().await;
            app.publish_startup_ws_frame(build_ws_frame(&handle));
        }
        let barriers = toggle_barriers(&app, &[cell]).await;
        assert_eq!(static_messages(&app, session_id, barriers), [Static::Full]);

        let barriers = toggle_barriers(&app, &[cell]).await;
        assert!(matches!(
            static_messages(&app, session_id, barriers)[..],
            [Static::Diff { .. }]
        ));
    }

    /// T28.F03: two barrier publications before the session reads reach it
    /// as one diff from the revision it holds, and a repeated notice sends no
    /// static message.
    #[tokio::test]
    async fn two_barrier_publications_reach_a_session_as_one_diff_from_its_revision() {
        let app = app(32);
        let session_id = subscribed_session(&app);
        assert_eq!(
            static_messages(&app, session_id, PRIMED_NOTICE),
            [Static::Full]
        );
        let held = static_revision(&app);

        let first = toggle_barriers(&app, &[Position::new(1, 0)]).await;
        let second = toggle_barriers(&app, &[Position::new(2, 1)]).await;
        assert_eq!(
            static_messages(&app, session_id, second),
            [Static::Diff {
                from: held,
                to: held + 2,
                added: vec![1, 32 + 2],
                removed: vec![],
            }]
        );
        assert_eq!(static_messages(&app, session_id, first), []);
        assert_eq!(static_messages(&app, session_id, second), []);
    }

    /// T28.F03: a change of more cells than a diff can carry under the full
    /// mask's size, or on a world whose mask is smaller than the diff's
    /// overhead, is sent as the full mask.
    #[tokio::test]
    async fn a_change_above_the_cap_sends_the_full_mask() {
        // A 32² mask is 128 bytes: at most (128 - 64) / 5 = 12 cells.
        let app = app(32);
        let session_id = subscribed_session(&app);
        static_messages(&app, session_id, PRIMED_NOTICE);
        let cells: Vec<_> = (0..13).map(|x| Position::new(x, 5)).collect();
        let barriers = toggle_barriers(&app, &cells).await;
        assert_eq!(static_messages(&app, session_id, barriers), [Static::Mask]);
        let barriers = toggle_barriers(&app, &cells[..12]).await;
        assert!(matches!(
            static_messages(&app, session_id, barriers)[..],
            [Static::Diff { .. }]
        ));

        // A 16² mask (32 bytes) is under the overhead.
        let tiny = self::app(16);
        let session_id = subscribed_session(&tiny);
        static_messages(&tiny, session_id, PRIMED_NOTICE);
        let barriers = toggle_barriers(&tiny, &[Position::new(1, 1)]).await;
        assert_eq!(static_messages(&tiny, session_id, barriers), [Static::Mask]);
    }

    /// T28.F03: at the cap's worst case — every index above 65,535 and an
    /// all-zero next mask — the encoded diff is no larger than the encoded
    /// `world_barriers` message.
    #[test]
    fn a_diff_at_the_cap_encodes_no_larger_than_the_full_mask() {
        let cell_count = 300 * 300;
        let mask_len = cell_count / 8 + 1;
        let max_cells = (mask_len - DIFF_OVERHEAD_BYTES) / DIFF_CELL_BYTES;
        let mut previous = vec![0u8; mask_len];
        for cell in (cell_count - max_cells)..cell_count {
            previous[cell / 8] |= 1 << (cell % 8);
        }
        let next = vec![0u8; mask_len];
        let diff = barrier_mask_diff(&previous, &next, max_cells).expect("a diff at the cap");
        assert_eq!(diff.removed.len(), max_cells);
        assert!(diff.removed.iter().all(|&cell| cell > 65_535));

        let diff = encode_server_message(&ServerMessage::WorldBarrierDiff {
            protocol_version: PROTOCOL_VERSION.to_string(),
            projection_revision: u64::MAX,
            from_world_static_revision: u64::MAX,
            world_static_revision: u64::MAX,
            tick: u64::MAX,
            added: diff.added,
            removed: diff.removed,
        })
        .unwrap();
        let full = encode_server_message(&ServerMessage::WorldBarriers {
            protocol_version: PROTOCOL_VERSION.to_string(),
            projection_revision: u64::MAX,
            world_static_revision: u64::MAX,
            tick: u64::MAX,
            barrier_mask: next,
        })
        .unwrap();
        assert!(
            diff.len() <= full.len(),
            "diff {} bytes, full mask {} bytes",
            diff.len(),
            full.len()
        );
    }

    /// T28.F02: a lagged receiver resumes from the primed notice, whose batch
    /// carries a full `world_static` even for a session current with the
    /// base.
    #[tokio::test]
    async fn a_lagged_receiver_gets_the_primed_batch() {
        let (tx, mut rx) = broadcast::channel(1);
        let notice = ProjectionNotice {
            projection_revision: 9,
            dirty_rect: None,
            world_static_change: WorldStaticChange::Barriers,
        };
        tx.send(notice).unwrap();
        tx.send(notice).unwrap();
        let resumed = resume_lagged(rx.recv().await).expect("a lagged receiver resumes");
        assert_eq!(resumed, PRIMED_NOTICE);

        let app = app(32);
        let session_id = subscribed_session(&app);
        static_messages(&app, session_id, PRIMED_NOTICE);
        assert_eq!(static_messages(&app, session_id, resumed), [Static::Full]);
    }

    /// A failed send of the subscribe response ends the session through the
    /// registry cleanup, releasing its retained delivered mask.
    #[tokio::test]
    async fn a_failed_subscribe_response_send_removes_the_session() {
        let app = app(32);
        let subscribe = serde_json::json!({
            "type": "subscribe_view",
            "request_id": 1,
            "x": 0,
            "y": 0,
            "width": 8,
            "height": 8,
            "canvas_width": 320,
            "canvas_height": 240,
            "zoom_tier": "overview"
        });
        let receiver = stream::iter([Ok(Message::Text(subscribe.to_string().into()))])
            .chain(stream::pending());

        // Every send fails, as a closed socket's does.
        let failing = Box::pin(sink::unfold((), |(), _: Message| async {
            Err::<(), ()>(())
        }));

        run_session(&app, failing, receiver).await;

        assert!(app.sessions.read().unwrap().is_empty());
    }
}
