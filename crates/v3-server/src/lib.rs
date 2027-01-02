//! v3-server: HTTP/WS transport over v3-core.

mod app_state;
pub mod error;
mod http;
pub mod query;
pub mod state;
#[cfg(feature = "telemetry")]
pub mod telemetry;
pub mod transport;
pub mod types;
#[cfg(test)]
mod wire_types;
pub mod ws;

use axum::routing::{get, patch, post};
use tower_http::compression::CompressionLayer;

pub fn router(state: state::AppState) -> axum::Router {
    axum::Router::new()
        .route("/v3/simulation/startup", post(http::lifecycle::startup))
        .route("/v3/simulation/start", post(http::lifecycle::start))
        .route("/v3/simulation/pause", post(http::lifecycle::pause_sim))
        .route("/v3/simulation/step", post(http::lifecycle::step))
        .route("/v3/simulation/status", get(http::status::get_status))
        .route("/v3/simulation/snapshot", get(http::snapshot::get_snapshot))
        .route("/v3/simulation/config", get(http::status::get_config))
        .route("/v3/simulation/config", patch(http::status::patch_config))
        .route("/v3/simulation/defaults", get(http::defaults::get_defaults))
        .route("/v3/simulation/paint", post(http::paint::paint))
        .route(
            "/v3/simulation/pattern/preview",
            post(http::pattern::preview),
        )
        .route("/v3/simulation/pattern/apply", post(http::pattern::apply))
        .route(
            "/v3/simulation/creature/{id}",
            get(http::creature::get_creature),
        )
        .route(
            "/v3/simulation/creature/{id}/sample",
            post(http::creature::start_sample),
        )
        .route(
            "/v3/simulation/creature/{id}/sample",
            get(http::creature::get_sample),
        )
        .route("/v3/ws", get(ws::ws_handler))
        .layer(CompressionLayer::new())
        .with_state(state)
}
