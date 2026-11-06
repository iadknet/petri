use crate::contracts::votes::{VoteVector, VOTE_KIND_COUNT};
use crate::contracts::OUTPUT_SLOT_COUNT;
use crate::contracts::{
    ActionQueue, DynamicIntrospectionKey, InputReference, SensorContext, SensorDescriptor,
};
use crate::sensors::perception::SensorSnapshot;
use crate::sensors::static_inputs::energy_fraction;

/// Shared resolution context for input references.
///
/// Extracted from graph's `EvalCtx` to be shared between graph evaluation,
/// VM execution, and any future resolution paths. Holds the immutable
/// snapshot and live energy values needed to resolve any `InputReference`,
/// and the live decision state of the tick (T19.F05).
#[derive(Debug, Clone)]
pub struct ResolveCtx<'a> {
    pub sensors: &'a SensorSnapshot,
    pub upstream_slots: &'a [f32; OUTPUT_SLOT_COUNT],
    pub energy: f32,
    pub energy_consumed: f32,
    pub action_queue: &'a ActionQueue,
    /// The current pass's committed vote vector (`ActionVotes`).
    pub votes: &'a VoteVector,
    /// The vote vector at the previous pass's end (`PreviousPassVotes`).
    pub previous_pass_votes: &'a VoteVector,
    /// The per-kind bars (`CommitCounts`).
    pub commit_counts: &'a [u32; VOTE_KIND_COUNT],
    /// Mesh hops dispatched this tick, the one in flight included
    /// (`HopsThisTick`).
    pub mesh_hops: u32,
}

/// Value `channel` of a fixed-width compound; `0.0` past the array (never
/// reached under `input_channel`, which bounds the channel by the width).
#[inline]
fn compound_at(values: &[f32], channel: u16) -> f32 {
    values.get(usize::from(channel)).copied().unwrap_or(0.0)
}

/// The channel a read of `reference` at `sub_idx` addresses under the
/// reference's descriptor `width`, or `None` when the read is a constant
/// 0.0: the one addressing rule the brain (`resolve_input`) and the
/// input-use census (`neighborhood::input_use::catalog::addressed`) share.
///
/// - A world key wraps `sub_idx` modulo its width (a scalar key, width 1,
///   reads channel 0).
/// - A static or dynamic introspection key reads channel 0.
/// - `UpstreamSlot(k)` reads channel `k` below `OUTPUT_SLOT_COUNT`;
///   `UpstreamBus` reads `sub_idx` below it ([`InputReference::bus_slot`]).
/// - Every other compound reads `sub_idx` below its width.
#[inline]
#[must_use]
pub fn input_channel(reference: &InputReference, sub_idx: u16, width: u32) -> Option<u16> {
    match reference {
        InputReference::World(_) => {
            let channel = u32::from(sub_idx) % width.max(1);
            Some(u16::try_from(channel).expect("a channel below a u16 index fits u16"))
        }
        InputReference::StaticIntrospection(_) | InputReference::DynamicIntrospection(_) => Some(0),
        InputReference::UpstreamSlot(_) | InputReference::UpstreamBus => reference
            .bus_slot(sub_idx)
            .map(|slot| u16::try_from(slot).expect("a bus slot fits u16")),
        InputReference::ActionQueue
        | InputReference::ActionVotes
        | InputReference::PreviousPassVotes
        | InputReference::CommitCounts
        | InputReference::PreviousOutcome
        | InputReference::OwnSignals => (u32::from(sub_idx) < width).then_some(sub_idx),
    }
}

/// Resolve an `InputReference` to its current f32 value.
///
/// - `sub_idx` is addressed by [`input_channel`] under the reference's
///   widest descriptor width (`ActionQueue` the whole `u16` address space,
///   its live queue zero past its length); a read it addresses nothing
///   reads 0.0. A world compound wraps; every other compound reads 0.0 at
///   or past its width; a scalar ignores `sub_idx`.
/// - World and static introspection keys are read from the pre-assembled snapshot.
/// - Dynamic introspection is resolved live from `ctx.energy` and `ctx.energy_consumed`
///   as fractions of the snapshot's `energy_scale`, clamped to [0, 1]; `HopsThisTick`
///   is the raw hop count.
/// - `UpstreamSlot(k)` reads `upstream_slots[k]`, `UpstreamBus` slot `sub_idx`.
#[inline]
#[must_use]
pub fn resolve_input(reference: &InputReference, sub_idx: u16, ctx: &ResolveCtx<'_>) -> f32 {
    let width = SensorDescriptor::width_of(reference, &SensorContext::WIDEST);
    let Some(channel) = input_channel(reference, sub_idx, width) else {
        return 0.0;
    };
    match reference {
        // Compound input: ActionQueue uses the channel for two-level addressing.
        InputReference::ActionQueue => {
            let slot = usize::from(channel / 3);
            match channel % 3 {
                0 => ctx.action_queue.action_type_at(slot),
                1 => ctx.action_queue.param_at(slot, 0),
                _ => ctx.action_queue.param_at(slot, 1),
            }
        }
        // Decision-state compounds (T19.F05): live, except the frozen outcome.
        InputReference::ActionVotes => compound_at(ctx.votes, channel),
        InputReference::PreviousPassVotes => compound_at(ctx.previous_pass_votes, channel),
        InputReference::CommitCounts => ctx
            .commit_counts
            .get(usize::from(channel))
            .map_or(0.0, |&count| count as f32),
        InputReference::PreviousOutcome => {
            compound_at(&ctx.sensors.local.previous_outcome, channel)
        }
        InputReference::OwnSignals => compound_at(&ctx.sensors.local.signals, channel),
        InputReference::World(key) => {
            ctx.sensors.world_reads.mark(*key);
            ctx.sensors.world_at(key, channel)
        }
        InputReference::StaticIntrospection(key) => ctx.sensors.local.resolve_static(key),
        InputReference::DynamicIntrospection(key) => match key {
            DynamicIntrospectionKey::EnergyCurrent => {
                energy_fraction(ctx.energy, ctx.sensors.local.energy_scale)
            }
            DynamicIntrospectionKey::EnergyConsumedThisTick => {
                energy_fraction(ctx.energy_consumed, ctx.sensors.local.energy_scale)
            }
            DynamicIntrospectionKey::HopsThisTick => ctx.mesh_hops as f32,
        },
        InputReference::UpstreamSlot(_) | InputReference::UpstreamBus => {
            compound_at(ctx.upstream_slots, channel)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::OrdinaryFoodTypeId;
    use crate::contracts::{
        ActionQueue, Direction, DynamicIntrospectionKey, InputReference, StaticIntrospectionKey,
        WorldAction, WorldInputKey,
    };
    use crate::sensors::perception::{PerceptionSnapshot, SensorSnapshot};
    use crate::sensors::static_inputs::StaticInputs;
    use crate::sensors::typed_food::TypedFoodLocalSnapshot;

    fn make_sensor_snapshot(food_here: f32) -> SensorSnapshot {
        SensorSnapshot {
            world_reads: Default::default(),
            local: StaticInputs {
                food_here,
                neighbor_food: [0.5; 8],
                age_ticks: 0.02,
                ..StaticInputs::zeroed(200.0)
            },
            typed_local_food: TypedFoodLocalSnapshot {
                food_here_by_type: vec![food_here],
                neighbor_food_by_type: vec![[0.5; 8]],
            },
            perception: PerceptionSnapshot::zeroed(1),
        }
    }

    fn make_ctx<'a>(
        ss: &'a SensorSnapshot,
        upstream: &'a [f32; OUTPUT_SLOT_COUNT],
        energy: f32,
        energy_consumed: f32,
    ) -> ResolveCtx<'a> {
        // Leak a default ActionQueue for test convenience (tests don't need to
        // read action queue via this helper).
        static EMPTY_AQ: std::sync::LazyLock<ActionQueue> =
            std::sync::LazyLock::new(|| ActionQueue::new(4));
        ResolveCtx {
            sensors: ss,
            upstream_slots: upstream,
            energy,
            energy_consumed,
            action_queue: &EMPTY_AQ,
            votes: &[0.0; VOTE_SINK_COUNT],
            previous_pass_votes: &[0.0; VOTE_SINK_COUNT],
            commit_counts: &[0; VOTE_KIND_COUNT],
            mesh_hops: 0,
        }
    }

    #[test]
    fn world_food_here() {
        let ss = make_sensor_snapshot(0.75);
        let upstream = [0.0f32; OUTPUT_SLOT_COUNT];
        let ctx = make_ctx(&ss, &upstream, 50.0, 0.0);
        let v = resolve_input(
            &InputReference::World(WorldInputKey::food_here(OrdinaryFoodTypeId::default())),
            0,
            &ctx,
        );
        assert!((v - 0.75).abs() < 1e-6);
    }

    #[test]
    fn world_neighbor_food_ring() {
        let ss = make_sensor_snapshot(0.0);
        let upstream = [0.0f32; OUTPUT_SLOT_COUNT];
        let ctx = make_ctx(&ss, &upstream, 50.0, 0.0);
        // NeighborFoodRing is compound, sub_idx=0 → Direction::N
        let v = resolve_input(
            &InputReference::World(WorldInputKey::neighbor_food_ring(
                OrdinaryFoodTypeId::default(),
            )),
            0,
            &ctx,
        );
        assert!((v - 0.5).abs() < 1e-6);
    }

    #[test]
    fn static_introspection_age_ticks() {
        let ss = make_sensor_snapshot(0.0);
        let upstream = [0.0f32; OUTPUT_SLOT_COUNT];
        let ctx = make_ctx(&ss, &upstream, 20.0, 0.0);
        let v = resolve_input(
            &InputReference::StaticIntrospection(StaticIntrospectionKey::AgeTicks),
            0,
            &ctx,
        );
        assert!((v - 0.02).abs() < 1e-6);
    }

    /// `EnergyCurrent` is the live energy as a fraction of the snapshot's
    /// `max_energy`; a negative mid-dispatch `effective` energy reads 0 and
    /// an overfull one reads 1.
    #[test]
    fn dynamic_energy_current_is_a_fraction_of_max_energy() {
        let ss = make_sensor_snapshot(0.0);
        let upstream = [0.0f32; OUTPUT_SLOT_COUNT];
        let key = InputReference::DynamicIntrospection(DynamicIntrospectionKey::EnergyCurrent);
        for (energy, expected) in [(42.5, 0.2125), (-3.0, 0.0), (250.0, 1.0), (200.0, 1.0)] {
            let ctx = make_ctx(&ss, &upstream, energy, 0.0);
            let v = resolve_input(&key, 0, &ctx);
            assert!((v - expected).abs() < 1e-6, "energy={energy} read {v}");
        }
    }

    #[test]
    fn dynamic_energy_consumed_this_tick_is_a_fraction_of_max_energy() {
        let ss = make_sensor_snapshot(0.0);
        let upstream = [0.0f32; OUTPUT_SLOT_COUNT];
        let key =
            InputReference::DynamicIntrospection(DynamicIntrospectionKey::EnergyConsumedThisTick);
        for (consumed, expected) in [(5.5, 0.0275), (0.0, 0.0), (400.0, 1.0)] {
            let ctx = make_ctx(&ss, &upstream, 20.0, consumed);
            let v = resolve_input(&key, 0, &ctx);
            assert!((v - expected).abs() < 1e-6, "consumed={consumed} read {v}");
        }
    }

    /// `UpstreamBus` reads upstream slot `sub_idx`, 0 past the width
    /// (T25.F11).
    #[test]
    fn upstream_bus_reads_the_slot_its_sub_value_names() {
        let ss = make_sensor_snapshot(0.0);
        let upstream: [f32; OUTPUT_SLOT_COUNT] = std::array::from_fn(|slot| slot as f32 + 1.0);
        let ctx = make_ctx(&ss, &upstream, 20.0, 0.0);
        for slot in 0..OUTPUT_SLOT_COUNT {
            let sub_idx = u16::try_from(slot).unwrap();
            assert_eq!(
                resolve_input(&InputReference::UpstreamBus, sub_idx, &ctx),
                resolve_input(&InputReference::UpstreamSlot(slot), 0, &ctx)
            );
        }
        let past = u16::try_from(OUTPUT_SLOT_COUNT).unwrap();
        assert_eq!(resolve_input(&InputReference::UpstreamBus, past, &ctx), 0.0);
    }

    proptest::proptest! {
        /// `InputReference::bus_slot` names the slot `resolve_input` reads
        /// for both bus references, and no slot where it reads none.
        #[test]
        fn bus_slot_names_the_slot_resolve_input_reads(
            slot in 0usize..OUTPUT_SLOT_COUNT + 4,
            sub_idx in 0u16..(OUTPUT_SLOT_COUNT as u16 + 4),
        ) {
            let ss = make_sensor_snapshot(0.0);
            let upstream: [f32; OUTPUT_SLOT_COUNT] = std::array::from_fn(|s| s as f32 + 1.0);
            let ctx = make_ctx(&ss, &upstream, 20.0, 0.0);
            for (reference, sub_idx) in [
                (InputReference::UpstreamSlot(slot), sub_idx),
                (InputReference::UpstreamBus, sub_idx),
            ] {
                let read = resolve_input(&reference, sub_idx, &ctx);
                let named = reference.bus_slot(sub_idx).map_or(0.0, |s| upstream[s]);
                proptest::prop_assert_eq!(read, named);
            }
            proptest::prop_assert_eq!(InputReference::ActionVotes.bus_slot(sub_idx), None);
        }
    }

    #[test]
    fn upstream_slot_in_range() {
        let ss = make_sensor_snapshot(0.0);
        let mut upstream = [0.0f32; OUTPUT_SLOT_COUNT];
        upstream[7] = 99.0;
        let ctx = make_ctx(&ss, &upstream, 20.0, 0.0);
        let v = resolve_input(&InputReference::UpstreamSlot(7), 0, &ctx);
        assert!((v - 99.0).abs() < 1e-6);
    }

    #[test]
    fn upstream_slot_at_last_valid_boundary() {
        let ss = make_sensor_snapshot(0.0);
        let mut upstream = [0.0f32; OUTPUT_SLOT_COUNT];
        let last_slot = OUTPUT_SLOT_COUNT - 1;
        upstream[last_slot] = 3.0;
        let ctx = make_ctx(&ss, &upstream, 20.0, 0.0);
        let v = resolve_input(&InputReference::UpstreamSlot(last_slot), 0, &ctx);
        assert!((v - 3.0).abs() < 1e-6);
    }

    #[test]
    fn upstream_slot_out_of_range_yields_zero() {
        let ss = make_sensor_snapshot(0.0);
        let upstream = [1.0f32; OUTPUT_SLOT_COUNT];
        let ctx = make_ctx(&ss, &upstream, 20.0, 0.0);
        let v = resolve_input(&InputReference::UpstreamSlot(OUTPUT_SLOT_COUNT), 0, &ctx);
        assert_eq!(v, 0.0);
    }

    #[test]
    fn upstream_slot_large_index_yields_zero() {
        let ss = make_sensor_snapshot(0.0);
        let upstream = [1.0f32; OUTPUT_SLOT_COUNT];
        let ctx = make_ctx(&ss, &upstream, 20.0, 0.0);
        let v = resolve_input(&InputReference::UpstreamSlot(999), 0, &ctx);
        assert_eq!(v, 0.0);
    }

    // ── ActionQueue compound input tests ────────────────────────────────

    #[test]
    fn action_queue_sub_idx_0_returns_action_type() {
        let ss = make_sensor_snapshot(0.0);
        let upstream = [0.0f32; OUTPUT_SLOT_COUNT];
        let mut aq = ActionQueue::new(4);
        aq.push(WorldAction::eat(OrdinaryFoodTypeId::default())); // type 1
        let ctx = ResolveCtx {
            action_queue: &aq,
            ..make_ctx(&ss, &upstream, 50.0, 0.0)
        };
        // sub_idx=0 → slot 0, field 0 (action_type)
        let v = resolve_input(&InputReference::ActionQueue, 0, &ctx);
        assert!((v - 1.0).abs() < f32::EPSILON, "Eat action type = 1.0");
    }

    #[test]
    fn action_queue_sub_idx_maps_slot_and_field() {
        let ss = make_sensor_snapshot(0.0);
        let upstream = [0.0f32; OUTPUT_SLOT_COUNT];
        let mut aq = ActionQueue::new(4);
        aq.push(WorldAction::NoOp); // slot 0: type=0
        aq.push(WorldAction::Move(Direction::E)); // slot 1: type=2, param0=2.0 (E direction index)
        let ctx = ResolveCtx {
            action_queue: &aq,
            ..make_ctx(&ss, &upstream, 50.0, 0.0)
        };
        // sub_idx=3 → slot 1 (3/3=1), field 0 (3%3=0) = action_type = 2.0 (Move)
        let v = resolve_input(&InputReference::ActionQueue, 3, &ctx);
        assert!((v - 2.0).abs() < f32::EPSILON, "Move action type = 2.0");
        // sub_idx=4 → slot 1, field 1 = param0 = direction = 2.0 (E)
        let v = resolve_input(&InputReference::ActionQueue, 4, &ctx);
        assert!(
            (v - 2.0).abs() < f32::EPSILON,
            "Move param0 = E direction = 2.0"
        );
    }

    #[test]
    fn action_queue_param1_field_coverage() {
        let ss = make_sensor_snapshot(0.0);
        let upstream = [0.0f32; OUTPUT_SLOT_COUNT];
        let mut aq = ActionQueue::new(4);
        aq.push(WorldAction::Reproduce {
            direction: Direction::N,
            energy_transfer_fraction: 0.42,
        });
        let ctx = ResolveCtx {
            action_queue: &aq,
            ..make_ctx(&ss, &upstream, 50.0, 0.0)
        };
        // sub_idx=2 → slot 0, field 2 = param1 = energy_transfer_fraction = 0.42
        let v = resolve_input(&InputReference::ActionQueue, 2, &ctx);
        assert!(
            (v - 0.42).abs() < f32::EPSILON,
            "Reproduce param1 = energy_transfer_fraction = 0.42, got {v}"
        );
    }

    #[test]
    fn action_queue_oob_returns_zero() {
        let ss = make_sensor_snapshot(0.0);
        let upstream = [0.0f32; OUTPUT_SLOT_COUNT];
        let aq = ActionQueue::new(4); // empty queue
        let ctx = ResolveCtx {
            action_queue: &aq,
            ..make_ctx(&ss, &upstream, 50.0, 0.0)
        };
        // Any sub_idx on empty queue returns 0.0
        assert_eq!(resolve_input(&InputReference::ActionQueue, 0, &ctx), 0.0);
        assert_eq!(resolve_input(&InputReference::ActionQueue, 5, &ctx), 0.0);
        assert_eq!(resolve_input(&InputReference::ActionQueue, 100, &ctx), 0.0);
    }

    #[test]
    fn sub_idx_ignored_on_scalar() {
        let ss = make_sensor_snapshot(0.75);
        let mut upstream = [0.0f32; OUTPUT_SLOT_COUNT];
        upstream[0] = 5.0;
        let ctx = make_ctx(&ss, &upstream, 50.0, 3.0);

        let refs = vec![
            InputReference::World(WorldInputKey::food_here(OrdinaryFoodTypeId::default())),
            InputReference::StaticIntrospection(StaticIntrospectionKey::AgeTicks),
            InputReference::DynamicIntrospection(DynamicIntrospectionKey::EnergyCurrent),
            InputReference::UpstreamSlot(0),
        ];

        for r in &refs {
            let v0 = resolve_input(r, 0, &ctx);
            assert!(v0 != 0.0, "sub_idx=0 should return non-zero for {:?}", r);

            // sub_idx > 0 returns the SAME value as sub_idx == 0 for scalar inputs
            for sub in [1u16, 2, 100, u16::MAX] {
                let v = resolve_input(r, sub, &ctx);
                assert_eq!(
                    v, v0,
                    "sub_idx={sub} should return same value as sub_idx=0 for scalar {:?}",
                    r
                );
            }
        }
    }

    // ── Extended perception routing tests ─────────────────────────────────

    #[test]
    fn extended_key_routes_through_perception_snapshot() {
        let mut ss = make_sensor_snapshot(0.0);
        ss.perception.typed_area_food[0][0] = 0.42;
        ss.perception.typed_area_food[0][6] = 0.88;
        let upstream = [0.0f32; OUTPUT_SLOT_COUNT];
        let ctx = make_ctx(&ss, &upstream, 50.0, 0.0);

        let v0 = resolve_input(
            &InputReference::World(WorldInputKey::AreaFoodSummary {
                type_idx: crate::config::OrdinaryFoodTypeId::default(),
            }),
            0,
            &ctx,
        );
        assert!((v0 - 0.42).abs() < f32::EPSILON);

        let v6 = resolve_input(
            &InputReference::World(WorldInputKey::AreaFoodSummary {
                type_idx: crate::config::OrdinaryFoodTypeId::default(),
            }),
            6,
            &ctx,
        );
        assert!((v6 - 0.88).abs() < f32::EPSILON);
    }

    #[test]
    fn compound_oob_sub_idx_wraps() {
        let mut ss = make_sensor_snapshot(0.0);
        ss.perception.typed_area_food[0][0] = 0.42;
        let upstream = [0.0f32; OUTPUT_SLOT_COUNT];
        let ctx = make_ctx(&ss, &upstream, 50.0, 0.0);

        // area_food has 7 sub-values; sub_idx=7 wraps to index 0
        let v = resolve_input(
            &InputReference::World(WorldInputKey::AreaFoodSummary {
                type_idx: crate::config::OrdinaryFoodTypeId::default(),
            }),
            7,
            &ctx,
        );
        assert!(
            (v - 0.42).abs() < f32::EPSILON,
            "sub_idx=7 should wrap to index 0 (0.42), got {v}"
        );

        // Large sub_idx also wraps
        let v_large = resolve_input(
            &InputReference::World(WorldInputKey::AreaFoodSummary {
                type_idx: crate::config::OrdinaryFoodTypeId::default(),
            }),
            14,
            &ctx,
        );
        assert!(
            (v_large - 0.42).abs() < f32::EPSILON,
            "sub_idx=14 should wrap to index 0 (0.42), got {v_large}"
        );
    }

    #[test]
    fn extended_key_nearby_position_routes_correctly() {
        let mut ss = make_sensor_snapshot(0.0);
        ss.perception.nearby[0] = 1.0; // present
        ss.perception.nearby[3] = 0.75; // dist
        let upstream = [0.0f32; OUTPUT_SLOT_COUNT];
        let ctx = make_ctx(&ss, &upstream, 50.0, 0.0);

        let present = resolve_input(
            &InputReference::World(WorldInputKey::NearbyCreature),
            0,
            &ctx,
        );
        assert!((present - 1.0).abs() < f32::EPSILON);

        let dist = resolve_input(
            &InputReference::World(WorldInputKey::NearbyCreature),
            3,
            &ctx,
        );
        assert!((dist - 0.75).abs() < f32::EPSILON);
    }

    #[test]
    fn extended_key_identity_routes_correctly() {
        let mut ss = make_sensor_snapshot(0.0);
        ss.perception.nearby[6] = 0.9; // kin_affinity slot 0
        let upstream = [0.0f32; OUTPUT_SLOT_COUNT];
        let ctx = make_ctx(&ss, &upstream, 50.0, 0.0);

        let v = resolve_input(
            &InputReference::World(WorldInputKey::NearbyCreature),
            6,
            &ctx,
        );
        assert!((v - 0.9).abs() < f32::EPSILON);
    }

    #[test]
    fn zero_perception_returns_zeros_for_all_extended_keys() {
        let ss = make_sensor_snapshot(0.0);
        let upstream = [0.0f32; OUTPUT_SLOT_COUNT];
        let ctx = make_ctx(&ss, &upstream, 50.0, 0.0);

        let keys = [
            WorldInputKey::AreaFoodSummary {
                type_idx: crate::config::OrdinaryFoodTypeId::default(),
            },
            WorldInputKey::AreaBarrierSummary,
            WorldInputKey::AreaOccupancySummary,
            WorldInputKey::NearbyCreature,
        ];

        for key in &keys {
            for sub in 0..20u16 {
                let v = resolve_input(&InputReference::World(*key), sub, &ctx);
                assert_eq!(
                    v, 0.0,
                    "zero perception should return 0.0 for {:?} sub_idx={sub}",
                    key
                );
            }
        }
    }

    // ── Decision-state inputs (T19.F05) ──────────────────────────────────

    fn decision_ctx<'a>(
        ss: &'a SensorSnapshot,
        upstream: &'a [f32; OUTPUT_SLOT_COUNT],
        votes: &'a VoteVector,
        previous_pass_votes: &'a VoteVector,
        commit_counts: &'a [u32; VOTE_KIND_COUNT],
        mesh_hops: u32,
    ) -> ResolveCtx<'a> {
        ResolveCtx {
            votes,
            previous_pass_votes,
            commit_counts,
            mesh_hops,
            ..make_ctx(ss, upstream, 50.0, 0.0)
        }
    }

    #[test]
    fn hops_this_tick_is_the_raw_hop_count_and_ignores_sub_idx() {
        let ss = make_sensor_snapshot(0.0);
        let upstream = [0.0f32; OUTPUT_SLOT_COUNT];
        let ctx = decision_ctx(
            &ss,
            &upstream,
            &[0.0; VOTE_SINK_COUNT],
            &[0.0; VOTE_SINK_COUNT],
            &[0; VOTE_KIND_COUNT],
            129,
        );
        let key = InputReference::DynamicIntrospection(DynamicIntrospectionKey::HopsThisTick);
        for sub in [0u16, 1, 26, u16::MAX] {
            assert_eq!(resolve_input(&key, sub, &ctx), 129.0);
        }
    }

    use crate::contracts::votes::VOTE_SINK_COUNT;
    use crate::contracts::OUTCOME_CHANNEL_COUNT;
    use proptest::prelude::*;

    proptest! {
        /// Each decision compound reads its own vector at `sub_idx` below
        /// its width and `0.0` at or past it, never wrapping.
        #[test]
        fn decision_compounds_read_their_vector_and_zero_past_the_width(
            votes in prop::collection::vec(-1e6f32..1e6, crate::contracts::votes::VOTE_SINK_COUNT),
            previous in prop::collection::vec(-1e6f32..1e6, crate::contracts::votes::VOTE_SINK_COUNT),
            counts in prop::array::uniform7(0u32..100),
            outcome in prop::array::uniform4(-1f32..1.0),
            sub in any::<u16>(),
        ) {
            let votes: crate::contracts::votes::VoteVector = votes.try_into().unwrap();
            let previous: crate::contracts::votes::VoteVector = previous.try_into().unwrap();
            let mut ss = make_sensor_snapshot(0.0);
            ss.local.previous_outcome = outcome;
            let upstream = [0.0f32; OUTPUT_SLOT_COUNT];
            let ctx = decision_ctx(&ss, &upstream, &votes, &previous, &counts, 7);
            let i = usize::from(sub);
            let expect = |values: &[f32]| values.get(i).copied().unwrap_or(0.0);
            prop_assert_eq!(
                resolve_input(&InputReference::ActionVotes, sub, &ctx).to_bits(),
                expect(&votes).to_bits()
            );
            prop_assert_eq!(
                resolve_input(&InputReference::PreviousPassVotes, sub, &ctx).to_bits(),
                expect(&previous).to_bits()
            );
            prop_assert_eq!(
                resolve_input(&InputReference::CommitCounts, sub, &ctx),
                counts.get(i).map_or(0.0, |&c| c as f32)
            );
            prop_assert_eq!(
                resolve_input(&InputReference::PreviousOutcome, sub, &ctx).to_bits(),
                expect(&outcome).to_bits()
            );
            if i >= VOTE_SINK_COUNT {
                prop_assert_eq!(resolve_input(&InputReference::ActionVotes, sub, &ctx), 0.0);
            }
            if i >= OUTCOME_CHANNEL_COUNT {
                prop_assert_eq!(resolve_input(&InputReference::PreviousOutcome, sub, &ctx), 0.0);
            }
        }

        /// `OwnSignals` reads every channel of the snapshot's held signal
        /// bank verbatim and marks no world read (T27.F04 invariant 3).
        #[test]
        fn own_signals_read_every_held_channel_verbatim(
            signals in prop::array::uniform8(-1e6f32..1e6),
        ) {
            let mut ss = make_sensor_snapshot(0.0);
            ss.local.signals = signals;
            let upstream = [0.0f32; OUTPUT_SLOT_COUNT];
            let ctx = make_ctx(&ss, &upstream, 50.0, 0.0);
            for (channel, held) in signals.iter().enumerate() {
                let sub = u16::try_from(channel).expect("eight channels fit u16");
                prop_assert_eq!(
                    resolve_input(&InputReference::OwnSignals, sub, &ctx).to_bits(),
                    held.to_bits(),
                    "channel {}", channel
                );
            }
            prop_assert!(ss.world_reads.set().is_empty());
        }

        /// `OwnSignals` reads `0.0` at or past its width, never wrapping
        /// onto a held (non-zero) channel.
        #[test]
        fn own_signals_read_zero_past_the_width(
            signals in prop::array::uniform8(1f32..1e6),
            sub in (crate::contracts::SIGNAL_CHANNEL_COUNT as u16)..=u16::MAX,
        ) {
            let mut ss = make_sensor_snapshot(0.0);
            ss.local.signals = signals;
            let upstream = [0.0f32; OUTPUT_SLOT_COUNT];
            let ctx = make_ctx(&ss, &upstream, 50.0, 0.0);
            prop_assert_eq!(
                resolve_input(&InputReference::OwnSignals, sub, &ctx).to_bits(),
                0.0f32.to_bits()
            );
        }
    }
}
