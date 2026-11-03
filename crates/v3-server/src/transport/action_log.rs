//! The server-owned action-log entry (T30.F01 invariant 8): the fields and
//! variant names of the core entry, whose outcome and amount the commit step
//! derives from the applied action result (T30.F06).

use serde::Serialize;
use v3_core::contracts::{
    ActionOutcome as CoreOutcome, ActionType as CoreActionType, Material as CoreMaterial,
    OrdinaryFoodTypeId,
};
use v3_core::creature::action_log::ActionLogEntry as CoreEntry;

/// An action's kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum ActionType {
    NoOp,
    Eat,
    Move,
    Reproduce,
    StealEnergy,
    GiveEnergy,
    PickUp,
    Place,
}

impl From<CoreActionType> for ActionType {
    fn from(action: CoreActionType) -> Self {
        match action {
            CoreActionType::NoOp => Self::NoOp,
            CoreActionType::Eat => Self::Eat,
            CoreActionType::Move => Self::Move,
            CoreActionType::Reproduce => Self::Reproduce,
            CoreActionType::StealEnergy => Self::StealEnergy,
            CoreActionType::GiveEnergy => Self::GiveEnergy,
            CoreActionType::PickUp => Self::PickUp,
            CoreActionType::Place => Self::Place,
        }
    }
}

/// How an action ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum ActionOutcome {
    Success,
    NoFood,
    Blocked,
    InvalidTarget,
    EnergyConstraints,
    PopulationCap,
    TransferredAndKilled,
    NoVictim,
    AgeConstraints,
    NoRecipient,
    NothingToTake,
    NothingToGive,
    LitterTooSmall,
    SlotOccupied,
    SlotEmpty,
    NoRoom,
}

impl From<CoreOutcome> for ActionOutcome {
    fn from(outcome: CoreOutcome) -> Self {
        match outcome {
            CoreOutcome::Success => Self::Success,
            CoreOutcome::NoFood => Self::NoFood,
            CoreOutcome::Blocked => Self::Blocked,
            CoreOutcome::InvalidTarget => Self::InvalidTarget,
            CoreOutcome::EnergyConstraints => Self::EnergyConstraints,
            CoreOutcome::PopulationCap => Self::PopulationCap,
            CoreOutcome::TransferredAndKilled => Self::TransferredAndKilled,
            CoreOutcome::NoVictim => Self::NoVictim,
            CoreOutcome::AgeConstraints => Self::AgeConstraints,
            CoreOutcome::NoRecipient => Self::NoRecipient,
            CoreOutcome::NothingToTake => Self::NothingToTake,
            CoreOutcome::NothingToGive => Self::NothingToGive,
            CoreOutcome::LitterTooSmall => Self::LitterTooSmall,
            CoreOutcome::SlotOccupied => Self::SlotOccupied,
            CoreOutcome::SlotEmpty => Self::SlotEmpty,
            CoreOutcome::NoRoom => Self::NoRoom,
        }
    }
}

/// The material an action moved (T28.F02).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MaterialWire {
    Food { food_type: OrdinaryFoodTypeId },
    Barrier,
}

impl From<CoreMaterial> for MaterialWire {
    fn from(material: CoreMaterial) -> Self {
        match material {
            CoreMaterial::Food(food_type) => Self::Food { food_type },
            CoreMaterial::Barrier => Self::Barrier,
        }
    }
}

/// One action-log record.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ActionLogEntry {
    pub tick: u64,
    pub action_type: ActionType,
    pub outcome: ActionOutcome,
    /// Direction index `0..8`, or `NO_DIRECTION` when the action has none.
    pub direction: u8,
    pub energy_before: f32,
    pub energy_after: f32,
    /// Food eaten, energy taken or given, or the transfer fraction of a
    /// reproduction, or the food a pick-up took or a place set down; 0 for a
    /// move or a no-op.
    pub amount: f32,
    /// The food type an Eat selected, or the material a successful pick-up
    /// or place moved; `null` otherwise.
    pub material: Option<MaterialWire>,
    pub priority_bid: f32,
}

impl From<&CoreEntry> for ActionLogEntry {
    fn from(entry: &CoreEntry) -> Self {
        Self {
            tick: entry.tick,
            action_type: entry.action_type.into(),
            outcome: entry.outcome.into(),
            direction: entry.direction,
            energy_before: entry.energy_before,
            energy_after: entry.energy_after,
            amount: entry.amount,
            material: entry.material.map(MaterialWire::from),
            priority_bid: entry.priority_bid,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every core variant has a wire variant of the same JSON name, and the
    /// wire enums have no other variant.
    #[test]
    fn action_type_and_outcome_are_pinned_to_the_core_enums() {
        for action in CoreActionType::ALL {
            assert_eq!(
                serde_json::to_value(action).unwrap(),
                serde_json::to_value(ActionType::from(action)).unwrap()
            );
        }
        assert_eq!(
            <ActionType as ts_rs::TS>::decl(&ts_rs::Config::new())
                .matches('"')
                .count()
                / 2,
            CoreActionType::ALL.len()
        );
        for outcome in CoreOutcome::ALL {
            assert_eq!(
                outcome.as_key(),
                serde_json::to_value(ActionOutcome::from(outcome)).unwrap()
            );
        }
        assert_eq!(
            <ActionOutcome as ts_rs::TS>::decl(&ts_rs::Config::new())
                .matches('"')
                .count()
                / 2,
            CoreOutcome::ALL.len()
        );
    }

    /// The applied material serializes as a tagged food type, a tagged
    /// barrier, or `null`.
    #[test]
    fn material_serializes_tagged_or_null() {
        let wire = |material: Option<CoreMaterial>| {
            serde_json::to_value(material.map(MaterialWire::from)).unwrap()
        };
        assert_eq!(
            wire(Some(CoreMaterial::Food(OrdinaryFoodTypeId::new(2)))),
            serde_json::json!({ "kind": "food", "food_type": 2 })
        );
        assert_eq!(
            wire(Some(CoreMaterial::Barrier)),
            serde_json::json!({ "kind": "barrier" })
        );
        assert_eq!(wire(None), serde_json::Value::Null);
    }
}
