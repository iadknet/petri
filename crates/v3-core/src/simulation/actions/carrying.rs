//! The `PickUp` and `Place` actions (T28.F01, T28.F02): caching, seed
//! dispersal, digging and building. A creature picks one bite of food, or a
//! barrier, off a neighbour cell into a carry slot and sets it down on
//! another; each act is one transaction booking its handling effort in the
//! energy ledger and the material it moved in the material ledger.

use super::ActionInputs;
use crate::config::OrdinaryFoodTypeId;
use crate::contracts::{
    ActionOutcome, ActionResult, ActionType, CreatureId, Direction, Material, Position,
};
use crate::creature::carry::Carried;
use crate::kernel::WorldState;
use crate::ledger::{BarrierFlow, DeathCause, MaterialFlow, MaterialFlows};

/// The on-world neighbour cell of `actor` in `dir`. Occupancy is not read: a
/// cell under a creature can be picked from and placed on.
fn carry_target(inputs: &ActionInputs<'_>, actor: CreatureId, dir: Direction) -> Option<Position> {
    inputs
        .world
        .resolve_neighbor(inputs.creatures[actor].position, dir)
}

/// The one creature-side barrier raise (T28.F02): refuse a cell the world's
/// free-cell predicate rejects (a barrier or an occupant); otherwise raise
/// the barrier and book each food type it cleared as buried. The cell keeps
/// its fertility, grazing and depletion state. Returns whether it raised.
pub(crate) fn raise_barrier(
    world: &mut WorldState,
    material: &mut MaterialFlows,
    pos: Position,
) -> bool {
    if !world.is_valid_target_cell(pos) {
        return false;
    }
    let placed = world.place_barrier(pos);
    debug_assert!(placed.evicted.is_none(), "the cell was checked free");
    for (type_idx, amount) in placed.food_cleared {
        material.book(MaterialFlow::FoodBuried, type_idx, amount);
    }
    true
}

/// Debit the handling effort of a carry act of `kind` (base
/// `energy.costs.handling_cost`, floored at `NoOp`'s) and book it to the
/// kind's charge.
fn pay_handling(
    inputs: &mut ActionInputs<'_>,
    id: CreatureId,
    kind: ActionType,
    cause: DeathCause,
) -> f64 {
    let effort = super::pay_effort(
        &mut inputs.creatures[id],
        &inputs.config.energy,
        inputs.config.energy.costs.handling_cost,
        cause,
    );
    inputs.flows.action_charges[kind] += effort;
    effort
}

/// The densest food type on `cell`: the highest density, ties to the lowest
/// index; `None` when no type is above zero.
fn densest_type(world: &WorldState, cell: Position) -> Option<OrdinaryFoodTypeId> {
    let mut densest = None;
    let mut best = 0.0;
    for type_idx in world.food().food_types().iter().map(|entry| entry.id) {
        let density = world.food_at_type(cell, type_idx);
        if density > best {
            best = density;
            densest = Some(type_idx);
        }
    }
    densest
}

/// A successful carry act that moved one barrier unit.
fn moved_barrier(effort: f64) -> (ActionResult, Option<Material>) {
    (
        ActionResult::new(ActionOutcome::Success, effort).with_amount(1.0),
        Some(Material::Barrier),
    )
}

/// Apply a PickUp action: take what the neighbour cell in `dir` holds into
/// carry slot `slot`, a barrier or else one bite of food.
///
/// The handling effort is paid first, whatever the outcome. Then, in order:
/// an occupied slot is `SlotOccupied`; an off-world target is `Blocked`; a
/// barrier target is dug out into the slot and booked as dug, `Success`
/// with amount 1 (a barrier cell holds no food and no creature, so nothing
/// else moves); a cell with no food above zero is `NoFood`; else the
/// densest type's whole bite is eaten off the cell (grazing bites as for an
/// eat), stored in the slot and booked as picked up, `Success` with the
/// amount and its type.
pub(crate) fn apply_pick_up(
    inputs: &mut ActionInputs<'_>,
    id: CreatureId,
    dir: Direction,
    slot: u8,
) -> (ActionResult, Option<Material>) {
    let effort = pay_handling(inputs, id, ActionType::PickUp, DeathCause::ActionPickUp);
    let rejected = |outcome| (ActionResult::new(outcome, effort), None);
    let slot = usize::from(slot);
    if inputs.creatures[id].carried.get(slot).is_some() {
        return rejected(ActionOutcome::SlotOccupied);
    }
    let Some(target) = carry_target(inputs, id, dir) else {
        return rejected(ActionOutcome::Blocked);
    };
    if inputs.world.remove_barrier(target) {
        let stored = inputs.creatures[id].carried.store(slot, Carried::Barrier);
        debug_assert!(stored.is_ok(), "the slot was checked empty");
        inputs.material.book_barrier(BarrierFlow::Dug);
        return moved_barrier(effort);
    }
    let Some(type_idx) = densest_type(inputs.world, target) else {
        return rejected(ActionOutcome::NoFood);
    };
    let amount = inputs.world.consume_food_type(target, type_idx, 0.0);
    let stored = inputs.creatures[id]
        .carried
        .store(slot, Carried::Food { type_idx, amount });
    debug_assert!(stored.is_ok(), "the slot was checked empty");
    inputs
        .material
        .book(MaterialFlow::FoodPickedUp, type_idx, amount);
    (
        ActionResult::new(ActionOutcome::Success, effort).with_amount(amount),
        Some(Material::Food(type_idx)),
    )
}

/// Apply a Place action: set carry slot `slot`'s item down on the neighbour
/// cell in `dir`.
///
/// The handling effort is paid first, whatever the outcome. Then, in order:
/// an empty slot is `SlotEmpty`; an off-world target is `Blocked`. A barrier
/// slot is raised by [`raise_barrier`]: a refused target (a barrier or an
/// occupied cell) is `Blocked` with the slot unchanged; a raised one empties
/// the slot and is booked as built, `Success` with amount 1. A food slot on
/// a barrier target is `Blocked`; else the food is added up to
/// `max_density`. A cell already at the bound, or an addition `f32`
/// rounding absorbs, is `NoRoom` with the slot unchanged; otherwise the
/// slot keeps the remainder when positive and empties otherwise, and the
/// moved amount is booked as placed, `Success` with it and its type.
/// Placement changes neither grazing nor fertility.
pub(crate) fn apply_place(
    inputs: &mut ActionInputs<'_>,
    id: CreatureId,
    dir: Direction,
    slot: u8,
) -> (ActionResult, Option<Material>) {
    let effort = pay_handling(inputs, id, ActionType::Place, DeathCause::ActionPlace);
    let rejected = |outcome| (ActionResult::new(outcome, effort), None);
    let slot = usize::from(slot);
    let Some(item) = inputs.creatures[id].carried.get(slot) else {
        return rejected(ActionOutcome::SlotEmpty);
    };
    let Some(target) = carry_target(inputs, id, dir) else {
        return rejected(ActionOutcome::Blocked);
    };
    let (type_idx, amount) = match item {
        Carried::Barrier => {
            if !raise_barrier(inputs.world, inputs.material, target) {
                return rejected(ActionOutcome::Blocked);
            }
            inputs.creatures[id].carried.take(slot);
            inputs.material.book_barrier(BarrierFlow::Built);
            return moved_barrier(effort);
        }
        Carried::Food { type_idx, amount } => (type_idx, amount),
    };
    if inputs.world.is_barrier(target) {
        return rejected(ActionOutcome::Blocked);
    }
    let moved = inputs.world.add_food(target, type_idx, amount);
    if moved <= 0.0 {
        return rejected(ActionOutcome::NoRoom);
    }
    let carried = &mut inputs.creatures[id].carried;
    carried.take(slot);
    let remainder = amount - moved;
    if remainder > 0.0 {
        let kept = carried.store(
            slot,
            Carried::Food {
                type_idx,
                amount: remainder,
            },
        );
        debug_assert!(kept.is_ok(), "the slot was just emptied");
    }
    inputs
        .material
        .book(MaterialFlow::FoodPlaced, type_idx, moved);
    (
        ActionResult::new(ActionOutcome::Success, effort).with_amount(moved),
        Some(Material::Food(type_idx)),
    )
}
