//! The `input-use-v8` catalog: the 26 named input families the mutation
//! engine draws, `UpstreamSlot` (one channel per slot), and the separate
//! shared-memory inventory, with the channel each read actually addresses
//! under `runtime::inputs::resolve_input`.

use crate::contracts::{
    InputKey, InputReference, InputShape, OrdinaryFoodTypeId, SensorContext, SensorDescriptor,
    WorldInputKey,
};
use crate::runtime::inputs::input_channel;

/// One input family: a vocabulary key, with its food type for a food-typed
/// key, then the two shared-memory banks. The derived order is the catalog
/// order, then the food type, then the banks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Family {
    /// An input family: channel = sub-value, or slot for `UpstreamSlot`.
    Input(InputFamily),
    /// Shared memory, current tick (channel = slot); no declaration or causal stage.
    SharedMemory,
    /// Shared memory, previous tick (channel = slot); no declaration or causal stage.
    SharedMemoryPrevious,
}

/// The payload of [`Family::Input`]: a key and, for a food-typed key only,
/// its food type. The fields are private so only [`Family::key`],
/// [`Family::food`] and [`Family::of`] build one, and a food-typed key
/// always carries its food type:
///
/// ```compile_fail,E0451
/// use v3_core::contracts::InputKey;
/// use v3_core::neighborhood::input_use::catalog::{Family, InputFamily};
/// let _ = Family::Input(InputFamily { key: InputKey::FoodHere, food_type: None });
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct InputFamily {
    key: InputKey,
    food_type: Option<u16>,
}

impl Family {
    /// The family of a key that is not food-typed.
    ///
    /// # Panics
    ///
    /// If `key` is food-typed: its family carries a food type ([`Family::food`]).
    #[must_use]
    pub const fn key(key: InputKey) -> Self {
        assert!(!matches!(key.shape(), InputShape::FoodTyped));
        Self::Input(InputFamily {
            key,
            food_type: None,
        })
    }

    /// The family of a food-typed key at `food_type`.
    ///
    /// # Panics
    ///
    /// If `key` is not food-typed.
    #[must_use]
    pub const fn food(key: InputKey, food_type: u16) -> Self {
        assert!(matches!(key.shape(), InputShape::FoodTyped));
        Self::Input(InputFamily {
            key,
            food_type: Some(food_type),
        })
    }

    /// The family of a reference.
    #[must_use]
    pub fn of(reference: &InputReference) -> Self {
        Self::Input(InputFamily {
            key: InputKey::of(reference),
            food_type: reference.food_type_idx().map(OrdinaryFoodTypeId::get),
        })
    }

    /// The vocabulary key of an input family; `None` for a shared-memory bank.
    #[must_use]
    pub const fn input_key(self) -> Option<InputKey> {
        match self {
            Self::Input(InputFamily { key, .. }) => Some(key),
            Self::SharedMemory | Self::SharedMemoryPrevious => None,
        }
    }

    /// Whether the family is a shared-memory bank (no declaration or causal stage).
    #[must_use]
    pub const fn is_shared_memory(self) -> bool {
        matches!(self, Self::SharedMemory | Self::SharedMemoryPrevious)
    }

    /// The world input key of a world family, the inverse of [`Family::of`]
    /// on `InputReference::World`; `None` for every other family.
    #[must_use]
    pub const fn world_key(self) -> Option<WorldInputKey> {
        match self {
            Self::Input(InputFamily { key, food_type }) => {
                let type_idx = match food_type {
                    Some(type_idx) => type_idx,
                    None => 0,
                };
                key.world_key(OrdinaryFoodTypeId::new(type_idx))
            }
            Self::SharedMemory | Self::SharedMemoryPrevious => None,
        }
    }

    /// Report label: the key's name, followed by `:<food type>` for a
    /// food-typed key (a world family's `WorldInputKey::as_key`), or the
    /// bank's name.
    #[must_use]
    pub fn label(self) -> String {
        match self {
            Self::Input(InputFamily {
                key,
                food_type: Some(food_type),
            }) => format!("{}:{food_type}", key.name()),
            Self::Input(InputFamily {
                key,
                food_type: None,
            }) => key.name().to_owned(),
            Self::SharedMemory => "SharedMemory".to_owned(),
            Self::SharedMemoryPrevious => "SharedMemoryPrevious".to_owned(),
        }
    }
}

/// One family channel: the value the resolver actually addresses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Channel {
    pub family: Family,
    pub channel: u16,
}

/// What one reference read addresses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Addressed {
    Channel(Channel),
    /// A read [`input_channel`] addresses nothing (a compound at or past its
    /// width, an `UpstreamSlot` past the bus): a constant 0.0.
    OutOfWidth(Family),
}

/// The channel a read of `reference` at `sub_idx` resolves: the brain's
/// own addressing (`runtime::inputs::input_channel`) under the reference's
/// descriptor width in `context` (so `ActionQueue` is as wide as the
/// configured queue), `OutOfWidth` where it addresses nothing.
#[must_use]
pub fn addressed(reference: &InputReference, sub_idx: u16, context: &SensorContext) -> Addressed {
    let family = Family::of(reference);
    let width = SensorDescriptor::width_of(reference, context);
    match input_channel(reference, sub_idx, width) {
        Some(channel) => Addressed::Channel(Channel { family, channel }),
        None => Addressed::OutOfWidth(family),
    }
}

/// A shared-memory channel.
#[must_use]
pub fn shared_memory(slot: usize, previous: bool) -> Channel {
    Channel {
        family: if previous {
            Family::SharedMemoryPrevious
        } else {
            Family::SharedMemory
        },
        channel: (slot % 16) as u16,
    }
}

/// What a node's `input_refs` entry declares: its family, and for
/// `UpstreamSlot` its slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Declaration {
    pub family: Family,
    pub slot: Option<u16>,
}

impl Declaration {
    #[must_use]
    pub fn of(reference: &InputReference) -> Self {
        let family = Family::of(reference);
        let slot = match reference {
            InputReference::UpstreamSlot(slot) => Some(u16::try_from(*slot).unwrap_or(u16::MAX)),
            _ => None,
        };
        Self { family, slot }
    }

    /// Whether this declaration declares `channel`: the same family, and the
    /// same slot for `UpstreamSlot`.
    #[must_use]
    pub fn covers(self, channel: Channel) -> bool {
        self.family == channel.family && self.slot.is_none_or(|slot| slot == channel.channel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::OrdinaryFoodTypeId;

    fn world(key: WorldInputKey, sub_idx: u16) -> Addressed {
        addressed(
            &InputReference::World(key),
            sub_idx,
            &crate::config::test_sensor_context(1),
        )
    }

    /// Every reference the sampler draws over two food types, and upstream
    /// slots past the bus.
    fn any_reference() -> impl proptest::strategy::Strategy<Value = InputReference> {
        use proptest::strategy::Strategy;
        proptest::prop_oneof![
            proptest::sample::select(crate::mutation::sampling::bucket_references(2)),
            (0..4 * crate::contracts::OUTPUT_SLOT_COUNT).prop_map(InputReference::UpstreamSlot),
        ]
    }

    proptest::proptest! {
        /// One addressing rule (T27.F04 R3): the census addresses the
        /// channel `input_channel` gives under the context's descriptor
        /// width, and where the brain's `input_channel` addresses nothing,
        /// `resolve_input` reads 0.0 from a snapshot holding no zero.
        #[test]
        fn the_census_and_the_brain_address_one_channel(
            reference in any_reference(),
            sub_idx in proptest::prelude::any::<u16>(),
        ) {
            use crate::contracts::votes::{VOTE_KIND_COUNT, VOTE_SINK_COUNT};
            use crate::contracts::{ActionQueue, WorldAction, OUTCOME_CHANNEL_COUNT, OUTPUT_SLOT_COUNT};
            use crate::runtime::inputs::{resolve_input, ResolveCtx};

            let context = crate::config::test_sensor_context(2);
            let census_width = SensorDescriptor::width_of(&reference, &context);
            let expected = match input_channel(&reference, sub_idx, census_width) {
                Some(channel) => Addressed::Channel(Channel { family: Family::of(&reference), channel }),
                None => Addressed::OutOfWidth(Family::of(&reference)),
            };
            proptest::prop_assert_eq!(addressed(&reference, sub_idx, &context), expected);

            let brain_width = SensorDescriptor::width_of(&reference, &SensorContext::WIDEST);
            if input_channel(&reference, sub_idx, brain_width).is_none() {
                let mut sensors = crate::sensors::perception::SensorSnapshot::zeroed(2, 200.0);
                sensors.local.previous_outcome = [0.5; OUTCOME_CHANNEL_COUNT];
                sensors.local.signals = [0.5; crate::contracts::SIGNAL_CHANNEL_COUNT];
                let mut queue = ActionQueue::new(4);
                queue.push(WorldAction::Move(crate::contracts::Direction::E));
                let ctx = ResolveCtx {
                    sensors: &sensors,
                    upstream_slots: &[0.5; OUTPUT_SLOT_COUNT],
                    energy: 100.0,
                    energy_consumed: 50.0,
                    action_queue: &queue,
                    votes: &[0.5; VOTE_SINK_COUNT],
                    previous_pass_votes: &[0.5; VOTE_SINK_COUNT],
                    commit_counts: &[1; VOTE_KIND_COUNT],
                    mesh_hops: 3,
                };
                proptest::prop_assert_eq!(resolve_input(&reference, sub_idx, &ctx), 0.0);
            }
        }

        /// `world_key` inverts `Family::of` on world references, so a world
        /// family's label is its key's `as_key`.
        #[test]
        fn a_world_familys_key_and_label_are_its_world_input_keys(
            key in crate::contracts::world_key_strategy(),
        ) {
            let family = Family::of(&InputReference::World(key));
            proptest::prop_assert_eq!(family.world_key(), Some(key));
            proptest::prop_assert_eq!(family.label(), key.as_key());
        }
    }

    /// A food-typed reference's family is the food constructor's at its
    /// type, and any other reference's is the key constructor's.
    #[test]
    fn reference_families_match_the_owner_constructors() {
        let here = InputReference::World(WorldInputKey::food_here(OrdinaryFoodTypeId::new(0)));
        assert_eq!(Family::of(&here), Family::food(InputKey::FoodHere, 0));
        assert_eq!(Family::of(&here).label(), "FoodHere:0");
        assert_eq!(
            Family::of(&InputReference::UpstreamSlot(2)),
            Family::key(InputKey::UpstreamSlot)
        );
    }

    #[test]
    fn non_world_families_have_no_world_key_and_keep_their_variant_name() {
        for (family, label) in [
            (Family::key(InputKey::AgeTicks), "AgeTicks"),
            (Family::key(InputKey::UpstreamBus), "UpstreamBus"),
            (Family::SharedMemoryPrevious, "SharedMemoryPrevious"),
        ] {
            assert_eq!(family.world_key(), None);
            assert_eq!(family.label(), label);
        }
    }

    /// The family order is today's: catalog order, then food type, then
    /// the two banks (T30.F20 invariant 4).
    #[test]
    fn families_order_by_catalog_then_food_type_then_bank() {
        let ordered = [
            Family::food(InputKey::FoodHere, 0),
            Family::food(InputKey::FoodHere, 1),
            Family::food(InputKey::NeighborFoodRing, 0),
            Family::key(InputKey::NeighborBarrierRing),
            Family::key(InputKey::AgeTicks),
            Family::key(InputKey::ActionQueue),
            Family::food(InputKey::AreaFoodSummary, 0),
            Family::key(InputKey::PreviousOutcome),
            Family::key(InputKey::UpstreamSlot),
            Family::key(InputKey::UpstreamBus),
            Family::SharedMemory,
            Family::SharedMemoryPrevious,
        ];
        assert!(ordered.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn world_compounds_wrap_and_scalars_read_channel_zero() {
        let ring = WorldInputKey::NeighborBarrierRing;
        assert_eq!(world(ring, 10), world(ring, 2));
        let area = WorldInputKey::area_food_summary(OrdinaryFoodTypeId::new(1));
        let Addressed::Channel(channel) = world(area, 9) else {
            panic!("a world compound always addresses a channel");
        };
        assert_eq!(channel.family, Family::food(InputKey::AreaFoodSummary, 1));
        assert_eq!(channel.channel, 2);
        let here = WorldInputKey::food_here(OrdinaryFoodTypeId::new(0));
        assert_eq!(world(here, 5), world(here, 0));
    }

    #[test]
    fn action_queue_addresses_below_the_configured_width_only() {
        let context = crate::config::test_sensor_context(1);
        let Addressed::Channel(inside) = addressed(&InputReference::ActionQueue, 29, &context)
        else {
            panic!("ActionQueue addresses a channel below its width");
        };
        assert_eq!(inside.channel, 29);
        assert_eq!(
            addressed(&InputReference::ActionQueue, 30, &context),
            Addressed::OutOfWidth(Family::key(InputKey::ActionQueue))
        );
        assert!(matches!(
            addressed(
                &InputReference::ActionQueue,
                59,
                &crate::contracts::SensorContext::new(1, 20)
            ),
            Addressed::Channel(_)
        ));
    }

    #[test]
    fn decision_compounds_read_nothing_at_or_past_their_width() {
        let width = u16::try_from(
            SensorDescriptor::of(
                &InputReference::CommitCounts,
                &crate::config::test_sensor_context(1),
            )
            .width(),
        )
        .unwrap();
        assert!(matches!(
            addressed(
                &InputReference::CommitCounts,
                width - 1,
                &crate::config::test_sensor_context(1)
            ),
            Addressed::Channel(_)
        ));
        assert_eq!(
            addressed(
                &InputReference::CommitCounts,
                width,
                &crate::config::test_sensor_context(1)
            ),
            Addressed::OutOfWidth(Family::key(InputKey::CommitCounts))
        );
    }

    #[test]
    fn upstream_declarations_cover_only_their_slot() {
        let declaration = Declaration::of(&InputReference::UpstreamSlot(3));
        let Addressed::Channel(three) = addressed(
            &InputReference::UpstreamSlot(3),
            0,
            &crate::config::test_sensor_context(1),
        ) else {
            panic!("upstream slots address a channel");
        };
        let Addressed::Channel(four) = addressed(
            &InputReference::UpstreamSlot(4),
            0,
            &crate::config::test_sensor_context(1),
        ) else {
            panic!("upstream slots address a channel");
        };
        assert!(declaration.covers(three));
        assert!(!declaration.covers(four));
        let ring = Declaration::of(&InputReference::World(WorldInputKey::NeighborOccupiedRing));
        let Addressed::Channel(occupied) = world(WorldInputKey::NeighborOccupiedRing, 7) else {
            panic!("world compounds address a channel");
        };
        assert!(ring.covers(occupied));
    }
}
