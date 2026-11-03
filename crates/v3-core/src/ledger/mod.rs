//! Bounded observations of applied energy and material arithmetic. These
//! never drive execution.

use crate::contracts::{ActionType, OrdinaryFoodTypeId, ACTION_TYPE_COUNT};

/// A fieldless enum generated from one table of `Variant => "key"` rows: the
/// enum, `ALL` and `as_key` all come from the same list, so a new row is one
/// line and `ALL` cannot omit a variant.
macro_rules! keyed_enum {
    (
        $(#[$meta:meta])*
        pub enum $name:ident {
            $($(#[$doc:meta])* $variant:ident => $key:literal,)+
        }
    ) => {
        $(#[$meta])*
        pub enum $name {
            $($(#[$doc])* $variant,)+
        }

        impl $name {
            /// Every variant in declaration order, so `ALL[v as usize] == v`.
            pub const ALL: [Self; [$(Self::$variant),+].len()] = [$(Self::$variant),+];

            /// Stable report key.
            #[must_use]
            pub const fn as_key(self) -> &'static str {
                match self {
                    $(Self::$variant => $key,)+
                }
            }
        }
    };
}

keyed_enum! {
    /// The sink that first exhausted a creature since its last positive recovery.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum DeathCause {
        LifecycleDecay => "lifecycle_decay",
        GenomeCarrying => "genome_carrying",
        /// The Phase 0 capacity upkeep of a body above the reference (T26.F02).
        CapacityUpkeep => "capacity_upkeep",
        VmCompute => "vm_compute",
        GraphCompute => "graph_compute",
        MeshRamp => "mesh_ramp",
        PriorityBid => "priority_bid",
        ActionNoop => "action_noop",
        ActionEat => "action_eat",
        ActionMove => "action_move",
        ActionReproduce => "action_reproduce",
        ActionStealEnergy => "action_steal_energy",
        ActionGiveEnergy => "action_give_energy",
        /// The handling effort of a pick-up (T28.F01).
        ActionPickUp => "action_pick_up",
        /// The handling effort of a place (T28.F01).
        ActionPlace => "action_place",
        ParentalTransfer => "parental_transfer",
        Predation => "predation",
        /// A giver exhausted by its own gift (T27.F03).
        Gift => "gift",
        ExternalRemoval => "external_removal",
        Unattributed => "unattributed",
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MortalityTotals {
    pub deaths_total: u64,
    pub by_cause: [u64; DeathCause::ALL.len()],
}

impl MortalityTotals {
    pub fn record(&mut self, cause: DeathCause) {
        self.deaths_total += 1;
        self.by_cause[cause as usize] += 1;
    }

    #[must_use]
    pub fn count(&self, cause: DeathCause) -> u64 {
        self.by_cause[cause as usize]
    }
}

/// Observe a crossing or a credit that restores positive energy. A zero floor
/// is not recovery, and later costs cannot replace the first exhausting sink.
pub(crate) fn observe_energy_change(
    pending: &mut Option<DeathCause>,
    before: f64,
    after: f64,
    sink: DeathCause,
) {
    if after > 0.0 && after > before {
        *pending = None;
    } else if before > 0.0 && after <= 0.0 && pending.is_none() {
        *pending = Some(sink);
    }
}

#[inline]
pub(crate) fn applied_debit(before: f32, after: f32) -> f64 {
    f64::from(before) - f64::from(after)
}

/// Allocate the actual combined Phase 0 debit by the decay-first convention.
pub(crate) fn decay_partition(before: f32, after: f32, decay: f32) -> (f64, f64) {
    let total = applied_debit(before, after).max(0.0);
    let base = applied_debit(before, before - decay).max(0.0).min(total);
    (base, total - base)
}

/// Dispatch-local observations, accumulated in mesh visit and backend debit order.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CognitionEnergyObservation {
    pub vm_compute: f64,
    pub graph_compute: f64,
    /// Per-tick hop ramp charged in the mesh loop before each dispatch (T19.F01).
    pub mesh_ramp: f64,
    pub priority_bid: f64,
    pub pending_cause: Option<DeathCause>,
}

/// Energy charged per action type, indexed by [`ActionType`] (T16.F02,
/// T27.F03).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ActionCharges([f64; ACTION_TYPE_COUNT as usize]);

/// The share of [`ActionCharges`] paid by attempts that failed (T16.F02): a
/// blocked move, an eat that found no food, a rejected reproduce and a steal
/// with no victim. A subset, not a sink (`failed_action_effort[k] <=
/// action_charges[k]`); `NoOp` cannot fail, so its slot stays 0.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FailedActionEffort([f64; ACTION_TYPE_COUNT as usize]);

macro_rules! action_type_indexed {
    ($ledger:ty) => {
        impl std::ops::Index<ActionType> for $ledger {
            type Output = f64;
            fn index(&self, action: ActionType) -> &f64 {
                &self.0[action.index()]
            }
        }

        impl std::ops::IndexMut<ActionType> for $ledger {
            fn index_mut(&mut self, action: ActionType) -> &mut f64 {
                &mut self.0[action.index()]
            }
        }
    };
}
action_type_indexed!(ActionCharges);
action_type_indexed!(FailedActionEffort);

impl ActionCharges {
    /// The sum over every action type, in [`ActionType::ALL`] order.
    #[must_use]
    pub fn total(&self) -> f64 {
        ActionType::ALL.iter().map(|&action| self[action]).sum()
    }
}

/// Cumulative signed f64 changes of the stored f32 energy at each applied site.
/// Food slots are dense in configured type order; initial founder stock is excluded.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EnergyFlows {
    pub food_intake_by_type: Vec<f64>,
    pub action_charges: ActionCharges,
    pub failed_action_effort: FailedActionEffort,
    pub vm_compute: f64,
    pub priority_bid: f64,
    pub graph_compute: f64,
    pub mesh_ramp: f64,
    pub lifecycle_decay: f64,
    pub genome_carrying: f64,
    /// The signed Phase 0 capacity upkeep (T26.F02): the applied charge less
    /// its decay and carrying shares, negative for a body below the
    /// reference; the zero floor's shortfall lands here.
    pub capacity_upkeep: f64,
    pub genome_size_creature_ticks: u64,
    pub parental_transfer_debit: f64,
    pub offspring_energy_credit: f64,
    /// The share of a delivered litter above the child's capacity, removed by
    /// the birth cap step (T26.F02); `offspring_energy_credit` books the rest.
    pub offspring_capacity_overflow: f64,
    pub predation_victim_debit: f64,
    pub predation_attacker_credit: f64,
    pub predation_kill_bonus_credit: f64,
    /// A giver's applied debit for its gifts (T27.F03).
    pub gift_debit: f64,
    /// A recipient's applied credit for gifts, before its cap.
    pub gift_credit: f64,
    pub maximum_energy_clamp_loss: f64,
    pub zero_floor_credit: f64,
    pub external_removal_loss: f64,
    /// Litter energy of every conceived birth that never became a child
    /// (T03.F12): the parent died during gestation, or delivery found no
    /// valid cell or the population at its cap.
    pub gestation_lost: f64,
}

/// The share of a dispatch-floor `overshoot` that an action's own `charged`
/// effort put below zero: at most the overshoot, at most the charge, never
/// negative. The rest of the overshoot is a deficit the action inherited.
#[must_use]
pub(crate) fn overdrawn_share(overshoot: f64, charged: f64) -> f64 {
    overshoot.min(charged).max(0.0)
}

impl EnergyFlows {
    /// Net the action's overdraft out of its charge, given the charge and
    /// failed-effort totals from before the action and the dispatch floor's
    /// `overshoot`, so a charge records only energy the creature had or
    /// gained. Returns the inherited remainder, a floor credit.
    pub(crate) fn net_action_overdraft(
        &mut self,
        before: (ActionCharges, FailedActionEffort),
        overshoot: f64,
    ) -> f64 {
        let (charges, failed) = before;
        let mut remainder = overshoot;
        for action in ActionType::ALL {
            let charge = &mut self.action_charges[action];
            let share = overdrawn_share(remainder, *charge - charges[action]);
            *charge -= share;
            // A failed attempt's effort is also its failed effort; keep the
            // subset `failed_action_effort[k] <= action_charges[k]`.
            let failed_now = &mut self.failed_action_effort[action];
            if *failed_now > failed[action] {
                *failed_now -= share;
            }
            remainder -= share;
        }
        remainder
    }

    pub(crate) fn record_cognition(&mut self, observation: CognitionEnergyObservation) {
        self.vm_compute += observation.vm_compute;
        self.priority_bid += observation.priority_bid;
        self.graph_compute += observation.graph_compute;
        self.mesh_ramp += observation.mesh_ramp;
    }
}

keyed_enum! {
    /// One row of the material ledger (T28.F01): a stock transfer or sink of
    /// carried food, in density units. `ALL` is report order.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum MaterialFlow {
        /// Food a pick-up took off a cell into a slot.
        FoodPickedUp => "food_picked_up",
        /// Food a placement set down from a slot onto a cell.
        FoodPlaced => "food_placed",
        /// Carried food a death dropped onto the creature's cell.
        FoodDeathDropped => "food_death_dropped",
        /// Carried food a death could not drop: the cell was full or a barrier.
        FoodDeathDropOverflow => "food_death_drop_overflow",
        /// Carried food an administrative removal discarded.
        FoodRemovalDiscarded => "food_removal_discarded",
        /// Carried food of a type a catalog reconfiguration retired.
        FoodReconfigureDiscarded => "food_reconfigure_discarded",
        /// Ground food a creature-raised barrier cleared off its cell
        /// (T28.F02): a sink of ground food, outside the carried-food
        /// identity.
        FoodBuried => "food_buried",
    }
}

keyed_enum! {
    /// One row of the barrier ledger (T28.F02): a count of barrier units a
    /// creature moved or a death settled. `ALL` is report order.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum BarrierFlow {
        /// A barrier a pick-up dug out of the ground into a slot.
        Dug => "barrier_dug",
        /// A carried barrier a placement raised on a free cell.
        Built => "barrier_built",
        /// A carried barrier a death raised on its slot's neighbour cell.
        DeathDropped => "barrier_death_dropped",
        /// A carried barrier a death could not raise: the neighbour cell was
        /// off-world, a barrier or occupied.
        DeathDropDestroyed => "barrier_death_drop_destroyed",
        /// A carried barrier an administrative removal discarded.
        RemovalDiscarded => "barrier_removal_discarded",
    }
}

/// The material ledger (T28.F01, T28.F02): cumulative carried-food transfers
/// and sinks per food type index, in density units, and barrier unit counts
/// per [`BarrierFlow`]. Each food vector grows to the highest type index
/// booked or configured and never shrinks, so a retired type keeps its rows.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MaterialFlows {
    food: [Vec<f64>; MaterialFlow::ALL.len()],
    barriers: [u64; BarrierFlow::ALL.len()],
}

impl MaterialFlows {
    /// The per-type values of `row`.
    #[must_use]
    pub fn row(&self, row: MaterialFlow) -> &[f64] {
        &self.food[row as usize]
    }

    fn row_mut(&mut self, row: MaterialFlow) -> &mut Vec<f64> {
        &mut self.food[row as usize]
    }

    /// Add `amount` to `row` at `type_idx`, growing the row to `type_idx + 1`
    /// on demand.
    pub fn book(&mut self, row: MaterialFlow, type_idx: OrdinaryFoodTypeId, amount: f32) {
        let index = usize::from(type_idx.get());
        let values = self.row_mut(row);
        if values.len() <= index {
            values.resize(index + 1, 0.0);
        }
        values[index] += f64::from(amount);
    }

    /// Count one barrier unit in `flow`.
    pub fn book_barrier(&mut self, flow: BarrierFlow) {
        self.barriers[flow as usize] += 1;
    }

    /// The barrier units counted in `flow`.
    #[must_use]
    pub fn barriers(&self, flow: BarrierFlow) -> u64 {
        self.barriers[flow as usize]
    }

    /// Grow every row to at least `type_count` entries; never shrinks.
    pub fn grow_to(&mut self, type_count: usize) {
        for values in &mut self.food {
            if values.len() < type_count {
                values.resize(type_count, 0.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn material_rows_grow_to_the_type_count_and_never_shrink() {
        let mut flows = MaterialFlows::default();
        flows.book(MaterialFlow::FoodPlaced, OrdinaryFoodTypeId::new(2), 0.5);
        flows.grow_to(1);
        assert_eq!(flows.row(MaterialFlow::FoodPlaced), [0.0, 0.0, 0.5]);
        assert_eq!(flows.row(MaterialFlow::FoodPickedUp), [0.0]);
        flows.grow_to(4);
        for row in MaterialFlow::ALL {
            assert_eq!(flows.row(row).len(), 4, "{row:?}");
        }
    }

    proptest! {
        /// Booking is grow-only and additive: every row's length is the
        /// highest index booked into it plus one, and its sum is the total
        /// booked into it.
        #[test]
        fn material_booking_is_grow_only_and_sums_the_booked_amounts(
            bookings in prop::collection::vec((0usize..MaterialFlow::ALL.len(), 0u16..8, 0.0_f32..10.0), 0..64),
        ) {
            let mut flows = MaterialFlows::default();
            let mut totals = [0.0_f64; MaterialFlow::ALL.len()];
            let mut lengths = [0_usize; MaterialFlow::ALL.len()];
            for &(row, type_raw, amount) in &bookings {
                let before = flows.row(MaterialFlow::ALL[row]).len();
                flows.book(MaterialFlow::ALL[row], OrdinaryFoodTypeId::new(type_raw), amount);
                prop_assert!(flows.row(MaterialFlow::ALL[row]).len() >= before);
                totals[row] += f64::from(amount);
                lengths[row] = lengths[row].max(usize::from(type_raw) + 1);
            }
            for (row, flow) in MaterialFlow::ALL.into_iter().enumerate() {
                prop_assert_eq!(flows.row(flow).len(), lengths[row]);
                let sum: f64 = flows.row(flow).iter().sum();
                prop_assert!((sum - totals[row]).abs() <= 1e-9 * (1.0 + totals[row]));
            }
        }
    }

    proptest! {
        #[test]
        fn every_cause_sits_at_its_discriminant_with_a_unique_key(index in 0usize..DeathCause::ALL.len()) {
            // `MortalityTotals` indexes by discriminant and reports by key.
            let cause = DeathCause::ALL[index];
            prop_assert_eq!(cause as usize, index);
            let key = cause.as_key();
            prop_assert!(!key.is_empty() && key.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'));
            prop_assert_eq!(DeathCause::ALL.iter().filter(|other| other.as_key() == key).count(), 1);
        }

        #[test]
        fn every_material_flow_sits_at_its_discriminant_with_a_unique_key(index in 0usize..MaterialFlow::ALL.len()) {
            // `MaterialFlows` indexes by discriminant and reports by key.
            let flow = MaterialFlow::ALL[index];
            prop_assert_eq!(flow as usize, index);
            let key = flow.as_key();
            prop_assert!(!key.is_empty() && key.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'));
            prop_assert_eq!(MaterialFlow::ALL.iter().filter(|other| other.as_key() == key).count(), 1);
        }

        #[test]
        fn every_barrier_flow_sits_at_its_discriminant_with_a_unique_key(index in 0usize..BarrierFlow::ALL.len()) {
            // `MaterialFlows::barriers` indexes by discriminant and reports by key.
            let flow = BarrierFlow::ALL[index];
            prop_assert_eq!(flow as usize, index);
            let key = flow.as_key();
            prop_assert!(key.starts_with("barrier_") && key.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'));
            prop_assert_eq!(BarrierFlow::ALL.iter().filter(|other| other.as_key() == key).count(), 1);
        }

        /// Barrier booking counts each flow apart: every flow's count is the
        /// number of bookings into it.
        #[test]
        fn barrier_booking_counts_each_flow(bookings in prop::collection::vec(0usize..BarrierFlow::ALL.len(), 0..64)) {
            let mut flows = MaterialFlows::default();
            for &flow in &bookings {
                flows.book_barrier(BarrierFlow::ALL[flow]);
            }
            for (index, flow) in BarrierFlow::ALL.into_iter().enumerate() {
                prop_assert_eq!(flows.barriers(flow), bookings.iter().filter(|&&b| b == index).count() as u64);
            }
        }

        #[test]
        fn unchanged_energy_preserves_pending_attribution(
            positive in 0.001f64..1.0e6,
            cause in 0usize..DeathCause::ALL.len(),
        ) {
            for energy in [-positive, 0.0, positive] {
                for initial in [None, Some(DeathCause::ALL[cause])] {
                    let mut pending = initial;
                    observe_energy_change(&mut pending, energy, energy, DeathCause::VmCompute);
                    prop_assert_eq!(pending, initial);
                }
            }
        }

        #[test]
        fn mortality_counts_partition_every_removal(causes in prop::collection::vec(0usize..DeathCause::ALL.len(), 0..200)) {
            let mut totals = MortalityTotals::default();
            for &index in &causes {
                totals.record(DeathCause::ALL[index]);
            }
            prop_assert_eq!(totals.deaths_total, causes.len() as u64);
            prop_assert_eq!(totals.by_cause.iter().sum::<u64>(), totals.deaths_total);
            for (index, &count) in totals.by_cause.iter().enumerate() {
                prop_assert_eq!(count, causes.iter().filter(|&&c| c == index).count() as u64);
            }
        }

        #[test]
        fn overdrawn_share_is_bounded_by_overshoot_and_charge(
            overshoot in -1.0e9f64..1.0e9,
            charged in -1.0e9f64..1.0e9,
        ) {
            let share = overdrawn_share(overshoot, charged);
            prop_assert!(share >= 0.0);
            prop_assert!(share <= overshoot.max(0.0));
            prop_assert!(share <= charged.max(0.0));
        }

        #[test]
        fn netting_an_overdraft_conserves_it_and_keeps_failed_within_charge(
            row in 0usize..ActionType::ALL.len(),
            failed_attempt in any::<bool>(),
            charged in 0.0f64..1.0e8,
            overshoot in 0.0f64..1.0e8,
        ) {
            let action = ActionType::ALL[row];
            let mut flows = EnergyFlows::default();
            let before = (flows.action_charges, flows.failed_action_effort);
            flows.action_charges[action] += charged;
            // NoOp cannot fail: its failed slot is never written.
            if failed_attempt && action != ActionType::NoOp {
                flows.failed_action_effort[action] += charged;
            }
            let remainder = flows.net_action_overdraft(before, overshoot);
            let c = flows.action_charges;
            let f = flows.failed_action_effort;
            let total = c.total();
            prop_assert!(total >= 0.0);
            prop_assert!(remainder >= 0.0);
            prop_assert!(((charged - total) + remainder - overshoot).abs() <= 1e-6 * overshoot.max(1.0));
            for action in ActionType::ALL {
                prop_assert!(f[action] <= c[action]);
            }
            prop_assert_eq!(f[ActionType::NoOp], 0.0);
        }

        #[test]
        fn netting_an_overdraft_takes_only_this_actions_charge(
            row in 0usize..ActionType::ALL.len(),
            prior in 0.0f64..1.0e8,
            charged in 0.0f64..1.0e8,
            overshoot in 0.0f64..1.0e8,
        ) {
            let action = ActionType::ALL[row];
            let mut flows = EnergyFlows::default();
            for k in ActionType::ALL {
                flows.action_charges[k] = prior;
            }
            let before = (flows.action_charges, flows.failed_action_effort);
            flows.action_charges[action] += charged;
            let remainder = flows.net_action_overdraft(before, overshoot);
            let netted = (prior + charged) - flows.action_charges[action];
            // The earlier charges were the creature's own energy: only the
            // action's charge is netted, the rest of the overshoot remains.
            let tolerance = 1e-6 * (prior + charged).max(1.0);
            prop_assert!(flows.action_charges[action] >= prior - tolerance);
            prop_assert!(netted <= charged + tolerance);
            prop_assert!((netted + remainder - overshoot).abs() <= 1e-6 * overshoot.max(1.0));
            for k in ActionType::ALL {
                if k != action {
                    prop_assert_eq!(flows.action_charges[k], prior);
                }
            }
        }

        #[test]
        fn pending_cause_retains_first_crossing_until_positive_recovery(
            positive in 0.001f64..1.0e6,
            overshoot in -1.0e6f64..=0.0,
            first in 0usize..DeathCause::ALL.len(),
            second in 0usize..DeathCause::ALL.len(),
        ) {
            let mut pending = None;
            observe_energy_change(&mut pending, positive, overshoot, DeathCause::ALL[first]);
            prop_assert_eq!(pending, Some(DeathCause::ALL[first]));
            observe_energy_change(&mut pending, overshoot, overshoot - 1.0, DeathCause::ALL[second]);
            observe_energy_change(&mut pending, overshoot - 1.0, 0.0, DeathCause::ALL[second]);
            prop_assert_eq!(pending, Some(DeathCause::ALL[first]));
            observe_energy_change(&mut pending, 0.0, positive, DeathCause::ALL[second]);
            prop_assert_eq!(pending, None);
            observe_energy_change(&mut pending, positive, 0.0, DeathCause::ALL[second]);
            prop_assert_eq!(pending, Some(DeathCause::ALL[second]));
        }

        #[test]
        fn phase_zero_partition_preserves_the_one_applied_debit(
            before in -10000.0f32..10000.0,
            decay in 0.0f32..1000.0,
            rate in 0.0f32..10.0,
            size in 0u32..100000,
        ) {
            let after = before - (decay + rate * size as f32);
            let (base, carrying) = decay_partition(before, after, decay);
            let applied = f64::from(before) - f64::from(after);
            prop_assert!(base >= 0.0 && carrying >= 0.0);
            // Exact equality is the accounting invariant for stored f32 endpoints.
            prop_assert_eq!(base + carrying, applied);
            let (base_only, zero_carrying) = decay_partition(before, before - decay, decay);
            prop_assert_eq!(zero_carrying, 0.0);
            prop_assert_eq!(base_only, f64::from(before) - f64::from(before - decay));
        }
    }

    #[test]
    fn rounded_away_debits_are_zero_and_overshoots_are_not_clipped() {
        assert_eq!(applied_debit(100.0, 100.0 - f32::EPSILON), 0.0);
        assert_eq!(applied_debit(1.0, -2.0), 3.0);
    }
}
