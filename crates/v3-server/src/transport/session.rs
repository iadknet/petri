//! WebSocket session state and projection notifications.

use std::sync::Arc;

use crate::query::cache::DirtyRect;
use crate::query::projection::{ProjectionSnapshot, WorldStaticChange};
use crate::transport::protocol::{ClientMessage, ZoomTier};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProjectionNotice {
    pub projection_revision: u64,
    pub dirty_rect: Option<DirtyRect>,
    pub world_static_change: WorldStaticChange,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewSubscription {
    pub request_id: u64,
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
    pub canvas_width: u16,
    pub canvas_height: u16,
    pub zoom_tier: ZoomTier,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PendingFrameDelivery {
    pub request_id: u64,
    pub projection_revision: u64,
    pub subscription: ViewSubscription,
}

/// The world-static message a session is sent (T28.F02, T28.F03).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StaticDelivery {
    /// The full `world_static` payload.
    Full,
    /// The barrier mask changed since the one the session was last sent:
    /// a `world_barrier_diff` from `previous`, or the full mask as
    /// `world_barriers`.
    Barriers {
        /// The `world_static_revision` of `previous`.
        from_revision: u64,
        /// The mask the session was last sent.
        previous: Arc<[u8]>,
    },
}

/// The static state a session was last sent (T28.F03).
#[derive(Clone, Debug)]
struct DeliveredStatic {
    /// The `world_static_revision` of the last full `world_static` sent,
    /// which keeps the session's static base valid.
    full_revision: u64,
    /// The `world_static_revision` of the last mask sent, full or as a diff.
    barrier_revision: u64,
    /// The last mask sent.
    barrier_mask: Arc<[u8]>,
}

#[derive(Clone, Debug, Default)]
pub struct TransportSession {
    active_subscription: Option<ViewSubscription>,
    last_delivery: Option<PendingFrameDelivery>,
    delivered_static: Option<DeliveredStatic>,
}

impl TransportSession {
    pub fn apply_client_message(
        &mut self,
        message: ClientMessage,
    ) -> Result<(), std::convert::Infallible> {
        match message {
            ClientMessage::SubscribeView {
                request_id,
                x,
                y,
                width,
                height,
                canvas_width,
                canvas_height,
                zoom_tier,
            } => {
                if self
                    .active_subscription
                    .is_some_and(|active| request_id < active.request_id)
                {
                    return Ok(());
                }

                self.active_subscription = Some(ViewSubscription {
                    request_id,
                    x,
                    y,
                    width,
                    height,
                    canvas_width,
                    canvas_height,
                    zoom_tier,
                });
                self.last_delivery = None;
            }
            ClientMessage::UnsubscribeView => {
                self.active_subscription = None;
                self.last_delivery = None;
            }
        }

        Ok(())
    }

    #[must_use]
    pub fn active_subscription(&self) -> Option<&ViewSubscription> {
        self.active_subscription.as_ref()
    }

    pub fn prepare_frame_delivery(
        &mut self,
        notice: ProjectionNotice,
    ) -> Option<PendingFrameDelivery> {
        let subscription = self.active_subscription?;
        if self.last_delivery.is_some_and(|last| {
            last.request_id == subscription.request_id
                && last.projection_revision >= notice.projection_revision
        }) {
            return None;
        }

        let delivery = PendingFrameDelivery {
            request_id: subscription.request_id,
            projection_revision: notice.projection_revision,
            subscription,
        };
        self.last_delivery = Some(delivery);
        Some(delivery)
    }

    /// The static message `snapshot` calls for (T28.F03): a full
    /// `world_static` for a `Full` notice (a full static change or the primed
    /// notice) or a session whose last full `world_static` is absent or
    /// below the snapshot's `static_base_revision`; nothing when the session
    /// already holds the snapshot's `world_static_revision`; otherwise the
    /// barrier change from the mask it was last sent. Records what it
    /// decides to send, so a repeated notice sends nothing and a session
    /// that skipped publications is answered from its own state.
    pub fn prepare_static_delivery(
        &mut self,
        change: WorldStaticChange,
        snapshot: &ProjectionSnapshot,
    ) -> Option<StaticDelivery> {
        let revision = snapshot.world_static_revision;
        let current = self.delivered_static.as_mut().filter(|delivered| {
            change != WorldStaticChange::Full
                && delivered.full_revision >= snapshot.static_base_revision
        });
        match current {
            None => {
                self.delivered_static = Some(DeliveredStatic {
                    full_revision: revision,
                    barrier_revision: revision,
                    barrier_mask: Arc::clone(&snapshot.barrier_mask),
                });
                Some(StaticDelivery::Full)
            }
            Some(delivered) if delivered.barrier_revision == revision => None,
            Some(delivered) => Some(StaticDelivery::Barriers {
                from_revision: std::mem::replace(&mut delivered.barrier_revision, revision),
                previous: std::mem::replace(
                    &mut delivered.barrier_mask,
                    Arc::clone(&snapshot.barrier_mask),
                ),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::transport::protocol::{ClientMessage, ZoomTier};

    use super::{
        ProjectionNotice, ProjectionSnapshot, StaticDelivery, TransportSession, WorldStaticChange,
    };

    #[test]
    fn latest_subscribe_request_wins() {
        let mut session = TransportSession::default();

        session
            .apply_client_message(ClientMessage::SubscribeView {
                request_id: 5,
                x: 0,
                y: 0,
                width: 10,
                height: 10,
                canvas_width: 100,
                canvas_height: 100,
                zoom_tier: ZoomTier::Overview,
            })
            .expect("initial subscribe should succeed");
        session
            .apply_client_message(ClientMessage::SubscribeView {
                request_id: 4,
                x: 1,
                y: 1,
                width: 11,
                height: 11,
                canvas_width: 101,
                canvas_height: 101,
                zoom_tier: ZoomTier::Detail,
            })
            .expect("stale subscribe should be safely ignored");

        let active = session
            .active_subscription()
            .expect("session should stay subscribed");
        assert_eq!(active.request_id, 5);
        assert_eq!(active.zoom_tier, ZoomTier::Overview);
    }

    /// A snapshot of a tiny world at `revision` over `base`, its mask `mask`.
    fn snapshot(revision: u64, base: u64, mask: &[u8]) -> ProjectionSnapshot {
        let mut config = v3_core::config::SimulationConfig::default();
        config.world.width = 4;
        config.world.height = 4;
        config.population.initial_creatures = 0;
        let app = crate::state::AppState::from_config(config, 0);
        let mut snapshot = app.projection.read().unwrap().current().clone();
        snapshot.world_static_revision = revision;
        snapshot.static_base_revision = base;
        snapshot.barrier_mask = mask.into();
        snapshot
    }

    /// The delivery rule (T28.F03): a full `world_static` until the session
    /// holds one at or past the base, then the barrier change from the mask
    /// it was last sent, and nothing for a revision it already holds.
    #[test]
    fn a_barrier_change_is_sent_from_the_sessions_last_mask() {
        let mut session = TransportSession::default();
        assert_eq!(
            session.prepare_static_delivery(WorldStaticChange::Barriers, &snapshot(2, 1, &[1, 0])),
            Some(StaticDelivery::Full),
            "a session holding no full static gets one"
        );
        assert_eq!(
            session.prepare_static_delivery(WorldStaticChange::Barriers, &snapshot(2, 1, &[1, 0])),
            None,
            "a notice the session already answered sends nothing"
        );
        // Two publications (3, 4) the session reads once: one change from 2.
        assert_eq!(
            session.prepare_static_delivery(WorldStaticChange::Unchanged, &snapshot(4, 1, &[3, 1])),
            Some(StaticDelivery::Barriers {
                from_revision: 2,
                previous: [1, 0].into(),
            }),
            "a session that skipped publications is answered from its own state"
        );
        assert_eq!(
            session.prepare_static_delivery(WorldStaticChange::Barriers, &snapshot(5, 1, &[3, 0])),
            Some(StaticDelivery::Barriers {
                from_revision: 4,
                previous: [3, 1].into(),
            })
        );
        // A full change at 6 this session missed: the base is past its full
        // revision 2.
        assert_eq!(
            session.prepare_static_delivery(WorldStaticChange::Barriers, &snapshot(7, 6, &[0, 0])),
            Some(StaticDelivery::Full)
        );
        assert_eq!(
            session.prepare_static_delivery(WorldStaticChange::Barriers, &snapshot(8, 6, &[0, 1])),
            Some(StaticDelivery::Barriers {
                from_revision: 7,
                previous: [0, 0].into(),
            })
        );
        assert_eq!(
            session.prepare_static_delivery(WorldStaticChange::Full, &snapshot(8, 6, &[0, 1])),
            Some(StaticDelivery::Full),
            "a full notice (the primed one) is always a full world_static"
        );
    }

    #[test]
    fn delivery_cursor_coalesces_old_projection_revisions() {
        let mut session = TransportSession::default();
        session
            .apply_client_message(ClientMessage::SubscribeView {
                request_id: 9,
                x: 0,
                y: 0,
                width: 5,
                height: 5,
                canvas_width: 50,
                canvas_height: 50,
                zoom_tier: ZoomTier::Inspect,
            })
            .expect("subscribe should succeed");

        let first = session
            .prepare_frame_delivery(ProjectionNotice {
                projection_revision: 12,
                dirty_rect: None,
                world_static_change: WorldStaticChange::Unchanged,
            })
            .expect("first projection should be deliverable");
        assert_eq!(first.request_id, 9);
        assert_eq!(first.projection_revision, 12);
        assert!(
            session
                .prepare_frame_delivery(ProjectionNotice {
                    projection_revision: 12,
                    dirty_rect: None,
                    world_static_change: WorldStaticChange::Unchanged,
                })
                .is_none(),
            "same revision must not be redelivered"
        );
        assert!(
            session
                .prepare_frame_delivery(ProjectionNotice {
                    projection_revision: 11,
                    dirty_rect: None,
                    world_static_change: WorldStaticChange::Unchanged,
                })
                .is_none(),
            "older revisions must be dropped"
        );

        let next = session
            .prepare_frame_delivery(ProjectionNotice {
                projection_revision: 13,
                dirty_rect: None,
                world_static_change: WorldStaticChange::Unchanged,
            })
            .expect("newer revision should be delivered");
        assert_eq!(next.request_id, 9);
        assert_eq!(next.projection_revision, 13);
    }

    #[test]
    fn dirty_rect_metadata_does_not_change_cursor_behavior() {
        let mut session = TransportSession::default();
        session
            .apply_client_message(ClientMessage::SubscribeView {
                request_id: 7,
                x: 50,
                y: 50,
                width: 10,
                height: 10,
                canvas_width: 100,
                canvas_height: 100,
                zoom_tier: ZoomTier::Detail,
            })
            .expect("subscribe should succeed");

        let delivery = session
            .prepare_frame_delivery(ProjectionNotice {
                projection_revision: 1,
                dirty_rect: None,
                world_static_change: WorldStaticChange::Unchanged,
            })
            .expect("initial delivery should succeed");
        assert_eq!(delivery.request_id, 7);

        assert!(
            session
                .prepare_frame_delivery(ProjectionNotice {
                    projection_revision: 1,
                    dirty_rect: Some(crate::query::cache::DirtyRect {
                        x: 0,
                        y: 0,
                        width: 5,
                        height: 5,
                    }),
                    world_static_change: WorldStaticChange::Unchanged,
                })
                .is_none(),
            "older revisions must still be coalesced even when dirty rect metadata is present"
        );
    }
}
