//! `GET /v3/simulation/defaults`: the defaults the config panel resets to and
//! the founder counts its help text names, each read from its owner.

use axum::extract::State;
use axum::Json;
use v3_core::config::{FertilityBlend, FertilityLayer, FoodTypeConfig, SimulationConfig};
use v3_core::creature::founder::v3alpha1_founder_genome;
use v3_core::genome::body::BodyGenome;

use crate::state::AppState;

/// The canonical founder's genome units, as the genome counts them.
#[derive(Debug, serde::Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub(crate) struct FounderUnits {
    /// The brain chromosome's units (`CreatureGenome::brain_units`).
    brain_units: u32,
    /// The body chromosome's units (`BodyGenome::UNITS`).
    body_units: u32,
    /// Brain plus body (`CreatureGenome::genome_size`); core pins it to the
    /// founder anchor `FOUNDER_GENOME_SIZE_UNITS`.
    genome_size: u32,
}

/// The response of `GET /v3/simulation/defaults`. Fixed for the server's
/// lifetime; the server selects these values and computes none of them.
#[derive(Debug, serde::Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub(crate) struct DefaultsResponse {
    /// The config a startup request is resolved over: the server's
    /// startup baseline, normalized.
    config: SimulationConfig,
    /// A new food type's values (`FoodTypeConfig::default()`).
    food_type: FoodTypeConfig,
    /// A new fertility layer's values (`FertilityLayer::default()`).
    fertility_layer: FertilityLayer,
    /// The blend of a layer that omits one (`FertilityBlend::default()`).
    fertility_blend: FertilityBlend,
    /// The canonical founder's unit counts.
    founder: FounderUnits,
}

/// Reads no simulation state, so it takes no simulation lock.
pub async fn get_defaults(State(app): State<AppState>) -> Json<DefaultsResponse> {
    let founder = v3alpha1_founder_genome();
    Json(DefaultsResponse {
        config: app.startup_defaults.as_ref().clone(),
        food_type: FoodTypeConfig::default(),
        fertility_layer: FertilityLayer::default(),
        fertility_blend: FertilityBlend::default(),
        founder: FounderUnits {
            brain_units: founder.brain_units(),
            body_units: BodyGenome::UNITS,
            genome_size: founder.genome_size(),
        },
    })
}
