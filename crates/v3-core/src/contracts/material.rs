//! What a carry act or an eat moved (T28.F02): food of one type, or a
//! barrier.

use super::OrdinaryFoodTypeId;

/// The material an applied action moved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum Material {
    /// Food of the named type.
    Food(OrdinaryFoodTypeId),
    /// One barrier unit.
    Barrier,
}
