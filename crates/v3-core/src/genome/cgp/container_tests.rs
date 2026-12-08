use proptest::prelude::*;

use super::*;
use crate::contracts::votes::{DirectedVoteKind, VoteSink};
use crate::contracts::InputReference;
use crate::genome::cgp::test_support::store_learning;
use crate::genome::cgp::test_support::{plastic_node, set_surface_plasticity};
use crate::genome::cgp::{
    compose, detach, BundleId, BundleSource, LearningSlot, Membership, Site, Wiring,
};
use crate::genome::learning::{GraphMapping, LearnableKey, LearningLayout, NodeSeeds};
use crate::genome::{HebbianRule, MemberPolicy};

/// A new def field is a compile error here until it is placed inside or
/// outside genome identity on purpose (I9).
#[test]
fn def_fields_are_exhaustively_accounted_for() {
    let CgpGraphBackendDef {
        compute_nodes: _,
        output_sinks: _,
        bundles: _,
    } = CgpGraphBackendDef::new_with_fixed_outputs();
    let GraphEdge {
        source: _,
        own_weight: _,
        role: _,
    } = GraphEdge::new(leaf(0), 0.0);
    let Bundle {
        source: _,
        wiring: _,
        scale: _,
        scale_learning: _,
        member_default: _,
    } = Bundle::new(
        RING_SOURCE,
        Wiring::Ring {
            kind: DirectedVoteKind::Move,
            offset: 0,
        },
    );
    let Membership {
        bundle: _,
        policy: _,
        credits: _,
    } = Membership {
        bundle: BundleId::new(0),
        policy: MemberPolicy::Static,
        credits: false,
    };
}

#[test]
fn a_graph_edge_is_forty_four_bytes() {
    assert_eq!(std::mem::size_of::<GraphEdge>(), 44);
}

/// `Bundle::new` builds the silent record: scale 0, both learning slots
/// absent (T25.F12 invariant 2).
#[test]
fn a_new_bundle_record_is_silent_without_learning() {
    let source = BundleSource::Sensor {
        ref_idx: 3,
        field_set: 0,
    };
    let wiring = Wiring::Ring {
        kind: DirectedVoteKind::Move,
        offset: 2,
    };
    let record = Bundle::new(source, wiring);
    assert_eq!(
        (
            record.scale(),
            record.scale_learning(),
            record.member_default()
        ),
        (0.0, None, None)
    );
    assert_eq!((record.source(), record.wiring()), (source, wiring));
}

const LEARNING_JSON: &str =
    r#"{"rule":"Oja","learning_rate":0.1,"weight_clamp":2.0,"lamarckian":true,"retention":0.75}"#;

/// A learning's `retention` is always written and required (T25.F09
/// invariant 1); the genome key is `learning` (T25.F12 invariant 1).
#[test]
fn retention_is_always_written_and_required() {
    let plastic =
        format!(r#"{{"source":{{"ComputeNode":0}},"own_weight":0.5,"learning":{LEARNING_JSON}}}"#);
    let edge: GraphEdge = serde_json::from_str(&plastic).unwrap();
    assert_eq!(edge.stored_learning().unwrap().retention, 0.75);
    assert_eq!(serde_json::to_string(&edge).unwrap(), plastic);
    let without = r#"{"source":{"ComputeNode":0},"own_weight":0.5,"learning":{"rule":"Oja","learning_rate":0.1,"weight_clamp":2.0,"lamarckian":true}}"#;
    assert!(serde_json::from_str::<GraphEdge>(without).is_err());
    let old_key = plastic.replace("\"learning\"", "\"plasticity\"");
    assert!(serde_json::from_str::<GraphEdge>(&old_key).is_err());
}

/// A bundle's slots round-trip and are omitted when absent; the retired
/// `inherit_scale` and `retention` keys are refused (T25.F12 invariant 2).
#[test]
fn bundle_slots_round_trip_and_the_retired_keys_are_refused() {
    let silent = r#"{"source":{"Sensor":{"ref_idx":0,"field_set":0}},"wiring":{"Ring":{"kind":"Move","offset":0}},"scale":0.0}"#;
    let record: Bundle = serde_json::from_str(silent).unwrap();
    assert_eq!(
        (record.scale_learning(), record.member_default()),
        (None, None)
    );
    assert_eq!(serde_json::to_string(&record).unwrap(), silent);
    let both = format!(
        r#"{{"source":{{"Sensor":{{"ref_idx":0,"field_set":0}}}},"wiring":{{"Ring":{{"kind":"Move","offset":0}}}},"scale":0.0,"scale_learning":{LEARNING_JSON},"member_default":{LEARNING_JSON}}}"#
    );
    let record: Bundle = serde_json::from_str(&both).unwrap();
    assert_eq!(record.scale_learning(), record.member_default());
    assert_eq!(record.slot(LearningSlot::Scale).unwrap().retention, 0.75);
    assert_eq!(serde_json::to_string(&record).unwrap(), both);
    for retired in [r#","inherit_scale":false}"#, r#","retention":1.0}"#] {
        let with = format!("{}{retired}", &silent[..silent.len() - 1]);
        assert!(serde_json::from_str::<Bundle>(&with).is_err(), "{with}");
    }
}

/// I1 (T25.F09): an edge retention outside `[0, 1]` or non-finite is out of
/// range; both ends are in range.
#[test]
fn plasticity_in_range_bounds_the_retention() {
    let config = Learning {
        rule: HebbianRule::Classic,
        learning_rate: 0.1,
        weight_clamp: 2.0,
        lamarckian: false,
        modulation: None,
        retention: 1.0,
    };
    for retention in [0.0, 0.5, 1.0] {
        assert!(Learning {
            retention,
            ..config
        }
        .in_range());
    }
    for retention in [-0.0001, 1.0001, f32::NAN, f32::INFINITY] {
        assert!(!Learning {
            retention,
            ..config
        }
        .in_range());
    }
}

/// The edge's `learning` key round-trips and is omitted when `None`
/// (T25.F06, T25.F12 invariant 1).
#[test]
fn edge_learning_round_trips_and_is_omitted_when_none() {
    let static_json = r#"{"source":{"ComputeNode":0},"own_weight":0.5}"#;
    let edge: GraphEdge = serde_json::from_str(static_json).unwrap();
    assert!(edge.stored_learning().is_none());
    assert_eq!(serde_json::to_string(&edge).unwrap(), static_json);

    let plastic_json = r#"{"source":{"ComputeNode":0},"own_weight":0.5,"learning":{"rule":"Oja","learning_rate":0.1,"weight_clamp":2.0,"lamarckian":true,"modulation":{"reward_source":"DamageDelta","trace_decay":0.75,"expectation_rate":0.25},"retention":1.0}}"#;
    let edge: GraphEdge = serde_json::from_str(plastic_json).unwrap();
    let plasticity = edge.stored_learning().expect("the key is read");
    assert_eq!(plasticity.rule, HebbianRule::Oja);
    assert!(plasticity.lamarckian);
    assert_eq!(
        plasticity.modulation.map(|m| m.expectation_rate),
        Some(0.25)
    );
    assert_eq!(serde_json::to_string(&edge).unwrap(), plastic_json);
    let without_rate = plastic_json.replace(r#","expectation_rate":0.25"#, "");
    assert!(
        serde_json::from_str::<GraphEdge>(&without_rate).is_err(),
        "the expectation rate is required"
    );
}

/// I1 (T31.F02 invariant 1): an expectation rate outside `[0, 1]` or
/// non-finite is out of range; both ends are in range.
#[test]
fn plasticity_in_range_bounds_the_expectation_rate() {
    let with_rate = |expectation_rate| Learning {
        rule: HebbianRule::Classic,
        learning_rate: 0.1,
        weight_clamp: 2.0,
        lamarckian: false,
        modulation: Some(crate::genome::RewardModulationConfig {
            reward_source: crate::contracts::OutcomeChannel::EnergyDelta,
            trace_decay: 0.5,
            expectation_rate,
        }),
        retention: 1.0,
    };
    for rate in [0.0, 1e-4, 0.5, 1.0] {
        assert!(with_rate(rate).in_range(), "{rate}");
    }
    for rate in [-0.0001, 1.0001, f32::NAN, f32::INFINITY] {
        assert!(!with_rate(rate).in_range(), "{rate}");
    }
}

/// A member's `policy` and `credits` are always written and required; a
/// lone edge cannot hold them nor a member `learning` (T25.F12 invariant 2).
#[test]
fn a_membership_writes_policy_and_credits_and_a_member_holds_no_lone_learning() {
    let member = format!(
        r#"{{"source":{{"InputLeaf":{{"ref_idx":0,"sub_idx":1}}}},"own_weight":0.0,"membership":{{"bundle":0,"policy":{{"Own":{LEARNING_JSON}}},"credits":true}}}}"#
    );
    let edge: GraphEdge = serde_json::from_str(&member).unwrap();
    let membership = edge.membership().unwrap();
    assert_eq!(membership.bundle, BundleId::new(0));
    assert!(membership.credits);
    assert_eq!(membership.policy.as_key(), "own");
    assert_eq!(edge.stored_learning(), membership.policy.stored());
    assert_eq!(serde_json::to_string(&edge).unwrap(), member);
    for policy in [r#""Inherit""#, r#""Static""#] {
        let json = format!(
            r#"{{"source":{{"InputLeaf":{{"ref_idx":0,"sub_idx":1}}}},"own_weight":0.0,"membership":{{"bundle":0,"policy":{policy},"credits":false}}}}"#
        );
        let edge: GraphEdge = serde_json::from_str(&json).unwrap();
        assert_eq!(edge.stored_learning(), None);
        assert_eq!(serde_json::to_string(&edge).unwrap(), json);
    }
    let without_credits = r#"{"source":{"InputLeaf":{"ref_idx":0,"sub_idx":1}},"own_weight":0.0,"membership":{"bundle":0,"policy":"Static"}}"#;
    assert!(serde_json::from_str::<GraphEdge>(without_credits).is_err());
    let both = format!(
        r#"{{"source":{{"InputLeaf":{{"ref_idx":0,"sub_idx":1}}}},"own_weight":0.0,"learning":{LEARNING_JSON},"membership":{{"bundle":0,"policy":"Static","credits":false}}}}"#
    );
    assert!(serde_json::from_str::<GraphEdge>(&both).is_err());
}

/// Bundle identity is the `BundleId` alone (R5): whatever its policy and
/// `credits`, a member is a member of its bundle.
#[test]
fn is_member_of_ignores_policy_and_credits() {
    let mut edge = GraphEdge::new(leaf(0), 0.0);
    edge.role = EdgeRole::Member(Membership {
        bundle: BundleId::new(2),
        policy: MemberPolicy::Inherit,
        credits: true,
    });
    assert!(edge.is_member_of(BundleId::new(2)));
    assert!(!edge.is_member_of(BundleId::new(1)));
}

#[test]
fn genome_json_uses_own_weight_and_rejects_unknown_keys() {
    let edge: GraphEdge =
        serde_json::from_str(r#"{"source":{"ComputeNode":0},"own_weight":0.5}"#).unwrap();
    assert_eq!(edge, GraphEdge::new(GraphSource::ComputeNode(0), 0.5));
    assert!(edge.membership().is_none());
    assert!(
        serde_json::from_str::<GraphEdge>(r#"{"source":{"ComputeNode":0},"weight":0.5}"#).is_err()
    );
    assert!(serde_json::from_str::<GraphEdge>(
        r#"{"source":{"ComputeNode":0},"own_weight":0.5,"extra":1}"#
    )
    .is_err());
    let def = CgpGraphBackendDef::new_with_fixed_outputs();
    let mut json = serde_json::to_value(&def).unwrap();
    json["unknown"] = serde_json::json!(1);
    assert!(serde_json::from_value::<CgpGraphBackendDef>(json).is_err());
    let mut json = serde_json::to_value(&def).unwrap();
    json["output_sinks"][0]["extra"] = serde_json::json!(1);
    assert!(serde_json::from_value::<CgpGraphBackendDef>(json).is_err());
}

#[test]
fn compose_is_scale_times_pattern_plus_own() {
    assert_eq!(compose(0.25, 0.5, 1.0), 0.75);
    assert_eq!(compose(-0.5, 2.0, 0.0), -0.5);
    // Pattern 1 is bitwise an ungrouped edge of weight `scale + own`.
    let (own, scale) = (0.1_f32, 0.2_f32);
    assert_eq!(compose(own, scale, 1.0).to_bits(), (scale + own).to_bits());
}

fn leaf(ref_idx: u16) -> GraphSource {
    GraphSource::InputLeaf {
        ref_idx,
        sub_idx: 0,
    }
}

fn plastic() -> Option<Learning> {
    Some(Learning {
        rule: HebbianRule::Classic,
        learning_rate: 0.1,
        weight_clamp: 5.0,
        lamarckian: true,
        modulation: None,
        retention: 1.0,
    })
}

/// A def beside the values a parent gave it and the inheritance mapping of
/// every edit since (T29.F01): what a child inherits after those edits.
/// Reads go to the def; each edit primitive the seed tests use is shadowed
/// to compose its returned mapping.
#[derive(Debug, Clone)]
struct Draft {
    def: CgpGraphBackendDef,
    parent: NodeSeeds,
    map: GraphMapping,
}

impl std::ops::Deref for Draft {
    type Target = CgpGraphBackendDef;
    fn deref(&self) -> &CgpGraphBackendDef {
        &self.def
    }
}

impl std::ops::DerefMut for Draft {
    fn deref_mut(&mut self) -> &mut CgpGraphBackendDef {
        &mut self.def
    }
}

impl Draft {
    /// `def` given `parent`'s values, before any edit.
    fn new(def: CgpGraphBackendDef, parent: NodeSeeds) -> Self {
        Self {
            def,
            parent,
            map: GraphMapping::Identity,
        }
    }

    fn then(&mut self, edit: GraphMapping) {
        self.map = edit.after(&self.map);
    }

    /// The values a child inherits after the edits so far.
    fn seeds(&self) -> NodeSeeds {
        self.map.apply(&self.parent)
    }

    fn value(&self, at: EdgeOccurrence) -> Option<f32> {
        self.seeds().get(&LearnableKey::Edge(at)).copied()
    }

    fn bundle_value(&self, id: BundleId) -> Option<f32> {
        self.seeds().get(&LearnableKey::Scale(id)).copied()
    }

    /// Whether any bundle scale is inherited.
    fn has_scale_seed(&self) -> bool {
        self.seeds()
            .keys()
            .any(|key| matches!(key, LearnableKey::Scale(_)))
    }

    /// The inherited value of every compute edge, one row per node.
    fn rows(&self) -> Vec<Vec<Option<f32>>> {
        (0..self.compute_nodes().len())
            .map(|i| {
                (0..self.compute_nodes()[i].inputs.len())
                    .map(|index| self.value(compute(i, index)))
                    .collect()
            })
            .collect()
    }

    fn retarget_edge(
        &mut self,
        at: EdgeOccurrence,
        source: GraphSource,
        refs: &[InputReference],
    ) -> EdgeEdit {
        let (edit, map) = self.def.retarget_edge(at, source, refs);
        self.then(map);
        edit
    }

    fn push_edge(&mut self, surface: EdgeSurface, edge: GraphEdge) {
        let map = self.def.push_edge(surface, edge);
        self.then(map);
    }

    fn remove_edge(&mut self, at: EdgeOccurrence) -> bool {
        let (removed, map) = self.def.remove_edge(at);
        self.then(map);
        removed
    }

    fn copy_edges(&mut self, from: usize, to: usize) {
        let map = self.def.copy_edges(from, to);
        self.then(map);
    }

    fn remove_compute_node(&mut self, idx: usize) {
        let map = self.def.remove_compute_node(idx);
        self.then(map);
    }

    fn insert_compute_node(&mut self, idx: usize, node: ComputeNode) {
        let map = self.def.insert_compute_node(idx, node);
        self.then(map);
    }

    fn append_compute_node(&mut self, node: ComputeNode) {
        let map = self.def.append_compute_node(node);
        self.then(map);
    }

    fn duplicate_compute_nodes(&mut self, sources: &[usize]) {
        let map = self.def.duplicate_compute_nodes(sources);
        self.then(map);
    }

    fn split_edge(
        &mut self,
        at: EdgeOccurrence,
        identity: ComputeNode,
        refs: &[InputReference],
    ) -> EdgeEdit {
        let (edit, map) = self.def.split_edge(at, identity, refs);
        self.then(map);
        edit
    }

    fn detach_at(&mut self, at: EdgeOccurrence, pattern: f32) -> (EdgeOccurrence, bool) {
        let (moved, removed, map) = self.def.detach_at(at, pattern);
        self.then(map);
        (moved, removed)
    }

    /// [`detach`] on the draft.
    fn detach(&mut self, at: EdgeOccurrence, refs: &[InputReference]) -> (EdgeOccurrence, bool) {
        let (moved, removed, map) = detach(&mut self.def, at, refs);
        self.then(map);
        (moved, removed)
    }

    fn relocate_bundle(&mut self, id: BundleId, wiring: Wiring) {
        let map = self.def.relocate_bundle(id, wiring);
        self.then(map);
    }

    fn set_weight(&mut self, at: EdgeOccurrence, weight: f32) {
        let map = self.def.edge_mut(at).set_weight(weight);
        self.then(map);
    }

    fn set_scale(&mut self, id: BundleId, scale: f32) {
        let map = self.def.bundle_mut(id).set_scale(scale);
        self.then(map);
    }
}

/// Two compute nodes (node 1 reads node 0) and one wired sink, its compute
/// edges given one value each.
fn seeded() -> Draft {
    let mut def = CgpGraphBackendDef::new_with_fixed_outputs().with_compute_nodes(vec![
        plastic_node(
            ComputeNodeKind::Add,
            vec![GraphEdge::new(leaf(0), 0.5), GraphEdge::new(leaf(1), 0.25)],
            plastic(),
        ),
        plastic_node(
            ComputeNodeKind::Add,
            vec![GraphEdge::new(GraphSource::ComputeNode(0), 1.5)],
            plastic(),
        ),
    ]);
    def.push_edge(
        EdgeSurface::SinkInput(0),
        GraphEdge::new(GraphSource::ComputeNode(1), 1.0),
    );
    let parent = [
        (compute(0, 0), 1.0),
        (compute(0, 1), 2.0),
        (compute(1, 0), 3.0),
    ]
    .into_iter()
    .map(|(at, value)| (LearnableKey::Edge(at), value))
    .collect();
    Draft::new(def, parent)
}

fn compute(node: usize, index: usize) -> EdgeOccurrence {
    EdgeOccurrence::new(EdgeSurface::ComputeInput(node), index)
}

#[test]
fn the_json_and_debug_text_of_a_def_name_own_weight_and_print_bundles() {
    let def = CgpGraphBackendDef::new_with_fixed_outputs()
        .with_compute_nodes(vec![ComputeNode::new(
            ComputeNodeKind::Add,
            vec![GraphEdge::new(GraphSource::ComputeNode(0), 0.5)],
        )])
        .with_sink_inputs(
            OutputSinkKind::CustomOutput(0),
            vec![GraphEdge::new(leaf(1), 1.0)],
        );
    let json = serde_json::to_string(&def).unwrap();
    assert!(json.starts_with(
        r#"{"compute_nodes":[{"kind":"Add","inputs":[{"source":{"ComputeNode":0},"own_weight":0.5}]}],"output_sinks":[{"kind":{"CustomOutput":0},"inputs":[{"source":{"InputLeaf":{"ref_idx":1,"sub_idx":0}},"own_weight":1.0}]},{"kind":{"CustomOutput":1},"inputs":[]},"#
    ));
    assert!(json.ends_with(r#"{"kind":{"WriteSignal":7},"inputs":[]}]}"#));
    let debug = format!("{def:?}");
    assert!(debug.starts_with(
        "CgpGraphBackendDef { compute_nodes: [ComputeNode { kind: Add, inputs: \
         [GraphEdge { source: ComputeNode(0), own_weight: 0.5, role: Lone(None) }] }], \
         output_sinks: [OutputSink { kind: CustomOutput(0), inputs: \
         [GraphEdge { source: InputLeaf { ref_idx: 1, sub_idx: 0 }, own_weight: 1.0, \
         role: Lone(None) }] }, OutputSink { kind: CustomOutput(1), inputs: [] }, "
    ));
    assert!(debug.ends_with("OutputSink { kind: WriteSignal(7), inputs: [] }], bundles: [] }"));
}

#[test]
fn a_same_source_set_keeps_the_seed_and_a_changed_one_clears_it() {
    let mut def = seeded();
    def.retarget_edge(compute(0, 0), leaf(0), &[]);
    assert_eq!(def.rows()[0], vec![Some(1.0), Some(2.0)]);
    def.retarget_edge(compute(0, 0), leaf(5), &[]);
    assert_eq!(def.rows()[0], vec![None, Some(2.0)]);
    def.set_weight(compute(0, 1), 0.25);
    assert_eq!(def.rows()[0], vec![None, None]);
    // Sink edges carry no seeds.
    let sink = EdgeOccurrence::new(EdgeSurface::SinkInput(0), 0);
    def.set_weight(sink, 2.0);
    assert_eq!(def.edge_at(sink).own_weight(), 2.0);
    assert_eq!(def.rows()[1], vec![Some(3.0)]);
}

#[test]
fn edge_primitives_keep_rows_aligned_with_their_edges() {
    let mut def = seeded();
    def.push_edge(EdgeSurface::ComputeInput(1), GraphEdge::new(leaf(2), 1.0));
    assert_eq!(def.rows()[1], vec![Some(3.0), None]);
    def.remove_edge(compute(0, 0));
    assert_eq!(def.rows()[0], vec![Some(2.0)]);
    def.copy_edges(0, 1);
    assert_eq!(def.rows()[1], vec![Some(3.0), None, Some(2.0)]);
    assert_eq!(
        def.compute_nodes()[1].inputs[2],
        def.compute_nodes()[0].inputs[0]
    );
    def.push_edge(EdgeSurface::SinkInput(3), GraphEdge::new(leaf(2), 1.0));
    assert_eq!(def.rows().len(), 2);
}

#[test]
fn node_primitives_apply_the_seed_rules_of_the_sites_they_replace() {
    // Remove: the reader of the removed node loses its seed.
    let mut removed = seeded();
    removed.remove_compute_node(0);
    assert_eq!(removed.rows(), vec![vec![None]]);
    assert_eq!(
        removed.compute_nodes()[0].inputs[0].source(),
        GraphSource::ComputeNode(u16::MAX)
    );
    // Insert and append: a row of no values sized to the node.
    let mut inserted = seeded();
    inserted.insert_compute_node(
        1,
        ComputeNode::new(ComputeNodeKind::Add, vec![GraphEdge::new(leaf(3), 1.0)]),
    );
    assert_eq!(inserted.rows()[1], vec![None]);
    assert_eq!(
        inserted.compute_nodes()[2].inputs[0].source(),
        GraphSource::ComputeNode(0)
    );
    inserted.append_compute_node(ComputeNode::new(ComputeNodeKind::Add, Vec::new()));
    assert_eq!(inserted.rows().len(), 4);
    // Duplicate: the copy's row is its original's.
    let mut duplicated = seeded();
    duplicated.duplicate_compute_nodes(&[0]);
    assert_eq!(duplicated.rows()[1], duplicated.rows()[0]);
    // Kind and plasticity writes leave the seeds alone.
    let mut rewritten = seeded();
    rewritten.set_compute_kind(0, ComputeNodeKind::Tanh);
    set_surface_plasticity(&mut rewritten, EdgeSurface::ComputeInput(1), None);
    assert_eq!(rewritten.rows(), seeded().rows());
}

#[test]
fn a_split_keeps_the_consumers_seed_and_starts_the_identity_edge_without_one() {
    let identity = || ComputeNode::new(ComputeNodeKind::Add, Vec::new());
    // Compute consumer: the identity node is inserted at the consumer's index.
    let mut def = seeded();
    let edit = def.split_edge(compute(1, 0), identity(), &[]);
    assert_eq!(
        edit,
        EdgeEdit::in_place(compute(2, 0)),
        "the consumer moved"
    );
    assert_eq!(
        def.rows(),
        vec![vec![Some(1.0), Some(2.0)], vec![None], vec![Some(3.0)]]
    );
    assert_eq!(
        def.compute_nodes()[1].inputs[0],
        GraphEdge::new(GraphSource::ComputeNode(0), 1.0)
    );
    // The consumer keeps its weight and learning attributes; the identity
    // edge is static (T25.F06 invariant 10).
    let consumer = def.compute_nodes()[2].inputs[0];
    assert_eq!(
        (
            consumer.source(),
            consumer.own_weight(),
            consumer.stored_learning()
        ),
        (GraphSource::ComputeNode(1), 1.5, plastic())
    );
    // A later input of the consumer: the returned occurrence addresses it.
    let mut def = seeded();
    let edit = def.split_edge(compute(0, 1), identity(), &[]);
    assert_eq!(edit, EdgeEdit::in_place(compute(1, 1)));
    let split = def.def.edge_at(edit.occurrence);
    assert_eq!(
        (split.source(), split.own_weight()),
        (GraphSource::ComputeNode(0), 0.25)
    );
    // Sink consumer: the identity node is appended.
    let mut def = seeded();
    def.split_edge(
        EdgeOccurrence::new(EdgeSurface::SinkInput(0), 0),
        identity(),
        &[],
    );
    assert_eq!(def.rows()[2], vec![None]);
    assert_eq!(
        def.output_sinks()[0].inputs[0].source(),
        GraphSource::ComputeNode(2)
    );
}

#[test]
fn redirected_leaf_reads_change_no_seed() {
    let mut def = seeded();
    def.redirect_leaf_reads(|ref_idx, _| (ref_idx == 1).then_some(u16::MAX));
    assert_eq!(def.compute_nodes()[0].inputs[1].source(), leaf(u16::MAX));
    assert_eq!(def.compute_nodes()[0].inputs[0].source(), leaf(0));
    assert_eq!(def.rows(), seeded().rows());
}

fn source_strategy() -> impl Strategy<Value = GraphSource> {
    prop_oneof![
        (0u16..8, 0u16..8)
            .prop_map(|(ref_idx, sub_idx)| GraphSource::InputLeaf { ref_idx, sub_idx }),
        (0u8..16, any::<bool>())
            .prop_map(|(slot, previous)| GraphSource::SharedMemory { slot, previous }),
        (0u16..6).prop_map(GraphSource::ComputeNode),
    ]
}

fn edges_strategy() -> impl Strategy<Value = Vec<GraphEdge>> {
    prop::collection::vec(
        (source_strategy(), -4.0f32..4.0)
            .prop_map(|(source, weight)| GraphEdge::new(source, weight)),
        0..4,
    )
}

fn def_strategy() -> impl Strategy<Value = CgpGraphBackendDef> {
    (
        prop::collection::vec((edges_strategy(), any::<bool>()), 0..5),
        prop::collection::vec((0u8..24, edges_strategy()), 0..4),
    )
        .prop_map(|(nodes, sinks)| {
            sinks
                .into_iter()
                .fold(
                    CgpGraphBackendDef::new_with_fixed_outputs(),
                    |def, (slot, inputs)| {
                        def.with_sink_inputs(OutputSinkKind::CustomOutput(slot), inputs)
                    },
                )
                .with_compute_nodes(
                    nodes
                        .into_iter()
                        .map(|(inputs, learns)| {
                            plastic_node(
                                ComputeNodeKind::Add,
                                inputs,
                                learns.then(plastic).flatten(),
                            )
                        })
                        .collect(),
                )
        })
}

proptest! {
    /// JSON round-trips a def to an equal def with the same `Debug` text.
    #[test]
    fn serde_round_trip_preserves_identity(def in def_strategy()) {
        let json = serde_json::to_string(&def).unwrap();
        let decoded: CgpGraphBackendDef = serde_json::from_str(&json).unwrap();
        prop_assert_eq!(&decoded, &def);
        prop_assert_eq!(format!("{decoded:?}"), format!("{def:?}"));
    }

    /// The canonical enumeration visits every edge once, compute inputs in
    /// node order then sink inputs in catalog order, matching `edges()`.
    #[test]
    fn edge_sites_enumerate_every_edge_in_canonical_order(def in def_strategy()) {
        let sites: Vec<GraphEdge> = def.edge_sites().map(|site| *def.edge_at(site)).collect();
        let edges: Vec<GraphEdge> = def.edges().copied().collect();
        prop_assert_eq!(sites, edges);
        let compute_edges: usize = def.compute_nodes().iter().map(|node| node.inputs.len()).sum();
        prop_assert!(def
            .edge_sites()
            .take(compute_edges)
            .all(|site| matches!(site.surface, EdgeSurface::ComputeInput(_))));
    }
}

// ── Edge bundles (T25.F03) ───────────────────────────────────────────────────

const RING: u16 = 1;

fn ring_refs() -> Vec<InputReference> {
    vec![
        InputReference::ActionVotes,
        InputReference::World(crate::contracts::WorldInputKey::NeighborBarrierRing),
    ]
}

/// The ring sensor's one field set, the source of every ring fixture.
const RING_SOURCE: BundleSource = BundleSource::Sensor {
    ref_idx: RING,
    field_set: 0,
};

/// A `Ring` wiring into `kind` at `offset`.
fn ring_wiring(kind: DirectedVoteKind, offset: u8) -> Wiring {
    Wiring::Ring { kind, offset }
}

fn vote_sink(kind: DirectedVoteKind, d: u8) -> usize {
    OutputSinkKind::ActionVote(kind.sink(d)).catalog_index()
}

fn sink_occurrence(sink: usize, index: usize) -> EdgeOccurrence {
    EdgeOccurrence::new(EdgeSurface::SinkInput(sink), index)
}

/// A full catalog with an independent edge on `Move(0)` and a bundle.
fn grouped(kind: DirectedVoteKind, offset: u8) -> (CgpGraphBackendDef, BundleId) {
    let mut def = CgpGraphBackendDef::new_with_fixed_outputs();
    def.push_edge(
        EdgeSurface::SinkInput(vote_sink(DirectedVoteKind::Move, 0)),
        GraphEdge::new(leaf(0), 0.5),
    );
    let id = def.add_ring_bundle(RING, kind, offset);
    (def, id)
}

fn bundle_strategy() -> impl Strategy<Value = (usize, u8, f32, Vec<f32>)> {
    (
        0usize..3,
        0u8..8,
        -4.0f32..4.0,
        prop::collection::vec(-4.0f32..4.0, 8),
    )
}

/// Set a bundle's scale and each member's correction (in member order).
fn weigh(def: &mut CgpGraphBackendDef, id: BundleId, scale: f32, corrections: &[f32]) {
    def.bundle_mut(id).set_scale(scale);
    let members: Vec<_> = def.members(id).collect();
    for (occurrence, &own) in members.into_iter().zip(corrections) {
        def.edge_mut(occurrence).set_weight(own);
    }
}

/// The sink half of the canonical edge sites: every sink edge in catalog
/// then edge order.
fn sink_edge_sites(def: &CgpGraphBackendDef) -> Vec<EdgeOccurrence> {
    def.edge_sites()
        .filter(|site| matches!(site.surface, EdgeSurface::SinkInput(_)))
        .collect()
}

proptest! {
    /// The flat runtime weight table (T33.F02) is, bit for bit, the
    /// concatenation in catalog order of `edge_weight` over each sink's
    /// edges, and entry `i` is the genomic weight of the `i`-th sink edge
    /// site, over random independent wirings with up to two ring bundles.
    #[test]
    fn the_flat_weight_table_concatenates_each_sinks_edge_weights_in_catalog_order(
        base in def_strategy(),
        bundles in prop::collection::vec(bundle_strategy(), 0..3),
    ) {
        let mut def = base;
        for (kind, offset, scale, corrections) in bundles {
            let id = def.add_ring_bundle(RING, DirectedVoteKind::ALL[kind], offset);
            weigh(&mut def, id, scale, &corrections);
        }
        let refs = ring_refs();
        let bits = |weights: &[f32]| -> Vec<u32> { weights.iter().map(|w| w.to_bits()).collect() };
        let concatenated: Vec<f32> = def
            .output_sinks()
            .iter()
            .flat_map(|sink| {
                sink.inputs
                    .iter()
                    .map(|edge| def.edge_weight(edge, sink.kind, &refs))
                    .collect::<Vec<_>>()
            })
            .collect();
        let table = def.sink_weight_table(&refs);
        prop_assert_eq!(bits(&table), bits(&concatenated));
        let by_site: Vec<f32> = sink_edge_sites(&def)
            .into_iter()
            .map(|site| def.genomic_weight(site, &refs))
            .collect();
        prop_assert_eq!(bits(&table), bits(&by_site));
    }
}

#[test]
fn a_new_ring_bundle_is_eight_silent_members_on_its_rotated_sinks() {
    let (def, id) = grouped(DirectedVoteKind::Reproduce, 3);
    assert_eq!(def.bundles().len(), 1);
    assert_eq!(def.bundles()[0].scale(), 0.0);
    let members: Vec<_> = def.members(id).collect();
    assert_eq!(members.len(), 8);
    for occurrence in members {
        let edge = def.edge_at(occurrence);
        assert_eq!(edge.own_weight(), 0.0);
        let GraphSource::InputLeaf { ref_idx, sub_idx } = edge.source() else {
            panic!("a ring member reads a leaf");
        };
        assert_eq!(ref_idx, RING);
        let d = ((sub_idx + 3) % 8) as u8;
        assert_eq!(
            occurrence.surface,
            EdgeSurface::SinkInput(vote_sink(DirectedVoteKind::Reproduce, d))
        );
        assert_eq!(def.genomic_weight(occurrence, &ring_refs()), 0.0);
    }
}

#[test]
fn push_edge_inserts_an_independent_edge_before_the_first_member() {
    let (mut def, id) = grouped(DirectedVoteKind::Move, 0);
    let sink = vote_sink(DirectedVoteKind::Move, 0);
    def.push_edge(EdgeSurface::SinkInput(sink), GraphEdge::new(leaf(5), 0.25));
    let inputs = &def.output_sinks()[sink].inputs;
    assert_eq!(inputs.len(), 3);
    assert_eq!(inputs[0].source(), leaf(0));
    assert_eq!(inputs[1].source(), leaf(5));
    assert_eq!(
        inputs[2].membership(),
        Some(Membership {
            bundle: id,
            policy: MemberPolicy::Static,
            credits: false
        })
    );
}

#[test]
fn remove_bundle_leaves_no_member_and_renumbers_higher_bundles() {
    let mut def = CgpGraphBackendDef::new_with_fixed_outputs();
    let first = def.add_ring_bundle(RING, DirectedVoteKind::Move, 0);
    let second = def.add_ring_bundle(RING, DirectedVoteKind::StealEnergy, 2);
    let third = def.add_ring_bundle(RING, DirectedVoteKind::Move, 5);
    assert_eq!(def.remove_bundle(second).0, 8);
    assert_eq!(def.bundles().len(), 2);
    assert!(def.edges().all(|edge| edge.membership()
        != Some(Membership {
            bundle: third,
            policy: MemberPolicy::Static,
            credits: false
        })));
    // The third bundle is now `BundleId(1)`, its members with it.
    let renumbered = BundleId::new(1);
    assert_eq!(
        def.bundles()[1]
            .wiring()
            .offset()
            .expect("a geometric bundle"),
        5
    );
    assert_eq!(def.members(renumbered).count(), 8);
    assert_eq!(def.members(first).count(), 8);
    assert!(def.check_local_invariants().is_ok());
}

#[test]
fn a_last_member_removed_or_detached_removes_its_bundle() {
    let (mut def, id) = grouped(DirectedVoteKind::Move, 0);
    for _ in 0..7 {
        let occurrence = def.members(id).next().unwrap();
        def.remove_edge(occurrence);
        assert_eq!(def.bundles().len(), 1);
    }
    let last = def.members(id).next().unwrap();
    let (_, removed, _) = detach(&mut def, last, &ring_refs());
    assert!(removed);
    assert!(def.bundles().is_empty());
    assert!(def.edges().all(|edge| edge.membership().is_none()));

    let (mut def, id) = grouped(DirectedVoteKind::Move, 0);
    for _ in 0..7 {
        let occurrence = def.members(id).next().unwrap();
        def.remove_edge(occurrence);
    }
    let last = def.members(id).next().unwrap();
    def.remove_edge(last);
    assert!(def.bundles().is_empty());
}

#[test]
fn detaching_a_later_bundles_member_ahead_of_another_member_keeps_the_edit_on_the_detached_edge() {
    let mut def = CgpGraphBackendDef::new_with_fixed_outputs();
    let first = def.add_ring_bundle(RING, DirectedVoteKind::Move, 0);
    let second = def.add_ring_bundle(RING, DirectedVoteKind::Move, 0);
    weigh(&mut def, second, 0.5, &[0.25; 8]);
    let sink = vote_sink(DirectedVoteKind::Move, 0);
    // The sink holds the first bundle's member, then the second's.
    let later = sink_occurrence(sink, 1);
    assert_eq!(
        def.edge_at(later).membership(),
        Some(Membership {
            bundle: second,
            policy: MemberPolicy::Static,
            credits: false
        })
    );
    let (moved, removed, _) = detach(&mut def, later, &ring_refs());
    assert!(!removed);
    assert_eq!(moved, sink_occurrence(sink, 0));
    def.retarget_edge(moved, leaf(9), &[]);
    let edge = def.edge_at(moved);
    assert_eq!(
        (edge.source(), edge.own_weight(), edge.membership()),
        (leaf(9), 0.75, None)
    );
    assert_eq!(
        def.edge_at(sink_occurrence(sink, 1)).membership(),
        Some(Membership {
            bundle: first,
            policy: MemberPolicy::Static,
            credits: false
        })
    );
    assert_eq!(def.members(second).count(), 7);
}

/// The container's retarget detaches a member itself (T29.F01 A12): the
/// edge leaves its bundle at its genomic weight and then reads the new
/// source, exactly as a detach followed by a source write; a same-source
/// retarget of a member changes nothing.
#[test]
fn retargeting_a_member_detaches_it_inside_the_container_and_a_same_source_one_is_a_no_op() {
    let mut def = CgpGraphBackendDef::new_with_fixed_outputs();
    let first = def.add_ring_bundle(RING, DirectedVoteKind::Move, 0);
    let second = def.add_ring_bundle(RING, DirectedVoteKind::Move, 0);
    weigh(&mut def, second, 0.5, &[0.25; 8]);
    let sink = vote_sink(DirectedVoteKind::Move, 0);
    let later = sink_occurrence(sink, 1);
    let unchanged = def.clone();
    let same = def.edge_at(later).source();
    assert_eq!(
        def.retarget_edge(later, same, &ring_refs()).0,
        EdgeEdit::in_place(later)
    );
    assert_eq!(def, unchanged);
    let mut want = def.clone();
    let (moved, removed, _) = detach(&mut want, later, &ring_refs());
    want.edit_edge(moved, |edge| edge.source = leaf(9));
    let (edit, _) = def.retarget_edge(later, leaf(9), &ring_refs());
    assert_eq!(
        edit,
        EdgeEdit {
            occurrence: moved,
            detached: Some(removed)
        }
    );
    assert_eq!(def, want);
    assert_eq!(def.edge_at(moved).membership(), None);
    assert_eq!(def.members(first).count(), 8);
}

/// The container's split detaches a member itself (T29.F01 A12) and then
/// splits the detached edge, as a detach followed by the split did.
#[test]
fn splitting_a_member_detaches_it_inside_the_container() {
    let identity = || ComputeNode::new(ComputeNodeKind::Add, Vec::new());
    let mut def = CgpGraphBackendDef::new_with_fixed_outputs();
    let bundle = def.add_ring_bundle(RING, DirectedVoteKind::Move, 0);
    weigh(&mut def, bundle, 0.5, &[0.25; 8]);
    let member = def.members(bundle).next().unwrap();
    let mut want = def.clone();
    let (moved, removed, _) = detach(&mut want, member, &ring_refs());
    want.split_edge(moved, identity(), &[]);
    let (edit, _) = def.split_edge(member, identity(), &ring_refs());
    assert_eq!(
        edit,
        EdgeEdit {
            occurrence: moved,
            detached: Some(removed)
        }
    );
    assert_eq!(def, want);
    assert_eq!(
        def.edge_at(moved).source(),
        GraphSource::ComputeNode(0),
        "the detached edge reads the appended identity node"
    );
}

/// `plans` depends on the set's geometry alone (T25.F11 invariant 5): a
/// `Plain` set one plan per vote sink, a ring or pair set every kind by
/// eight offsets.
#[test]
fn plans_follow_the_set_geometry() {
    use crate::contracts::FieldSet;
    let plain = FieldSet::Plain { width: 3 };
    let pair = FieldSet::Pair(pair_layout());
    assert_eq!(plans(&plain).len(), VoteSink::all().count());
    assert_eq!(plans(&FieldSet::Ring).len(), 6 * 8);
    assert_eq!(plans(&pair).len(), 6 * 8);
    // Kinds in `ALL` order, offsets ascending.
    assert_eq!(
        plans(&FieldSet::Ring)[..9],
        (0..8)
            .map(|offset| ring_wiring(DirectedVoteKind::Move, offset))
            .chain([ring_wiring(DirectedVoteKind::Reproduce, 0)])
            .collect::<Vec<_>>()[..]
    );
}

/// `add_bundle` refuses an inadmissible wiring and a full table, writing
/// nothing (T25.F11 invariant 5).
#[test]
fn add_bundle_refuses_an_inadmissible_wiring_or_a_full_table() {
    use crate::contracts::FieldSet;
    use crate::genome::cgp::BundleBirth;
    let birth = |wiring| BundleBirth {
        field_set: 0,
        wiring,
        scale: 0.0,
    };
    let mut def = CgpGraphBackendDef::new_with_fixed_outputs();
    let before = def.clone();
    let plain = Wiring::Plain {
        sink: VoteSink::Eat,
    };
    assert_eq!(
        def.add_bundle(RING_SOURCE, FieldSet::Ring, birth(plain)),
        Err(NodeEditError::Inadmissible)
    );
    assert_eq!(
        def.add_bundle(
            RING_SOURCE,
            FieldSet::Ring,
            birth(ring_wiring(DirectedVoteKind::Move, 8))
        ),
        Err(NodeEditError::Inadmissible)
    );
    assert_eq!(def, before);
    def.exhaust_bundle_capacity();
    let full = def.clone();
    assert_eq!(
        def.add_bundle(
            RING_SOURCE,
            FieldSet::Ring,
            birth(ring_wiring(DirectedVoteKind::Move, 0))
        ),
        Err(NodeEditError::BundleCapacity)
    );
    assert_eq!(def, full);
}

#[test]
fn validate_graph_rejects_each_broken_invariant() {
    let node = |def: CgpGraphBackendDef, input_refs: Vec<InputReference>| {
        NodeGenome::new(
            crate::contracts::NodeId(0),
            input_refs,
            BackendDef::Graph(def),
            Vec::new(),
        )
    };
    let (def, _) = grouped(DirectedVoteKind::Move, 1);
    assert_eq!(validate_graph(&node(def.clone(), ring_refs())), Ok(()));
    // A sensor source whose set does not resolve to the wiring's geometry.
    assert_eq!(
        validate_graph(&node(def.clone(), vec![InputReference::ActionVotes; 2])),
        Err(GraphInvariantViolation::ShapeReference)
    );
    // I6: a record without members.
    let mut empty = def.clone();
    empty.bundles.push(empty.bundles[0]);
    assert_eq!(
        validate_graph(&node(empty, ring_refs())),
        Err(GraphInvariantViolation::EmptyBundle)
    );
    // I7: offset out of range.
    let mut offset = def.clone();
    offset.bundles[0].wiring = ring_wiring(DirectedVoteKind::Move, 8);
    assert_eq!(
        offset.check_local_invariants(),
        Err(GraphInvariantViolation::OffsetOutOfRange)
    );
    // I1 on both slots and on an `Own` override (T25.F12 invariant 2): a
    // retention outside [0, 1] or non-finite; 0 is in range.
    let learning = plastic().unwrap();
    for retention in [-0.5, 1.5, f32::NAN] {
        let bad = Learning {
            retention,
            ..learning
        };
        for slot in LearningSlot::ALL {
            let mut out = def.clone();
            match slot {
                LearningSlot::Scale => out.bundles[0].scale_learning = Some(bad),
                LearningSlot::MemberDefault => out.bundles[0].member_default = Some(bad),
            }
            assert_eq!(
                out.check_local_invariants(),
                Err(GraphInvariantViolation::PlasticityOutOfRange)
            );
        }
        let mut out = def.clone();
        let member = out.members(BundleId::new(0)).next().unwrap();
        out.edit_edge(member, |edge| {
            if let EdgeRole::Member(membership) = &mut edge.role {
                membership.policy = MemberPolicy::Own(bad);
            }
        });
        assert_eq!(
            out.check_local_invariants(),
            Err(GraphInvariantViolation::PlasticityOutOfRange)
        );
    }
    let mut zero = def.clone();
    zero.bundle_mut(BundleId::new(0)).set_slot(
        LearningSlot::Scale,
        Some(Learning {
            retention: 0.0,
            ..learning
        }),
    );
    assert_eq!(zero.check_local_invariants(), Ok(()));
    // I4: a `Ring` member on a direction its offset does not map its cell
    // to (record and edge only, so the local check).
    let mut shifted = def.clone();
    shifted.bundles[0].wiring = ring_wiring(DirectedVoteKind::Move, 2);
    assert_eq!(
        shifted.check_local_invariants(),
        Err(GraphInvariantViolation::MemberShape)
    );
    // I10: an independent edge after a member.
    let mut order = def.clone();
    let sink = vote_sink(DirectedVoteKind::Move, 1);
    order
        .output_sinks
        .edit(sink, |inputs| inputs.push(GraphEdge::new(leaf(3), 1.0)));
    assert_eq!(
        order.check_local_invariants(),
        Err(GraphInvariantViolation::SinkOrder)
    );
    // I2: a compute-input member.
    let member = *def.edge_at(def.members(BundleId::new(0)).next().unwrap());
    let compute = def
        .clone()
        .with_compute_nodes(vec![ComputeNode::new(ComputeNodeKind::Add, vec![member])]);
    assert_eq!(
        compute.check_local_invariants(),
        Err(GraphInvariantViolation::MemberOnComputeInput)
    );
    // I3: a membership naming no bundle.
    let mut dangling = def;
    for sink in dangling.output_sinks.records_mut() {
        for edge in &mut sink.inputs.0 {
            if edge.membership().is_some() {
                edge.role = EdgeRole::Member(Membership {
                    bundle: BundleId::new(4),
                    policy: MemberPolicy::Static,
                    credits: false,
                });
            }
        }
    }
    assert_eq!(
        dangling.check_local_invariants(),
        Err(GraphInvariantViolation::BundleIdOutOfRange)
    );
}

/// `u16::MAX` bundle records are the most a def may hold; one more is
/// `TooManyBundles`. Records without members fail only later, as `EmptyBundle`.
#[test]
fn the_bundle_count_limit_is_u16_max_records() {
    let mut def = CgpGraphBackendDef::new_with_fixed_outputs();
    let record = Bundle::new(RING_SOURCE, ring_wiring(DirectedVoteKind::Move, 0));
    def.bundles = vec![record; usize::from(u16::MAX)];
    assert_eq!(
        def.check_local_invariants(),
        Err(GraphInvariantViolation::EmptyBundle)
    );
    def.bundles.push(record);
    assert_eq!(
        def.check_local_invariants(),
        Err(GraphInvariantViolation::TooManyBundles)
    );
}

/// A member reading ring channel 8 is out of shape even though its
/// direction wraps onto the sink of channel 0.
#[test]
fn a_member_reading_channel_eight_is_out_of_shape() {
    let (mut def, _) = grouped(DirectedVoteKind::Move, 3);
    let edge = def
        .output_sinks
        .records_mut()
        .flat_map(|sink| sink.inputs.0.iter_mut())
        .find(|edge| {
            edge.membership().is_some()
                && edge.source
                    == GraphSource::InputLeaf {
                        ref_idx: RING,
                        sub_idx: 0,
                    }
        })
        .expect("the bundle's channel-0 member");
    edge.source = GraphSource::InputLeaf {
        ref_idx: RING,
        sub_idx: 8,
    };
    assert_eq!(
        def.check_local_invariants(),
        Err(GraphInvariantViolation::MemberShape)
    );
}

/// A bundle-touching primitive checks the local invariants of a def with
/// bundles at its exit in debug builds.
#[test]
#[should_panic(expected = "graph invariant violated")]
fn a_primitive_on_a_broken_grouped_def_is_a_debug_assertion() {
    let (mut def, _) = grouped(DirectedVoteKind::Move, 1);
    def.bundles[0].wiring = ring_wiring(DirectedVoteKind::Move, 2);
    def.push_edge(
        EdgeSurface::SinkInput(vote_sink(DirectedVoteKind::Move, 0)),
        GraphEdge::new(leaf(0), 0.25),
    );
}

#[test]
fn a_grouped_def_round_trips_json_and_identity_both_ways() {
    let (mut def, id) = grouped(DirectedVoteKind::StealEnergy, 6);
    weigh(&mut def, id, -0.5, &[0.125; 8]);
    let json = serde_json::to_string(&def).unwrap();
    assert!(json.contains("\"bundles\"") && json.contains("\"membership\""));
    let decoded: CgpGraphBackendDef = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, def);
    assert_eq!(format!("{decoded:?}"), format!("{def:?}"));
    // Every heritable field reaches identity: a changed scale, offset,
    // correction or membership is a different def, in `PartialEq`, `Debug`
    // and JSON alike.
    let mut scaled = def.clone();
    scaled.bundle_mut(id).set_scale(0.5);
    let mut moved = def.clone();
    moved.relocate_bundle(id, ring_wiring(DirectedVoteKind::StealEnergy, 5));
    let mut corrected = def.clone();
    let first = corrected.members(id).next().unwrap();
    corrected.edge_mut(first).set_weight(1.0);
    let mut detached = def.clone();
    detach(&mut detached, first, &ring_refs());
    for other in [scaled, moved, corrected, detached] {
        assert_ne!(other, def);
        assert_ne!(format!("{other:?}"), format!("{def:?}"));
        assert_ne!(serde_json::to_string(&other).unwrap(), json);
    }
    // An ungrouped def omits both keys and prints `bundles: []`.
    let plain = CgpGraphBackendDef::new_with_fixed_outputs();
    let json = serde_json::to_string(&plain).unwrap();
    assert!(!json.contains("bundles") && !json.contains("membership"));
    assert!(format!("{plain:?}").ends_with("bundles: [] }"));
}

proptest! {
    /// Detach rewrites a member as the ungrouped edge of its genomic weight,
    /// bitwise, whatever the scale and correction.
    #[test]
    fn detach_preserves_genomic_weight_bitwise(
        (kind, offset, scale, corrections) in bundle_strategy(),
        pick in 0usize..8,
    ) {
        let (mut def, id) = grouped(DirectedVoteKind::ALL[kind], offset);
        weigh(&mut def, id, scale, &corrections);
        let refs = ring_refs();
        let occurrence = def.members(id).nth(pick).unwrap();
        let before = def.genomic_weight(occurrence, &refs);
        let source = def.edge_at(occurrence).source();
        let (moved, _, _) = detach(&mut def, occurrence, &refs);
        let edge = def.edge_at(moved);
        prop_assert_eq!(edge.membership(), None);
        prop_assert_eq!(edge.source(), source);
        prop_assert_eq!(edge.own_weight().to_bits(), before.to_bits());
        prop_assert_eq!(def.genomic_weight(moved, &refs).to_bits(), before.to_bits());
        prop_assert!(def.check_local_invariants().is_ok());
    }

    /// A shift or kind retarget followed by its inverse returns an equal def
    /// under I10.
    #[test]
    fn shift_then_unshift_is_identity(
        (kind, offset, scale, corrections) in bundle_strategy(),
        step in 1u8..8,
        other_kind in 0usize..3,
        second in any::<bool>(),
    ) {
        let (mut def, id) = grouped(DirectedVoteKind::ALL[kind], offset);
        if second {
            def.add_ring_bundle(RING, DirectedVoteKind::ALL[other_kind], (offset + 3) % 8);
        }
        weigh(&mut def, id, scale, &corrections);
        let original = def.clone();
        def.relocate_bundle(id, ring_wiring(DirectedVoteKind::ALL[other_kind], (offset + step) % 8));
        prop_assert!(def.check_local_invariants().is_ok());
        def.relocate_bundle(id, ring_wiring(DirectedVoteKind::ALL[kind], offset));
        prop_assert_eq!(&def, &original);
        prop_assert_eq!(format!("{def:?}"), format!("{original:?}"));
    }

    /// A `Ring` member weighs `scale + own` bitwise (pattern 1).
    #[test]
    fn a_ring_member_weighs_scale_plus_correction(
        (kind, offset, scale, corrections) in bundle_strategy(),
    ) {
        let (mut def, id) = grouped(DirectedVoteKind::ALL[kind], offset);
        weigh(&mut def, id, scale, &corrections);
        let members: Vec<_> = def.members(id).collect();
        for occurrence in members {
            let own = def.edge_at(occurrence).own_weight();
            prop_assert_eq!(
                def.genomic_weight(occurrence, &ring_refs()).to_bits(),
                (scale + own).to_bits()
            );
        }
    }
}

// ── Direction-pair bundles (T25.F04, T25.F11) ──────────────────────────────

/// `input_refs[PAIR_REF]` is `AreaFoodSummary`; its pair 1 is
/// `(nearest_dx, nearest_dy)`, fields `(3, 4)`, with the facts `0, 5, 6`.
const PAIR_REF: u16 = 2;
const PX: u16 = 3;
const PY: u16 = 4;

fn pair_refs() -> Vec<InputReference> {
    let mut refs = ring_refs();
    refs.push(InputReference::World(
        crate::contracts::WorldInputKey::area_food_summary(
            crate::contracts::OrdinaryFoodTypeId::new(0),
        ),
    ));
    refs
}

fn pair_layout() -> crate::contracts::DirectionPair {
    crate::contracts::pair_layout(&pair_refs()[usize::from(PAIR_REF)], 1)
}

fn pair_wiring(kind: DirectedVoteKind, offset: u8) -> Wiring {
    Wiring::DirectionPair { kind, offset }
}

fn paired(kind: DirectedVoteKind, offset: u8) -> (CgpGraphBackendDef, BundleId) {
    let mut def = CgpGraphBackendDef::new_with_fixed_outputs();
    def.push_edge(
        EdgeSurface::SinkInput(vote_sink(DirectedVoteKind::Move, 0)),
        GraphEdge::new(leaf(0), 0.5),
    );
    let id = def.add_pair_bundle(PAIR_REF, 1, pair_layout(), kind, offset);
    (def, id)
}

/// A member's `(field, site)`.
fn coordinates_of(def: &CgpGraphBackendDef, occurrence: EdgeOccurrence) -> (u16, Site) {
    let GraphSource::InputLeaf { sub_idx, .. } = def.edge_at(occurrence).source() else {
        unreachable!("members read leaves")
    };
    (
        sub_idx,
        def.site_of(occurrence).expect("a member on its wiring"),
    )
}

fn coordinates(def: &CgpGraphBackendDef, id: BundleId) -> Vec<(u16, Site)> {
    def.members(id).map(|o| coordinates_of(def, o)).collect()
}

fn pair_node(def: CgpGraphBackendDef, input_refs: Vec<InputReference>) -> NodeGenome {
    NodeGenome::new(
        crate::contracts::NodeId(0),
        input_refs,
        BackendDef::Graph(def),
        Vec::new(),
    )
}

/// Re-sort a hand-edited sink into the I10 order.
fn resort(def: &mut CgpGraphBackendDef, sink: usize) {
    def.output_sinks.edit(sink, |inputs| {
        inputs.sort_by_key(CgpGraphBackendDef::member_key)
    });
}

/// A pair bundle is born with its twelve non-zero compass members and one
/// drive member per fact, every member at own weight 0 and a non-zero
/// pattern (T25.F11 invariant 3).
#[test]
fn pair_creation_materializes_12_compass_members_and_the_facts() {
    for offset in 0..8u8 {
        let (def, id) = paired(DirectedVoteKind::StealEnergy, offset);
        let mut got = coordinates(&def, id);
        got.sort_unstable();
        let rel = |field: u16, relatives: [u8; 6]| {
            relatives.map(|r| (field, Site::Direction((r + offset) % 8)))
        };
        // x at NE, E, SE, SW, W, NW; y at N, NE, SE, S, SW, NW.
        let mut want: Vec<_> = rel(PX, [1, 2, 3, 5, 6, 7])
            .into_iter()
            .chain(rel(PY, [0, 1, 3, 4, 5, 7]))
            .chain(pair_layout().facts.iter().map(|&fact| (fact, Site::Drive)))
            .collect();
        want.sort_unstable();
        assert_eq!(got, want, "offset {offset}");
        assert_eq!(def.bundles()[0].scale(), 0.0);
        for occurrence in def.members(id) {
            assert_eq!(def.edge_at(occurrence).own_weight(), 0.0);
            assert_eq!(def.genomic_weight(occurrence, &pair_refs()), 0.0);
            assert_ne!(def.member_pattern(occurrence, &pair_refs()), 0.0);
        }
        assert_eq!(validate_graph(&pair_node(def, pair_refs())), Ok(()));
    }
}

/// A geometric wiring's coordinates reduce every offset mod 8.
#[test]
fn wiring_coordinates_reduce_every_offset_mod_8() {
    use crate::contracts::FieldSet;
    let pair = FieldSet::Pair(pair_layout());
    for offset in 0..=u8::MAX {
        for kind in DirectedVoteKind::ALL {
            assert_eq!(
                pair_wiring(kind, offset).coordinates(&pair),
                pair_wiring(kind, offset % 8).coordinates(&pair),
                "offset {offset}"
            );
            assert_eq!(
                ring_wiring(kind, offset).coordinates(&FieldSet::Ring),
                ring_wiring(kind, offset % 8).coordinates(&FieldSet::Ring),
                "offset {offset}"
            );
        }
    }
}

/// Every member weighs its wiring's pattern at its coordinate: the compass
/// pattern of its relative direction for `x` and `y`, 1 for a fact on the
/// drive (T25.F11 invariant 3).
#[test]
fn a_pair_member_weighs_the_pattern_at_its_coordinate() {
    let (mut def, id) = paired(DirectedVoteKind::Move, 3);
    def.bundle_mut(id).set_scale(1.0);
    for occurrence in def.members(id).collect::<Vec<_>>() {
        let want = match coordinates_of(&def, occurrence) {
            (field, Site::Direction(d)) => {
                let relative = (d + 8 - 3) % 8;
                if field == PX {
                    crate::contracts::compass_x(relative)
                } else {
                    crate::contracts::compass_y(relative)
                }
            }
            (field, Site::Drive) => {
                assert!(pair_layout().facts.contains(&field));
                1.0
            }
            (_, Site::Sink) => unreachable!("a pair has no Plain site"),
        };
        assert_eq!(
            def.genomic_weight(occurrence, &pair_refs()).to_bits(),
            want.to_bits()
        );
    }
}

/// A wiring has no pattern off its coordinates: a field outside the set, an
/// `x` on the drive, a fact on a direction, an `x` where its compass is 0,
/// a direction past the compass, a site of another wiring (T25.F11
/// invariant 3).
#[test]
fn a_wiring_has_no_pattern_off_its_coordinates() {
    use crate::contracts::FieldSet;
    let set = FieldSet::Pair(pair_layout());
    let wiring = pair_wiring(DirectedVoteKind::Move, 0);
    assert_eq!(wiring.pattern(&set, 1, Site::Direction(2)), None);
    assert_eq!(wiring.pattern(&set, PX, Site::Drive), None);
    assert_eq!(wiring.pattern(&set, 0, Site::Direction(2)), None);
    assert_eq!(wiring.pattern(&set, PX, Site::Direction(0)), None);
    assert_eq!(wiring.pattern(&set, PX, Site::Direction(8)), None);
    assert_eq!(wiring.pattern(&set, PX, Site::Sink), None);
    assert_eq!(wiring.pattern(&set, 0, Site::Drive), Some(1.0));
    assert_eq!(wiring.pattern(&FieldSet::Ring, 0, Site::Direction(0)), None);
    let ring = ring_wiring(DirectedVoteKind::Move, 2);
    assert_eq!(ring.pattern(&FieldSet::Ring, 8, Site::Direction(2)), None);
    assert_eq!(ring.pattern(&FieldSet::Ring, 0, Site::Direction(3)), None);
    assert_eq!(ring.pattern(&FieldSet::Ring, 0, Site::Drive), None);
    assert_eq!(
        ring.pattern(&FieldSet::Ring, 0, Site::Direction(2)),
        Some(1.0)
    );
    let plain = Wiring::Plain {
        sink: VoteSink::Eat,
    };
    let width = FieldSet::Plain { width: 3 };
    assert_eq!(plain.pattern(&width, 2, Site::Sink), Some(1.0));
    assert_eq!(plain.pattern(&width, 3, Site::Sink), None);
    assert_eq!(plain.pattern(&width, 0, Site::Drive), None);
}

#[test]
fn identical_source_members_on_different_sinks_resolve_different_weights() {
    let (mut def, id) = paired(DirectedVoteKind::Move, 0);
    def.bundle_mut(id).set_scale(1.0);
    let x_members: Vec<_> = def
        .members(id)
        .filter(|&o| coordinates_of(&def, o).0 == PX)
        .collect();
    assert_eq!(x_members.len(), 6);
    let source = def.edge_at(x_members[0]).source();
    assert!(x_members.iter().all(|&o| def.edge_at(o).source() == source));
    let weights: std::collections::BTreeSet<u32> = x_members
        .iter()
        .map(|&o| def.genomic_weight(o, &pair_refs()).to_bits())
        .collect();
    // +1, +FRAC_1_SQRT_2, −FRAC_1_SQRT_2, −1.
    assert_eq!(weights.len(), 4);
    // The runtime weight table is the same resolver, in the order of the
    // sink half of the canonical edge sites.
    let table = def.sink_weight_table(&pair_refs());
    let sink_sites = sink_edge_sites(&def);
    for o in x_members {
        let at = sink_sites.iter().position(|&site| site == o).unwrap();
        assert_eq!(
            table[at].to_bits(),
            def.genomic_weight(o, &pair_refs()).to_bits()
        );
    }
}

#[test]
fn a_pair_bundles_last_member_removed_removes_the_bundle() {
    let (mut def, id) = paired(DirectedVoteKind::Reproduce, 5);
    for remaining in (1..15).rev() {
        let occurrence = def.members(id).next().unwrap();
        def.remove_edge(occurrence);
        assert_eq!(def.members(id).count(), remaining);
        assert_eq!(def.bundles().len(), 1);
    }
    let last = def.members(id).next().unwrap();
    def.remove_edge(last);
    assert!(def.bundles().is_empty());
    assert!(def.edges().all(|edge| edge.membership().is_none()));
}

/// Relocation preserves every member's relative coordinate, holes and the
/// facts on the drive included; a hand-built member where its compass is 0
/// is a `MemberShape` violation (T25.F11 invariants 3–4).
#[test]
fn a_pair_bundle_with_holes_relocates_by_relative_coordinate() {
    let (mut def, id) = paired(DirectedVoteKind::Move, 2);
    // A hole: the x member at relative E (direction 4).
    let hole = def
        .members(id)
        .find(|&o| coordinates_of(&def, o) == (PX, Site::Direction(4)))
        .unwrap();
    def.remove_edge(hole);
    assert_eq!(validate_graph(&pair_node(def.clone(), pair_refs())), Ok(()));
    let relative = |def: &CgpGraphBackendDef| {
        let offset = def.bundles()[0]
            .wiring()
            .offset()
            .expect("a geometric bundle");
        let mut set: Vec<_> = coordinates(def, id)
            .into_iter()
            .map(|(field, site)| match site {
                Site::Direction(d) => (field, Site::Direction((d + 8 - offset) % 8)),
                other => (field, other),
            })
            .collect();
        set.sort_unstable();
        set
    };
    let before = relative(&def);
    assert_eq!(before.len(), 14);
    let original = def.clone();
    def.relocate_bundle(id, pair_wiring(DirectedVoteKind::StealEnergy, 7));
    assert_eq!(relative(&def), before);
    assert_eq!(def.check_local_invariants(), Ok(()));
    def.relocate_bundle(id, pair_wiring(DirectedVoteKind::Move, 2));
    assert_eq!(def, original);

    // x at relative N (direction 2) has compass 0: off the wiring.
    let sink = vote_sink(DirectedVoteKind::Move, 2);
    def.output_sinks.edit(sink, |inputs| {
        inputs.push(GraphEdge {
            source: GraphSource::InputLeaf {
                ref_idx: PAIR_REF,
                sub_idx: PX,
            },
            own_weight: 0.25,
            role: EdgeRole::Member(Membership {
                bundle: id,
                policy: MemberPolicy::Static,
                credits: false,
            }),
        });
    });
    resort(&mut def, sink);
    assert_eq!(def.check_local_invariants(), Ok(()));
    assert_eq!(
        validate_graph(&pair_node(def, pair_refs())),
        Err(GraphInvariantViolation::MemberShape)
    );
}

#[test]
fn validate_graph_rejects_a_bad_pair_role_range_or_duplicate() {
    let (def, id) = paired(DirectedVoteKind::Move, 1);
    assert_eq!(validate_graph(&pair_node(def.clone(), pair_refs())), Ok(()));
    // The field set index is out of range for the reference.
    let mut range = def.clone();
    range.bundles[0].source = BundleSource::Sensor {
        ref_idx: PAIR_REF,
        field_set: 2,
    };
    assert_eq!(
        validate_graph(&pair_node(range, pair_refs())),
        Err(GraphInvariantViolation::ShapeReference)
    );
    // The reference declares no pairs.
    let mut no_pairs = pair_refs();
    no_pairs[usize::from(PAIR_REF)] = InputReference::ActionVotes;
    assert_eq!(
        validate_graph(&pair_node(def.clone(), no_pairs)),
        Err(GraphInvariantViolation::ShapeReference)
    );
    // A fact member on a direction sink.
    let first = def.members(id).next().unwrap();
    let EdgeSurface::SinkInput(sink) = first.surface else {
        unreachable!()
    };
    let mut role = def.clone();
    role.output_sinks.edit(sink, |inputs| {
        inputs[first.index].source = GraphSource::InputLeaf {
            ref_idx: PAIR_REF,
            sub_idx: 0,
        };
    });
    resort(&mut role, sink);
    assert_eq!(role.check_local_invariants(), Ok(()));
    assert_eq!(
        validate_graph(&pair_node(role, pair_refs())),
        Err(GraphInvariantViolation::MemberShape)
    );
    // A duplicate (field, site).
    let mut duplicate = def.clone();
    let copied = *duplicate.edge_at(first);
    duplicate
        .output_sinks
        .edit(sink, |inputs| inputs.insert(first.index, copied));
    assert_eq!(
        duplicate.check_local_invariants(),
        Err(GraphInvariantViolation::DuplicateMember)
    );
    // An equal member key is a duplicate before its source is checked: the
    // repeat reads another reference at the same field.
    let mut repeated = def.clone();
    let mut stray = *repeated.edge_at(first);
    let GraphSource::InputLeaf { sub_idx, .. } = stray.source else {
        unreachable!("a pair member reads an input leaf")
    };
    stray.source = GraphSource::InputLeaf {
        ref_idx: RING,
        sub_idx,
    };
    repeated
        .output_sinks
        .edit(sink, |inputs| inputs.insert(first.index + 1, stray));
    assert_eq!(
        repeated.check_local_invariants(),
        Err(GraphInvariantViolation::DuplicateMember)
    );
    // I10: two members of one sink out of key order.
    let mut swapped = def.clone();
    let (two, members) = swapped
        .output_sinks
        .wired()
        .map(|(s, sink)| {
            let n = sink
                .inputs
                .iter()
                .filter(|e| e.membership().is_some())
                .count();
            (s, n)
        })
        .find(|&(_, n)| n >= 2)
        .expect("a sink holding both pair fields");
    assert!(members >= 2);
    swapped.output_sinks.edit(two, |inputs| {
        let at: Vec<usize> = (0..inputs.len())
            .filter(|&i| inputs[i].membership().is_some())
            .collect();
        inputs.swap(at[0], at[1]);
    });
    assert_eq!(
        swapped.check_local_invariants(),
        Err(GraphInvariantViolation::SinkOrder)
    );
    // A member reading another reference.
    let mut other = def;
    other.output_sinks.edit(sink, |inputs| {
        inputs[first.index].source = GraphSource::InputLeaf {
            ref_idx: RING,
            sub_idx: PX,
        };
    });
    assert_eq!(
        other.check_local_invariants(),
        Err(GraphInvariantViolation::MemberShape)
    );
}

/// T25.F10: a pair gene adds one unit, its fact members included.
#[test]
fn a_pair_gene_adds_one_unit() {
    let base = CgpGraphBackendDef::new_with_fixed_outputs();
    let genome = |def| {
        crate::genome::CreatureGenome::new(
            crate::contracts::NodeId(0),
            vec![pair_node(def, pair_refs())],
            crate::creature::founder::default_founder_body(),
        )
    };
    let mut grouped = base.clone();
    grouped.add_pair_bundle(PAIR_REF, 1, pair_layout(), DirectedVoteKind::Move, 0);
    assert_eq!(
        genome(grouped).genome_size() - genome(base).genome_size(),
        1
    );
}

/// A record's `source` and `wiring` are externally tagged in the genome
/// JSON (T25.F11 invariant 2).
#[test]
fn a_bundle_record_round_trips_json_with_its_source_and_wiring() {
    let (mut def, id) = paired(DirectedVoteKind::StealEnergy, 6);
    def.bundle_mut(id).set_scale(-0.5);
    let json = serde_json::to_string(&def).unwrap();
    assert!(
        json.contains(
            r#""source":{"Sensor":{"ref_idx":2,"field_set":1}},"wiring":{"DirectionPair":{"kind":"StealEnergy","offset":6}}"#
        ),
        "{json}"
    );
    let decoded: CgpGraphBackendDef = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, def);
    assert_eq!(format!("{decoded:?}"), format!("{def:?}"));
    let (ring_def, _) = grouped(DirectedVoteKind::Move, 0);
    assert!(serde_json::to_string(&ring_def)
        .unwrap()
        .contains(r#""wiring":{"Ring":{"kind":"Move","offset":0}}"#));
}

proptest! {
    /// Detach of a pair member, a fact member included, is bitwise
    /// `compose` at its pattern.
    #[test]
    fn detaching_a_pair_member_preserves_its_genomic_weight_bitwise(
        kind in 0usize..3,
        offset in 0u8..8,
        scale in -4.0f32..4.0,
        own in -4.0f32..4.0,
        pick in 0usize..15,
    ) {
        let (mut def, id) = paired(DirectedVoteKind::ALL[kind], offset);
        def.bundle_mut(id).set_scale(scale);
        let occurrence = def.members(id).nth(pick).unwrap();
        def.edge_mut(occurrence).set_weight(own);
        let pattern = def.member_pattern(occurrence, &pair_refs());
        let before = def.genomic_weight(occurrence, &pair_refs());
        prop_assert_eq!(before.to_bits(), compose(own, scale, pattern).to_bits());
        let source = def.edge_at(occurrence).source();
        let (moved, removed, _) = detach(&mut def, occurrence, &pair_refs());
        prop_assert!(!removed);
        let edge = def.edge_at(moved);
        prop_assert_eq!(edge.membership(), None);
        prop_assert_eq!(edge.source(), source);
        prop_assert_eq!(edge.own_weight().to_bits(), before.to_bits());
        prop_assert_eq!(def.members(id).count(), 14);
    }

    /// A pair bundle's shift or retarget followed by its inverse returns an
    /// equal def, direction and fact holes and a ring bundle beside it
    /// included.
    #[test]
    fn pair_shift_then_unshift_is_identity(
        kind in 0usize..3,
        offset in 0u8..8,
        step in 1u8..8,
        other_kind in 0usize..3,
        holes in any::<u16>(),
    ) {
        let (mut def, id) = paired(DirectedVoteKind::ALL[kind], offset);
        def.add_ring_bundle(RING, DirectedVoteKind::ALL[other_kind], (offset + 3) % 8);
        let members: Vec<_> = def.members(id).collect();
        // Punch holes, keeping the first member.
        for (i, occurrence) in members.into_iter().enumerate().skip(1).rev() {
            if holes & (1 << i) != 0 {
                def.remove_edge(occurrence);
            }
        }
        let original = def.clone();
        def.relocate_bundle(id, pair_wiring(DirectedVoteKind::ALL[other_kind], (offset + step) % 8));
        prop_assert!(def.check_local_invariants().is_ok());
        prop_assert!(validate_graph(&pair_node(def.clone(), pair_refs())).is_ok());
        def.relocate_bundle(id, pair_wiring(DirectedVoteKind::ALL[kind], offset));
        prop_assert_eq!(&def, &original);
    }
}

// ── Learning attributes (T25.F06) ───────────────────────────────────────────

fn learning_node(def: CgpGraphBackendDef, input_refs: Vec<InputReference>) -> NodeGenome {
    NodeGenome::new(
        crate::contracts::NodeId(0),
        input_refs,
        BackendDef::Graph(def),
        Vec::new(),
    )
}

/// A `ClearSlot` edge never learns (its sum is ignored): it is not
/// eligible, and `validate_graph` rejects a plastic one.
#[test]
fn clear_slot_edges_are_never_eligible() {
    let mut def = CgpGraphBackendDef::new_with_fixed_outputs();
    let clear = def.sink_surface(OutputSinkKind::ClearSlot(3));
    let write = def.sink_surface(OutputSinkKind::WriteSlot(3));
    def.push_edge(clear, GraphEdge::new(leaf(0), 1.0));
    def.push_edge(write, GraphEdge::new(leaf(0), 1.0));
    assert!(!def.can_learn(EdgeOccurrence::new(clear, 0)));
    assert!(def.can_learn(EdgeOccurrence::new(write, 0)));
    assert!(def.can_learn(compute_edge_free_occurrence()));
    def.edge_mut(EdgeOccurrence::new(write, 0))
        .set_learning(plastic());
    assert_eq!(
        validate_graph(&learning_node(def.clone(), Vec::new())),
        Ok(())
    );
    let EdgeSurface::SinkInput(clear_index) = clear else {
        unreachable!()
    };
    def.output_sinks.edit(clear_index, |inputs| {
        inputs[0].role = EdgeRole::Lone(plastic())
    });
    assert_eq!(
        validate_graph(&learning_node(def, Vec::new())),
        Err(GraphInvariantViolation::IneligiblePlasticEdge)
    );
}

/// Any compute-input occurrence may learn.
fn compute_edge_free_occurrence() -> EdgeOccurrence {
    compute(0, 0)
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "a ClearSlot edge does not learn")]
fn set_learning_on_a_clear_slot_edge_is_a_debug_assertion() {
    let mut def = CgpGraphBackendDef::new_with_fixed_outputs();
    let clear = def.sink_surface(OutputSinkKind::ClearSlot(0));
    def.push_edge(clear, GraphEdge::new(leaf(0), 1.0));
    def.edge_mut(EdgeOccurrence::new(clear, 0))
        .set_learning(plastic());
}

/// A member learns under any policy (T25.F12 invariant 2): an `Own`,
/// crediting member passes `validate_graph`; a learning `ClearSlot` edge is
/// still rejected.
#[test]
fn validate_graph_admits_a_learning_member_and_rejects_a_learning_clear_slot_edge() {
    let (mut def, id) = grouped(DirectedVoteKind::Move, 1);
    let members: Vec<EdgeOccurrence> = def.members(id).collect();
    assert!(members.iter().all(|&member| def.can_learn(member)));
    store_learning(&mut def, members[0], plastic());
    store_learning(&mut def, members[1], plastic());
    def.edge_mut(members[1]).set_credits(true);
    assert_eq!(
        validate_graph(&learning_node(def.clone(), ring_refs())),
        Ok(())
    );
    let clear = def.sink_surface(OutputSinkKind::ClearSlot(0));
    def.push_edge(clear, GraphEdge::new(leaf(0), 1.0));
    let EdgeSurface::SinkInput(sink) = clear else {
        unreachable!()
    };
    assert!(!def.can_learn(EdgeOccurrence::new(clear, 0)));
    def.output_sinks
        .edit(sink, |inputs| inputs[0].role = EdgeRole::Lone(plastic()));
    assert_eq!(
        validate_graph(&learning_node(def, ring_refs())),
        Err(GraphInvariantViolation::IneligiblePlasticEdge)
    );
}

/// The node-level key is gone (T25.F06 invariant 1): a `ComputeNode` with
/// `learning` is refused, and the edge-level key reads.
#[test]
fn a_node_level_plasticity_key_is_refused() {
    let config = r#"{"rule":"Classic","learning_rate":0.1,"weight_clamp":5.0,"lamarckian":true,"retention":1.0}"#;
    let node_level = format!(
        r#"{{"kind":"Add","inputs":[{{"source":{{"ComputeNode":0}},"own_weight":0.5}}],"learning":{config}}}"#
    );
    assert!(serde_json::from_str::<ComputeNode>(&node_level).is_err());
    let edge_level = format!(
        r#"{{"kind":"Add","inputs":[{{"source":{{"ComputeNode":0}},"own_weight":0.5,"learning":{config}}}]}}"#
    );
    let node: ComputeNode = serde_json::from_str(&edge_level).unwrap();
    assert_eq!(node.inputs[0].stored_learning(), plastic());
    assert_eq!(serde_json::to_string(&node).unwrap(), edge_level);
}

/// The layout lists every lone edge with learning on both surfaces in
/// canonical order, and nothing else (T25.F12 invariant 4).
/// T25.F12 invariant 4: `clear_learning` leaves an empty layout: lone
/// learners, an `Own` member, an `Inherit` member under `member_default`
/// and a bundle-only scale learner all stop learning, and no seed or weight
/// changes.
#[test]
fn clear_learning_empties_the_layout_and_keeps_weights_and_seeds() {
    let mut def = seeded();
    let id = def.add_ring_bundle(0, DirectedVoteKind::Move, 0);
    def.bundle_mut(id).set_slot(LearningSlot::Scale, plastic());
    def.bundle_mut(id)
        .set_slot(LearningSlot::MemberDefault, plastic());
    let members: Vec<EdgeOccurrence> = def.members(id).collect();
    def.edge_mut(members[0])
        .set_policy(MemberPolicy::Own(plastic().unwrap()));
    def.edge_mut(members[1]).set_policy(MemberPolicy::Inherit);
    let refs = [InputReference::World(
        crate::contracts::WorldInputKey::NeighborOccupiedRing,
    )];
    assert!(!LearningLayout::of(&def, &refs).is_empty());
    let weights: Vec<f32> = def
        .edge_sites()
        .map(|at| def.genomic_weight(at, &refs))
        .collect();
    let seeds = def.seeds();
    def.clear_learning();
    assert!(LearningLayout::of(&def, &refs).is_empty());
    assert!(def
        .edge_sites()
        .map(|at| def.genomic_weight(at, &refs))
        .eq(weights));
    assert_eq!(def.seeds(), seeds);
}

#[test]
fn the_layout_lists_lone_learners_on_both_surfaces_in_canonical_order() {
    let mut def = seeded();
    let vote = EdgeSurface::SinkInput(vote_sink(DirectedVoteKind::Move, 2));
    def.push_edge(vote, GraphEdge::new(leaf(0), 1.0));
    def.edge_mut(EdgeOccurrence::new(vote, 0))
        .set_learning(plastic());
    let layout = LearningLayout::of(&def, &[]);
    let sites: Vec<EdgeOccurrence> = layout
        .edges
        .iter()
        .map(|learner| learner.occurrence)
        .collect();
    assert_eq!(
        sites,
        vec![
            compute(0, 0),
            compute(0, 1),
            compute(1, 0),
            EdgeOccurrence::new(vote, 0)
        ]
    );
    // `seeded`'s sink edge is static.
    assert!(
        layout
            .edges
            .iter()
            .all(|learner| Some(learner.learning)
                == def.edge_at(learner.occurrence).stored_learning())
    );
    assert!(layout.scales.is_empty());
}

/// One operation of the seed-row model.
#[derive(Debug, Clone)]
enum SeedOp {
    PushCompute(usize),
    PushSink(usize),
    Remove(usize),
    Split(usize),
    SetWeight(usize),
    SetSource(usize, bool),
    SetPlasticity(usize),
    AddBundle(u8),
    AddPairGene(u8),
    /// A `Plain` bundle on vote sink `index % 39`, reading a memory bank
    /// (`Some(previous)`) or the `ActionVotes` sensor.
    AddPlain(usize, Option<bool>),
    Relocate(u8),
    Detach(usize),
    RemoveBundle,
    SetScope(usize),
    SetInheritScale,
    SetScale,
    RemoveNode(usize),
    Clone,
}

fn seed_op_strategy() -> impl Strategy<Value = SeedOp> {
    prop_oneof![
        (0usize..64).prop_map(SeedOp::PushCompute),
        (0usize..64).prop_map(SeedOp::PushSink),
        (0usize..64).prop_map(SeedOp::Remove),
        (0usize..64).prop_map(SeedOp::Split),
        (0usize..64).prop_map(SeedOp::SetWeight),
        (0usize..64, any::<bool>()).prop_map(|(i, same)| SeedOp::SetSource(i, same)),
        (0usize..64).prop_map(SeedOp::SetPlasticity),
        (0u8..8).prop_map(SeedOp::AddBundle),
        (0u8..8).prop_map(SeedOp::AddPairGene),
        (0usize..64, prop::option::of(any::<bool>()))
            .prop_map(|(sink, memory)| SeedOp::AddPlain(sink, memory)),
        (0u8..8).prop_map(SeedOp::Relocate),
        (0usize..64).prop_map(SeedOp::Detach),
        Just(SeedOp::RemoveBundle),
        (0usize..64).prop_map(SeedOp::SetScope),
        Just(SeedOp::SetInheritScale),
        Just(SeedOp::SetScale),
        (0usize..64).prop_map(SeedOp::RemoveNode),
        Just(SeedOp::Clone),
    ]
}

/// The sink indices the model wires: two outputs, a write, three votes.
fn model_sinks() -> [usize; 6] {
    [
        0,
        1,
        OutputSinkKind::WriteSlot(0).catalog_index(),
        vote_sink(DirectedVoteKind::Move, 0),
        vote_sink(DirectedVoteKind::Move, 5),
        vote_sink(DirectedVoteKind::Reproduce, 3),
    ]
}

proptest! {
    /// T25.F06 invariant 8, T25.F07 invariant 6, model-based: every edge
    /// carries a unique tag as its own weight and every bundle a unique tag
    /// as its scale (in `(0.9, 1.5)`, so an integer own tag plus a scale tag
    /// is unique too) and, when seeded, the tag as its seed. Through any
    /// sequence of primitives on both surfaces (push, remove, split, the
    /// source and weight writes, creation of every wiring from both sources
    /// (`Ring`, `DirectionPair` with its facts, `Plain` on a sensor or a
    /// memory bank, T25.F11), relocation, detach and removal, scope,
    /// `inherit_scale` and scale writes, node removal, a draft's clone) each
    /// row and the bundle slots stay aligned with their edges and records
    /// (node duplication copies rows and is pinned by `cgp_reproduction`'s
    /// copy-remove property): a seed is its own tag exactly while the model
    /// keeps the tag seeded, `None` otherwise; a detached member's seed is
    /// its composed weight when its edge or its bundle was seeded, for
    /// every member (the one member law).
    #[test]
    fn seed_rows_follow_their_edges_through_every_primitive(
        ops in prop::collection::vec(seed_op_strategy(), 1..40),
    ) {
        let mut next_tag = 1000.0f32;
        let mut fresh = || { next_tag += 1.0; next_tag };
        let mut seeded_tags = std::collections::BTreeSet::new();
        let mut def = CgpGraphBackendDef::new_with_fixed_outputs();
        for node in 0..3 {
            let inputs = (0..2).map(|_| GraphEdge::new(leaf(0), fresh())).collect();
            def.append_compute_node(ComputeNode::new(ComputeNodeKind::Add, inputs));
            if node > 0 {
                def.push_edge(EdgeSurface::ComputeInput(node), GraphEdge::new(GraphSource::ComputeNode(node as u16 - 1), fresh()));
            }
        }
        for sink in model_sinks() {
            def.push_edge(EdgeSurface::SinkInput(sink), GraphEdge::new(GraphSource::ComputeNode(2), fresh()));
        }
        // Two bundles, every member and record tagged.
        let tag_bundle = |def: &mut CgpGraphBackendDef, id: BundleId, fresh: &mut dyn FnMut() -> f32| {
            let mut map = GraphMapping::Identity;
            for member in def.members(id).collect::<Vec<_>>() {
                map = def.edge_mut(member).set_weight(fresh()).after(&map);
            }
            def.bundle_mut(id).set_scale(fresh() / 1024.0).after(&map)
        };
        for (kind, offset) in [(DirectedVoteKind::Move, 2), (DirectedVoteKind::StealEnergy, 5)] {
            let id = def.add_ring_bundle(RING, kind, offset);
            let _ = tag_bundle(&mut def, id, &mut fresh);
        }
        // The parent's values: every edge and bundle its tag. The running
        // mapping of every primitive since, applied to them, is what a child
        // inherits (T29.F01).
        let initial: NodeSeeds = def
            .edge_sites()
            .map(|site| (LearnableKey::Edge(site), def.edge_at(site).own_weight()))
            .chain(def.indexed_bundles().map(|(id, bundle)| (LearnableKey::Scale(id), bundle.scale())))
            .collect();
        let mut map = GraphMapping::Identity;
        let then = |map: &mut GraphMapping, edit: GraphMapping| *map = edit.after(map);
        for edge in def.edges() {
            seeded_tags.insert(edge.own_weight().to_bits());
        }
        let mut seeded_scales: std::collections::BTreeSet<u32> =
            def.bundles().iter().map(|bundle| bundle.scale().to_bits()).collect();
        let refs = pair_refs();
        for op in ops {
            let sites: Vec<EdgeOccurrence> = def.edge_sites().collect();
            let pick = |i: usize| sites.get(i % sites.len().max(1)).copied();
            let independent = |def: &CgpGraphBackendDef, site: EdgeOccurrence| def.edge_at(site).membership().is_none();
            match op {
                SeedOp::PushCompute(i) => {
                    let n = def.compute_nodes().len();
                    if n > 0 {
                        then(&mut map, def.push_edge(EdgeSurface::ComputeInput(i % n), GraphEdge::new(leaf(0), fresh())));
                    }
                }
                SeedOp::PushSink(i) => {
                    let sinks = model_sinks();
                    then(&mut map, def.push_edge(EdgeSurface::SinkInput(sinks[i % sinks.len()]), GraphEdge::new(leaf(0), fresh())));
                }
                SeedOp::Remove(i) => {
                    if let Some(site) = pick(i) {
                        seeded_tags.remove(&def.edge_at(site).own_weight().to_bits());
                        then(&mut map, def.remove_edge(site).1);
                    }
                }
                SeedOp::Split(i) => {
                    if let Some(site) = pick(i).filter(|&site| independent(&def, site)) {
                        then(&mut map, def.split_edge(site, ComputeNode::new(ComputeNodeKind::Add, Vec::new()), &[]).1);
                    }
                }
                SeedOp::SetWeight(i) => {
                    if let Some(site) = pick(i).filter(|&site| independent(&def, site)) {
                        seeded_tags.remove(&def.edge_at(site).own_weight().to_bits());
                        then(&mut map, def.edge_mut(site).set_weight(fresh()));
                    }
                }
                SeedOp::SetSource(i, same) => {
                    if let Some(site) = pick(i).filter(|&site| independent(&def, site)) {
                        let current = def.edge_at(site).source();
                        let source = if same { current } else { leaf(7) };
                        let before = map.apply(&initial).get(&LearnableKey::Edge(site)).copied();
                        then(&mut map, def.retarget_edge(site, source, &[]).1);
                        let after = map.apply(&initial).get(&LearnableKey::Edge(site)).copied();
                        if source == current {
                            prop_assert_eq!(after, before, "a same-source write keeps the seed");
                        } else {
                            prop_assert_eq!(after, None, "a changed source clears the seed");
                            seeded_tags.remove(&def.edge_at(site).own_weight().to_bits());
                        }
                    }
                }
                SeedOp::SetPlasticity(i) => {
                    if let Some(site) = pick(i).filter(|&site| def.can_learn(site)) {
                        let config = if def.edge_at(site).stored_learning().is_some() { None } else { plastic() };
                        store_learning(&mut def, site, config);
                    }
                }
                SeedOp::AddBundle(offset) => {
                    if def.bundles().len() < 3 {
                        let (id, added) = def.add_ring_bundle_mapped(RING, DirectedVoteKind::Move, offset);
                        then(&mut map, added);
                        prop_assert_eq!(map.apply(&initial).get(&LearnableKey::Scale(id)).copied(), None);
                        let tagged = tag_bundle(&mut def, id, &mut fresh);
                        then(&mut map, tagged);
                    }
                }
                SeedOp::AddPairGene(offset) => {
                    if def.bundles().len() < 3 {
                        let (id, added) = def.add_pair_bundle_mapped(PAIR_REF, 1, pair_layout(), DirectedVoteKind::Move, offset);
                        then(&mut map, added);
                        prop_assert_eq!(map.apply(&initial).get(&LearnableKey::Scale(id)).copied(), None);
                        let tagged = tag_bundle(&mut def, id, &mut fresh);
                        then(&mut map, tagged);
                    }
                }
                SeedOp::AddPlain(sink, memory) => {
                    if def.bundles().len() < 3 {
                        let (source, set) = match memory {
                            Some(previous) => (BundleSource::Memory { previous }, crate::contracts::MEMORY_BANK),
                            None => (
                                BundleSource::Sensor { ref_idx: 0, field_set: 0 },
                                crate::contracts::FieldSet::Plain { width: 39 },
                            ),
                        };
                        let wiring = Wiring::Plain { sink: VoteSink::from_index(sink % 39).unwrap() };
                        let birth = crate::genome::cgp::BundleBirth { field_set: 0, wiring, scale: 0.0 };
                        let (id, added) = def.add_bundle(source, set, birth).unwrap();
                        then(&mut map, added);
                        prop_assert_eq!(map.apply(&initial).get(&LearnableKey::Scale(id)).copied(), None);
                        let tagged = tag_bundle(&mut def, id, &mut fresh);
                        then(&mut map, tagged);
                    }
                }
                SeedOp::Relocate(offset) => {
                    if let Some(bundle) = def.bundles().first().copied() {
                        let wiring = match bundle.wiring() {
                            Wiring::Plain { .. } => Wiring::Plain {
                                sink: VoteSink::from_index(usize::from(offset) * 4).unwrap(),
                            },
                            geometric => geometric.rotated(DirectedVoteKind::Reproduce, offset),
                        };
                        then(&mut map, def.relocate_bundle(BundleId::new(0), wiring));
                    }
                }
                SeedOp::Detach(i) => {
                    let members: Vec<EdgeOccurrence> = if def.bundles().is_empty() { Vec::new() } else { def.members(BundleId::new(0)).collect() };
                    if let Some(&member) = members.get(i % members.len().max(1)) {
                        let pattern = def.member_pattern(member, &refs);
                        let own = def.edge_at(member).own_weight();
                        let scale = def.bundles()[0].scale();
                        let edge_seeded = seeded_tags.remove(&own.to_bits());
                        // Every member's seed composes when its edge or its
                        // bundle was seeded (T25.F11 invariant 4).
                        let seeded = edge_seeded || seeded_scales.contains(&scale.to_bits());
                        let (detached, _, detach) = def.detach_at(member, pattern);
                        then(&mut map, detach);
                        let composed = def.edge_at(detached).own_weight();
                        prop_assert_eq!(composed, compose(own, scale, pattern));
                        if seeded {
                            seeded_tags.insert(composed.to_bits());
                        }
                    }
                }
                SeedOp::RemoveBundle => {
                    if !def.bundles().is_empty() {
                        then(&mut map, def.remove_bundle(BundleId::new(0)).1);
                    }
                }
                SeedOp::SetScope(i) => {
                    let members: Vec<EdgeOccurrence> = def.edge_sites().filter(|&site| !independent(&def, site)).collect();
                    if let Some(&member) = members.get(i % members.len().max(1)) {
                        let credits = !def.edge_at(member).membership().unwrap().credits;
                        def.edge_mut(member).set_credits(credits);
                    }
                }
                SeedOp::SetInheritScale => {
                    if let Some(bundle) = def.bundles().first().copied() {
                        let learning = bundle.scale_learning().map_or(plastic(), |_| None);
                        def.bundle_mut(BundleId::new(0)).set_slot(LearningSlot::Scale, learning);
                    }
                }
                SeedOp::SetScale => {
                    if let Some(bundle) = def.bundles().first().copied() {
                        seeded_scales.remove(&bundle.scale().to_bits());
                        then(&mut map, def.bundle_mut(BundleId::new(0)).set_scale(fresh() / 1024.0));
                    }
                }
                SeedOp::RemoveNode(i) => {
                    let n = def.compute_nodes().len();
                    if n > 0 {
                        let removed = i % n;
                        for site in def.edge_sites() {
                            let edge = def.edge_at(site);
                            let doomed = site.surface == EdgeSurface::ComputeInput(removed)
                                || edge.source() == GraphSource::ComputeNode(removed as u16);
                            if doomed {
                                seeded_tags.remove(&edge.own_weight().to_bits());
                            }
                        }
                        then(&mut map, def.remove_compute_node(removed));
                    }
                }
                SeedOp::Clone => def = def.clone(),
            }
            let seeds = map.apply(&initial);
            prop_assert!(seeds.keys().all(|key| match key {
                LearnableKey::Edge(at) => def.edge_sites().any(|site| site == *at),
                LearnableKey::Scale(id) => id.index() < def.bundles().len(),
            }), "every inherited value names a learnable of the def");
            for (id, bundle) in def.indexed_bundles() {
                let tag = bundle.scale();
                let expected = seeded_scales.contains(&tag.to_bits()).then_some(tag);
                prop_assert_eq!(seeds.get(&LearnableKey::Scale(id)).copied(), expected, "bundle {:?}", id);
            }
            for site in def.edge_sites() {
                let tag = def.edge_at(site).own_weight();
                let expected = seeded_tags.contains(&tag.to_bits()).then_some(tag);
                prop_assert_eq!(seeds.get(&LearnableKey::Edge(site)).copied(), expected, "{:?}", site);
            }
            prop_assert_eq!(validate_graph(&learning_node(def.clone(), refs.clone())), Ok(()));
        }
    }
}

/// `def` given the values `edges` and `bundles` and none other.
fn seed_with(
    def: CgpGraphBackendDef,
    edges: &[(EdgeOccurrence, f32)],
    bundles: &[(BundleId, f32)],
) -> Draft {
    let parent = edges
        .iter()
        .map(|&(at, value)| (LearnableKey::Edge(at), value))
        .chain(
            bundles
                .iter()
                .map(|&(id, value)| (LearnableKey::Scale(id), value)),
        )
        .collect();
    Draft::new(def, parent)
}

/// Invariant 6: a detached member's seed composes the edge's seed (or its
/// own weight) with the bundle's seed (or its scale) at its pattern, with no
/// clamp; with neither seed it keeps none; a last-member detach drops the
/// bundle's slot.
#[test]
fn a_detached_member_composes_its_seed_with_the_learned_scale() {
    let (mut def, id) = paired(DirectedVoteKind::Move, 0);
    def.bundle_mut(id).set_scale(0.5);
    let refs = pair_refs();
    let all: Vec<EdgeOccurrence> = def.members(id).collect();
    let (first, second) = (all[0], all[1]);
    def.edge_mut(first).set_weight(0.25);
    def.edge_mut(second).set_weight(-0.75);
    let mut def = seed_with(def, &[(first, 9.0)], &[(id, 12.0)]);
    let pattern = def.member_pattern(first, &refs);
    let (at, removed) = def.detach_at(first, pattern);
    assert!(!removed);
    assert_eq!(
        def.value(at),
        Some(compose(9.0, 12.0, pattern)),
        "both seeds, no clamp"
    );
    assert_eq!(def.edge_at(at).own_weight(), compose(0.25, 0.5, pattern));

    let mut bundle_only = def.clone();
    let second_at = bundle_only.members(id).next().unwrap();
    assert_eq!(second_at, def.members(id).next().unwrap());
    let pattern = bundle_only.member_pattern(second_at, &refs);
    let own = bundle_only.edge_at(second_at).own_weight();
    let (at, _) = bundle_only.detach_at(second_at, pattern);
    assert_eq!(
        bundle_only.value(at),
        Some(compose(own, 12.0, pattern)),
        "the bundle seed with the edge's own weight"
    );

    let mut neither = def.clone();
    neither.set_scale(id, 0.5);
    assert_eq!(neither.bundle_value(id), None);
    let member = neither.members(id).next().unwrap();
    let pattern = neither.member_pattern(member, &refs);
    let (at, _) = neither.detach_at(member, pattern);
    assert_eq!(neither.value(at), None);

    // Detaching every member drops the bundle and its slot.
    let mut last = def.clone();
    while let Some(member) = last.bundles().first().and_then(|_| last.members(id).next()) {
        let pattern = last.member_pattern(member, &refs);
        last.detach_at(member, pattern);
    }
    assert!(last.bundles().is_empty());
    assert!(!last.has_scale_seed());
}

/// R5: a bundle with members at both scopes, distinct edge seeds and a bundle
/// seed survives a relocation and its inverse unchanged, seeds included.
#[test]
fn a_mixed_scope_bundle_survives_a_relocation_and_its_inverse() {
    let (mut def, id) = paired(DirectedVoteKind::Move, 3);
    let all: Vec<EdgeOccurrence> = def.members(id).collect();
    for (k, &member) in all.iter().enumerate() {
        def.edge_mut(member).set_weight(k as f32 + 0.5);
        if k % 2 == 1 {
            def.edge_mut(member).set_credits(true);
            def.edge_mut(member).set_policy(MemberPolicy::Inherit);
        }
    }
    let edge_seeds: Vec<(EdgeOccurrence, f32)> = all
        .iter()
        .enumerate()
        .map(|(k, &member)| (member, 100.0 + k as f32))
        .collect();
    let mut def = seed_with(def, &edge_seeds, &[(id, 7.5)]);
    let before = def.def.clone();
    let seeds_before = def.seeds();
    def.relocate_bundle(id, pair_wiring(DirectedVoteKind::Reproduce, 6));
    assert_eq!(
        def.members(id).count(),
        all.len(),
        "scope never splits a bundle"
    );
    def.relocate_bundle(id, pair_wiring(DirectedVoteKind::Move, 3));
    assert_eq!(def.def, before);
    assert_eq!(def.seeds(), seeds_before);
}

/// `set_policy`, `set_credits` and `set_slot` keep every seed (T25.F12
/// invariant 2); `set_scale` clears the bundle's.
#[test]
fn learning_writes_keep_seeds_and_set_scale_clears_the_bundle_seed() {
    let (def, id) = grouped(DirectedVoteKind::Move, 0);
    let member = def.members(id).next().unwrap();
    let mut def = seed_with(def, &[(member, 2.0)], &[(id, 3.0)]);
    def.edge_mut(member).set_credits(true);
    def.edge_mut(member)
        .set_policy(MemberPolicy::Own(plastic().unwrap()));
    for slot in LearningSlot::ALL {
        def.bundle_mut(id).set_slot(slot, plastic());
    }
    assert_eq!(def.bundles()[id.index()].member_default(), plastic());
    assert_eq!(
        (def.value(member), def.bundle_value(id)),
        (Some(2.0), Some(3.0))
    );
    assert_eq!(def.bundles()[id.index()].scale_learning(), plastic());
    def.set_scale(id, 0.5);
    assert_eq!((def.value(member), def.bundle_value(id)), (Some(2.0), None));
}

// ── Fact members (T25.F10, T25.F11) ─────────────────────────────────────────

/// The pair's declared facts.
fn facts() -> &'static [u16] {
    pair_layout().facts
}

/// `paired` after an independent edge on the kind's drive: one gene, twelve
/// direction members and three facts.
fn fact_gene(kind: DirectedVoteKind, offset: u8) -> (CgpGraphBackendDef, BundleId) {
    let mut def = CgpGraphBackendDef::new_with_fixed_outputs();
    def.push_edge(
        EdgeSurface::SinkInput(vote_sink(DirectedVoteKind::Move, 0)),
        GraphEdge::new(leaf(0), 0.5),
    );
    let drive = drive_sink(&def, kind);
    def.push_edge(drive, GraphEdge::new(leaf(0), -0.5));
    let id = def.add_pair_bundle(PAIR_REF, 1, pair_layout(), kind, offset);
    (def, id)
}

/// The fact members of `id`, in canonical order.
fn fact_members(def: &CgpGraphBackendDef, id: BundleId) -> Vec<EdgeOccurrence> {
    def.members(id)
        .filter(|&member| def.site_of(member) == Some(Site::Drive))
        .collect()
}

fn drive_sink(def: &CgpGraphBackendDef, kind: DirectedVoteKind) -> EdgeSurface {
    def.sink_surface(OutputSinkKind::ActionVote(kind.drive()))
}

/// The pair gene is the record, twelve direction members and one fact
/// member per declared fact on its kind's drive, after the drive's
/// independent edge, every one born 0, static, at `Edge`, with pattern 1
/// (T25.F11 invariant 3: one member law).
#[test]
fn a_pair_gene_places_one_fact_member_per_fact_on_its_kinds_drive() {
    for kind in DirectedVoteKind::ALL {
        let (mut def, id) = fact_gene(kind, 5);
        assert_eq!(def.members(id).count(), 12 + facts().len());
        let found = fact_members(&def, id);
        let mut fields: Vec<u16> = found
            .iter()
            .map(|&member| match def.edge_at(member).source() {
                GraphSource::InputLeaf { ref_idx, sub_idx } => {
                    assert_eq!(ref_idx, PAIR_REF);
                    sub_idx
                }
                other => panic!("a fact member reads a leaf, not {other:?}"),
            })
            .collect();
        let mut want = facts().to_vec();
        want.sort_unstable();
        fields.sort_unstable();
        assert_eq!(fields, want);
        let drive = drive_sink(&def, kind);
        for (k, &member) in found.iter().enumerate() {
            assert_eq!(member.surface, drive);
            assert_eq!(member.index, k + 1, "after the independent prefix");
            let edge = def.edge_at(member);
            assert_eq!(edge.own_weight(), 0.0);
            assert_eq!(edge.stored_learning(), None);
            assert_eq!(edge.membership().unwrap().policy, MemberPolicy::Static);
            assert!(!edge.membership().unwrap().credits);
            assert_eq!(def.member_pattern(member, &pair_refs()), 1.0);
        }
        // Pattern 1: the scale reaches a fact member as any member.
        def.bundle_mut(id).set_scale(3.0);
        for &member in &found {
            def.edge_mut(member).set_weight(0.25);
            assert_eq!(def.genomic_weight(member, &pair_refs()), 3.25);
        }
        assert_eq!(validate_graph(&pair_node(def, pair_refs())), Ok(()));
    }
}

/// Relocation: a shift leaves fact members on their drive, a retarget
/// moves them to the new kind's drive keeping own weight, plasticity, scope
/// and seed; the inverse restores the def and its seeds.
#[test]
fn fact_members_stay_on_their_drive_under_a_shift_and_follow_a_retarget() {
    let (mut def, id) = fact_gene(DirectedVoteKind::Move, 2);
    for (k, member) in fact_members(&def, id).into_iter().enumerate() {
        def.edge_mut(member).set_weight(k as f32 - 0.5);
        store_learning(&mut def, member, plastic());
        def.edge_mut(member).set_credits(true);
    }
    let seeds: Vec<(EdgeOccurrence, f32)> = def
        .members(id)
        .enumerate()
        .map(|(k, member)| (member, 50.0 + k as f32))
        .collect();
    let mut def = seed_with(def, &seeds, &[(id, 4.0)]);
    let snapshot = |def: &Draft| {
        fact_members(def, id)
            .into_iter()
            .map(|member| (*def.edge_at(member), def.value(member)))
            .collect::<Vec<_>>()
    };
    let facts_before = snapshot(&def);
    let original = def.def.clone();
    let original_seeds = def.seeds();

    def.relocate_bundle(id, pair_wiring(DirectedVoteKind::Move, 3));
    let move_drive = drive_sink(&def, DirectedVoteKind::Move);
    assert!(fact_members(&def, id)
        .iter()
        .all(|member| member.surface == move_drive));
    assert_eq!(snapshot(&def), facts_before);

    def.relocate_bundle(id, pair_wiring(DirectedVoteKind::StealEnergy, 3));
    let steal_drive = drive_sink(&def, DirectedVoteKind::StealEnergy);
    let moved = fact_members(&def, id);
    assert_eq!(moved.len(), facts().len());
    assert!(moved.iter().all(|member| member.surface == steal_drive));
    assert_eq!(snapshot(&def), facts_before);
    assert_eq!(
        validate_graph(&pair_node(def.def.clone(), pair_refs())),
        Ok(())
    );

    def.relocate_bundle(id, pair_wiring(DirectedVoteKind::Move, 2));
    assert_eq!(def.def, original);
    assert_eq!(def.seeds(), original_seeds);
}

/// Validation by role: a fact member reads one of its pair's facts on its
/// own kind's drive, only in a `DirectionPair` gene; a direction member
/// never reads a fact; a repeated fact is a duplicate.
#[test]
fn validate_graph_checks_each_member_role_by_its_site() {
    let (def, id) = fact_gene(DirectedVoteKind::Move, 1);
    let refs = pair_refs();
    assert_eq!(
        validate_graph(&pair_node(def.clone(), refs.clone())),
        Ok(())
    );
    let fact = fact_members(&def, id)[0];
    let EdgeSurface::SinkInput(drive) = fact.surface else {
        unreachable!()
    };
    let rewrite = |def: &mut CgpGraphBackendDef, at: EdgeOccurrence, sub_idx: u16| {
        let EdgeSurface::SinkInput(sink) = at.surface else {
            unreachable!()
        };
        def.output_sinks.edit(sink, |inputs| {
            inputs[at.index].source = GraphSource::InputLeaf {
                ref_idx: PAIR_REF,
                sub_idx,
            };
        });
        resort(def, sink);
    };
    // A fact member reading the pair's x field.
    let mut x_on_drive = def.clone();
    rewrite(&mut x_on_drive, fact, PX);
    assert_eq!(x_on_drive.check_local_invariants(), Ok(()));
    assert_eq!(
        validate_graph(&pair_node(x_on_drive, refs.clone())),
        Err(GraphInvariantViolation::MemberShape)
    );
    // A direction member reading a fact.
    let direction = def.members(id).next().unwrap();
    let mut fact_on_direction = def.clone();
    rewrite(&mut fact_on_direction, direction, facts()[0]);
    assert_eq!(
        validate_graph(&pair_node(fact_on_direction, refs.clone())),
        Err(GraphInvariantViolation::MemberShape)
    );
    // A fact member on another kind's drive.
    let mut other_drive = def.clone();
    let edge = other_drive
        .output_sinks
        .edit(drive, |inputs| inputs.remove(fact.index));
    let EdgeSurface::SinkInput(steal) = drive_sink(&def, DirectedVoteKind::StealEnergy) else {
        unreachable!()
    };
    other_drive
        .output_sinks
        .edit(steal, |inputs| inputs.push(edge));
    assert_eq!(
        other_drive.check_local_invariants(),
        Err(GraphInvariantViolation::MemberShape)
    );
    // A repeated fact member.
    let mut duplicate = def.clone();
    let copied = *duplicate.edge_at(fact);
    duplicate
        .output_sinks
        .edit(drive, |inputs| inputs.insert(fact.index, copied));
    assert_eq!(
        duplicate.check_local_invariants(),
        Err(GraphInvariantViolation::DuplicateMember)
    );
    // A `Ring` member on its kind's drive.
    let (mut ringed, ring_id) = grouped(DirectedVoteKind::Move, 0);
    let member = ringed.members(ring_id).next().unwrap();
    let EdgeSurface::SinkInput(sink) = member.surface else {
        unreachable!()
    };
    let edge = ringed
        .output_sinks
        .edit(sink, |inputs| inputs.remove(member.index));
    let EdgeSurface::SinkInput(move_drive) = drive_sink(&ringed, DirectedVoteKind::Move) else {
        unreachable!()
    };
    ringed
        .output_sinks
        .edit(move_drive, |inputs| inputs.push(edge));
    assert_eq!(
        ringed.check_local_invariants(),
        Err(GraphInvariantViolation::MemberShape)
    );
}

/// Deletion: removing a fact member leaves a fact hole; a gene outlives its
/// direction members, and a fact-only survivor validates and round-trips
/// genome JSON; its last member's removal drops the record.
#[test]
fn a_fact_only_survivor_is_a_valid_gene_until_its_last_member_goes() {
    let (mut def, id) = fact_gene(DirectedVoteKind::Reproduce, 4);
    let hole = fact_members(&def, id)[1];
    def.remove_edge(hole);
    assert_eq!(fact_members(&def, id).len(), facts().len() - 1);
    loop {
        let direction = def
            .members(id)
            .find(|&member| def.site_of(member) != Some(Site::Drive));
        let Some(direction) = direction else { break };
        def.remove_edge(direction);
    }
    assert_eq!(def.bundles().len(), 1);
    assert_eq!(def.members(id).count(), facts().len() - 1);
    let node = pair_node(def.clone(), pair_refs());
    assert_eq!(validate_graph(&node), Ok(()));
    let loaded: NodeGenome = serde_json::from_str(&serde_json::to_string(&node).unwrap()).unwrap();
    assert_eq!(loaded, node);
    assert_eq!(validate_graph(&loaded), Ok(()));
    while let Some(member) = def.bundles().first().and_then(|_| def.members(id).next()) {
        def.remove_edge(member);
    }
    assert!(def.bundles().is_empty());
}

/// A fact member detaches as every member (T25.F11 invariant 4): its own
/// weight becomes `compose(own, scale, 1)`, its seed composes from the
/// edge's and the bundle's seeds; it moves to the independent prefix of its
/// drive; the last member's detach drops the record.
#[test]
fn a_fact_member_detaches_by_the_one_member_law() {
    let (mut def, id) = fact_gene(DirectedVoteKind::Move, 0);
    def.bundle_mut(id).set_scale(0.5);
    let found = fact_members(&def, id);
    def.edge_mut(found[0]).set_weight(-0.25);
    def.edge_mut(found[1]).set_weight(0.75);
    let mut def = seed_with(def, &[(found[1], 9.0)], &[(id, 12.0)]);
    let refs = pair_refs();
    let drive = drive_sink(&def, DirectedVoteKind::Move);

    let (at, removed) = def.detach(found[0], &refs);
    assert!(!removed);
    assert_eq!(at.surface, drive);
    assert_eq!(at.index, 1, "the end of the independent prefix");
    let edge = def.edge_at(at);
    assert_eq!(edge.membership(), None);
    assert_eq!(edge.own_weight(), compose(-0.25, 0.5, 1.0));
    assert_eq!(
        def.value(at),
        Some(compose(-0.25, 12.0, 1.0)),
        "the bundle seed with the edge's own weight"
    );

    let seeded = fact_members(&def, id)[0];
    assert_eq!(def.edge_at(seeded).own_weight(), 0.75);
    let (at, _) = def.detach(seeded, &refs);
    assert_eq!(def.edge_at(at).own_weight(), compose(0.75, 0.5, 1.0));
    assert_eq!(def.value(at), Some(compose(9.0, 12.0, 1.0)));
    assert_eq!(
        validate_graph(&pair_node(def.def.clone(), refs.clone())),
        Ok(())
    );

    while let Some(member) = def.bundles().first().and_then(|_| def.members(id).next()) {
        def.detach(member, &refs);
    }
    assert!(def.bundles().is_empty());
    assert!(!def.has_scale_seed());
}

// ── Birth coordinates (T30.F01) ─────────────────────────────────────────────

/// The `(field, site)` of the leaf-reading member at `member`.
fn member_site(def: &CgpGraphBackendDef, member: EdgeOccurrence) -> (u16, Site) {
    let GraphSource::InputLeaf { sub_idx, .. } = def.edge_at(member).source() else {
        unreachable!("members read leaves")
    };
    (sub_idx, def.site_of(member).expect("a member on its kind"))
}

/// The `(field, site)` of every member of `id`.
fn site_ofs(def: &CgpGraphBackendDef, id: BundleId) -> Vec<(u16, Site)> {
    def.members(id)
        .map(|member| member_site(def, member))
        .collect()
}

/// The `(field, site)` of every coordinate, in the API's order.
fn coordinate_sites(coordinates: &[BirthCoordinate]) -> Vec<(u16, Site)> {
    coordinates.iter().map(|c| (c.field, c.site)).collect()
}

proptest! {
    /// A new bundle's birth coordinates are exactly its members, each
    /// carrying the member at its `(field, site)`: a ring's eight channels
    /// on `(channel + offset) mod 8`, a pair's twelve direction members,
    /// then its declared facts on the drive.
    #[test]
    fn a_new_bundles_coordinates_are_its_members_all_present(
        kind in 0usize..4,
        offset in 0u8..8,
        pair in any::<bool>(),
    ) {
        let kind = DirectedVoteKind::ALL[kind];
        let (def, id, refs) = if pair {
            let (def, id) = fact_gene(kind, offset);
            (def, id, pair_refs())
        } else {
            let (def, id) = grouped(kind, offset);
            (def, id, ring_refs())
        };
        let coordinates = def.birth_coordinates(id, &refs, &crate::contracts::SensorContext::WIDEST);
        for c in &coordinates {
            let member = c.member.expect("every coordinate present");
            prop_assert_eq!(member_site(&def, member), (c.field, c.site));
        }
        let mut sites = coordinate_sites(&coordinates);
        let expected = if pair { 12 + facts().len() } else { 8 };
        prop_assert_eq!(sites.len(), expected);
        if !pair {
            for c in &coordinates {
                let channel = u8::try_from(c.field).expect("a ring channel");
                prop_assert_eq!(c.site, Site::Direction((channel + offset) % 8));
            }
        }
        let mut members = site_ofs(&def, id);
        sites.sort_unstable();
        members.sort_unstable();
        prop_assert_eq!(sites, members);
    }

    /// Removing one member makes exactly its coordinate a hole.
    #[test]
    fn a_removed_member_is_its_coordinate_absent(offset in 0u8..8, pick in 0usize..15) {
        let (mut def, id) = fact_gene(DirectedVoteKind::Move, offset);
        let refs = pair_refs();
        let members: Vec<_> = def.members(id).collect();
        let pick = pick % members.len();
        let site = site_ofs(&def, id)[pick];
        def.remove_edge(members[pick]);
        let absent: Vec<_> = def
            .birth_coordinates(id, &refs, &crate::contracts::SensorContext::WIDEST)
            .into_iter()
            .filter(|c| c.member.is_none())
            .map(|c| (c.field, c.site))
            .collect();
        prop_assert_eq!(absent, vec![site]);
    }
}

/// A pair gene lists every compass and fact coordinate present; a pair
/// whose reference no longer declares it has no coordinates.
#[test]
fn an_unresolvable_pair_has_no_coordinates() {
    let (def, id) = paired(DirectedVoteKind::Move, 0);
    let coordinates =
        def.birth_coordinates(id, &pair_refs(), &crate::contracts::SensorContext::WIDEST);
    let (directions, drives): (Vec<&BirthCoordinate>, Vec<_>) = coordinates
        .iter()
        .partition(|c| matches!(c.site, Site::Direction(_)));
    assert_eq!(directions.len(), 12);
    let fields: Vec<u16> = drives.iter().map(|c| c.field).collect();
    assert_eq!(fields, facts());
    assert!(coordinates.iter().all(|c| c.member.is_some()));
    assert!(def
        .birth_coordinates(id, &ring_refs(), &crate::contracts::SensorContext::WIDEST)
        .is_empty());
}

/// A bundle over the widest `ActionQueue` (65,536 fields) lists every birth
/// coordinate present: presence is a keyed lookup, not a scan of the members
/// per coordinate (quadratic at this width, about 2.15 billion comparisons).
#[test]
fn the_widest_queue_bundle_lists_every_coordinate_present() {
    // Arrange: one bundle over every queue field under the widest context,
    // built by `add_bundle`'s one ordered merge per sink.
    let refs = [InputReference::ActionQueue];
    let context = crate::contracts::SensorContext::WIDEST;
    let source = BundleSource::Sensor {
        ref_idx: 0,
        field_set: 0,
    };
    let set = source
        .resolve_in(&refs, &context)
        .expect("the queue resolves");
    let mut def = CgpGraphBackendDef::new_with_fixed_outputs();
    let wiring = *plans(&set).first().expect("an admissible plan");
    assert_eq!(wiring.coordinates(&set).len(), 65_536);
    let birth = BundleBirth {
        field_set: 0,
        wiring,
        scale: 0.0,
    };
    let (id, _) = def
        .add_bundle(source, set, birth)
        .expect("an admissible plan");

    // Act
    let births = def.birth_coordinates(id, &refs, &context);

    // Assert
    assert_eq!(births.len(), 65_536);
    assert!(births.iter().all(|c| c.member.is_some()));
}

/// A coordinate two members of its bundle sit on carries the first in
/// member order (sink order, then edge order).
#[test]
fn a_doubly_held_coordinate_carries_its_first_member() {
    // Arrange: a ring bundle, then a second member on its first coordinate,
    // appended after the original on the same sink.
    let (mut def, id) = grouped(DirectedVoteKind::Move, 3);
    let refs = ring_refs();
    let context = crate::contracts::SensorContext::WIDEST;
    let first = def.birth_coordinates(id, &refs, &context)[0];
    let original = first.member.expect("a new bundle's coordinate is present");
    let EdgeSurface::SinkInput(sink) = original.surface else {
        unreachable!("members sit on sinks")
    };
    let duplicate = CgpGraphBackendDef::new_member(id, RING_SOURCE, first.field);
    def.output_sinks.edit(sink, |inputs| inputs.push(duplicate));
    let appended = EdgeOccurrence::new(original.surface, def.output_sinks[sink].inputs.len() - 1);
    assert_eq!(member_site(&def, appended), (first.field, first.site));

    // Act
    let after = def.birth_coordinates(id, &refs, &context)[0];

    // Assert
    assert_eq!(after.member, Some(original));
}

// ── T25.F12: the detach table and the effective learning ────────────────────

fn learning_strategy() -> impl Strategy<Value = Learning> {
    (
        0usize..4,
        0.0f32..=1.0,
        0.01f32..=10.0,
        any::<bool>(),
        0.0f32..=1.0,
        proptest::option::of(0.0f32..=1.0),
    )
        .prop_map(
            |(rule, learning_rate, weight_clamp, lamarckian, retention, decay)| Learning {
                rule: HebbianRule::ALL[rule],
                learning_rate,
                weight_clamp,
                lamarckian,
                modulation: decay.map(|trace_decay| crate::genome::RewardModulationConfig {
                    reward_source: crate::contracts::OutcomeChannel::DamageDelta,
                    trace_decay,
                    expectation_rate: 0.0,
                }),
                retention,
            },
        )
}

fn policy_strategy() -> impl Strategy<Value = MemberPolicy> {
    prop_oneof![
        Just(MemberPolicy::Inherit),
        Just(MemberPolicy::Static),
        learning_strategy().prop_map(MemberPolicy::Own),
    ]
}

proptest! {
    /// T25.F12 invariant 8: detaching a member composes its weight
    /// bitwise and leaves it lone with the table's learning (`Own` its
    /// override, `Inherit` a copy of `member_default`, `Static` none) for
    /// any policy, `credits` and slots; `credits` is dropped and the other
    /// members keep their policies.
    #[test]
    fn detach_composes_bitwise_and_yields_the_tables_learning(
        member in 0usize..12,
        policy in policy_strategy(),
        credits in any::<bool>(),
        scale in -2.0f32..2.0,
        own in -2.0f32..2.0,
        scale_learning in proptest::option::of(learning_strategy()),
        member_default in proptest::option::of(learning_strategy()),
    ) {
        let (mut def, id) = paired(DirectedVoteKind::Move, 3);
        def.bundle_mut(id).set_scale(scale);
        def.bundle_mut(id).set_slot(LearningSlot::Scale, scale_learning);
        def.bundle_mut(id).set_slot(LearningSlot::MemberDefault, member_default);
        let members: Vec<EdgeOccurrence> = def.members(id).collect();
        let at = members[member % members.len()];
        def.edge_mut(at).set_weight(own);
        def.edge_mut(at).set_policy(policy);
        def.edge_mut(at).set_credits(credits);
        let pattern = def.pattern(at, &pair_refs());
        let siblings: Vec<Membership> = members
            .iter()
            .filter(|&&m| m != at)
            .map(|&m| def.edge_at(m).membership().unwrap())
            .collect();
        let (moved, removed, _) = detach(&mut def, at, &pair_refs());
        prop_assert!(!removed);
        let edge = def.edge_at(moved);
        prop_assert_eq!(edge.own_weight().to_bits(), compose(own, scale, pattern).to_bits());
        let want = match policy {
            MemberPolicy::Own(learning) => Some(learning),
            MemberPolicy::Inherit => member_default,
            MemberPolicy::Static => None,
        };
        prop_assert_eq!(edge.role(), EdgeRole::Lone(want));
        let after: Vec<Membership> = def
            .members(id)
            .map(|m| def.edge_at(m).membership().unwrap())
            .collect();
        prop_assert_eq!(after, siblings);
        prop_assert_eq!(def.bundles()[id.index()].scale_learning(), scale_learning);
    }

    /// T25.F12 invariant 4: the layout's effective learning for a member is
    /// its override when `Own`, `member_default` or none when `Inherit`,
    /// none when `Static`; it lists the member as a contributor exactly when
    /// it credits a bundle with `scale_learning`.
    #[test]
    fn the_layouts_effective_learning_follows_the_policy(
        policies in proptest::collection::vec((policy_strategy(), any::<bool>()), 12),
        scale_learning in proptest::option::of(learning_strategy()),
        member_default in proptest::option::of(learning_strategy()),
    ) {
        let (mut def, id) = paired(DirectedVoteKind::Move, 3);
        def.bundle_mut(id).set_slot(LearningSlot::Scale, scale_learning);
        def.bundle_mut(id).set_slot(LearningSlot::MemberDefault, member_default);
        let members: Vec<EdgeOccurrence> = def.members(id).collect();
        for (&at, &(policy, credits)) in members.iter().zip(&policies) {
            def.edge_mut(at).set_policy(policy);
            def.edge_mut(at).set_credits(credits);
        }
        let layout = LearningLayout::of(&def, &pair_refs());
        for (&at, &(policy, credits)) in members.iter().zip(&policies) {
            let want = match policy {
                MemberPolicy::Own(learning) => Some(learning),
                MemberPolicy::Inherit => member_default,
                MemberPolicy::Static => None,
            };
            let got = layout
                .edges
                .iter()
                .find(|learner| learner.occurrence == at)
                .map(|learner| learner.learning);
            prop_assert_eq!(got, want);
            let contributes = layout
                .scales
                .iter()
                .any(|scale| scale.contributors.iter().any(|c| c.occurrence == at));
            prop_assert_eq!(contributes, credits && scale_learning.is_some());
        }
        prop_assert_eq!(layout.scales.len(), usize::from(scale_learning.is_some()));
        // The lone independent edge never learns here.
        prop_assert!(layout.edges.iter().all(|learner| learner.member.is_some()));
    }
}

// ── The whole catalog at deserialization (T30.F12) ──────────────────────────

fn founder_def() -> CgpGraphBackendDef {
    crate::creature::cgp_founder::build_cgp_founder_graph_with_thresholds(0.5, 100, 500)
}

/// A founder def serializes, deserializes and serializes again to the same
/// bytes.
#[test]
fn a_founder_def_round_trips_byte_identically() {
    let json = serde_json::to_string(&founder_def()).unwrap();
    let decoded: CgpGraphBackendDef = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, founder_def());
    assert_eq!(serde_json::to_string(&decoded).unwrap(), json);
}

/// A sink list that is not the fixed catalog in catalog order fails to
/// deserialize, with an error naming the catalog: missing, extra, reordered,
/// duplicated, or of a kind outside the catalog.
#[test]
fn any_other_sink_list_is_rejected_at_deserialization() {
    type Edit = fn(&mut Vec<serde_json::Value>);
    let edits: [(&str, Edit); 5] = [
        ("missing", |sinks| {
            sinks.pop();
        }),
        ("extra", |sinks| {
            let last = sinks.last().unwrap().clone();
            sinks.push(last);
        }),
        ("reordered", |sinks| sinks.swap(0, 1)),
        ("duplicated", |sinks| sinks[1] = sinks[0].clone()),
        ("outside the catalog", |sinks| {
            sinks[0]["kind"] =
                serde_json::json!({ "CustomOutput": crate::genome::cgp::CUSTOM_OUTPUT_COUNT });
        }),
    ];
    for (name, edit) in edits {
        let mut value = serde_json::to_value(founder_def()).unwrap();
        let serde_json::Value::Array(sinks) = &mut value["output_sinks"] else {
            panic!("output_sinks is a list");
        };
        edit(sinks);
        let error = serde_json::from_value::<CgpGraphBackendDef>(value)
            .expect_err(name)
            .to_string();
        assert!(
            error.contains(&format!(
                "fixed {}-sink catalog in catalog order",
                crate::genome::cgp::FIXED_SINK_COUNT
            )),
            "{name}: {error}"
        );
    }
}

/// One generated sink edge: a lone edge, or a member of `bundle` reading
/// memory slot `field` (a compute-node source, keyed `u16::MAX`, when
/// `field` is 16). Its weight tags it.
fn generated_edge(bundle: Option<u16>, field: u8, tag: usize) -> GraphEdge {
    let source = if field >= 16 {
        GraphSource::ComputeNode(0)
    } else {
        GraphSource::SharedMemory {
            slot: field,
            previous: false,
        }
    };
    GraphEdge {
        source,
        own_weight: tag as f32,
        role: bundle.map_or(EdgeRole::Lone(None), |bundle| {
            EdgeRole::Member(Membership {
                bundle: BundleId::new(bundle),
                policy: MemberPolicy::Static,
                credits: false,
            })
        }),
    }
}

/// A tagged origin, so the merge is seen to keep each origin beside its edge.
fn generated_origin(sink: usize, tag: usize) -> Origin {
    Origin::Copy(LearnableKey::Edge(EdgeOccurrence::new(
        EdgeSurface::SinkInput(sink),
        tag,
    )))
}

/// The reference insertion: one member at the first member of greater key,
/// shifting the edges and the origin row.
fn insert_one(
    def: &mut CgpGraphBackendDef,
    map: &mut OriginRows,
    sink: usize,
    (edge, origin): (GraphEdge, Origin),
) {
    let key = CgpGraphBackendDef::member_key(&edge);
    let at = def.output_sinks.edit(sink, |inputs| {
        let at = inputs
            .iter()
            .position(|other| {
                other.membership().is_some() && CgpGraphBackendDef::member_key(other) > key
            })
            .unwrap_or(inputs.len());
        inputs.insert(at, edge);
        at
    });
    map.sinks[sink].insert(at, origin);
}

proptest! {
    /// The ordered merge equals inserting the batch one member at a time,
    /// equal keys and compute-node sources included, and the one-pass
    /// partition equals removing a bundle's members one at a time: the
    /// edges, the origin rows and the taken list.
    #[test]
    fn the_merge_and_partition_equal_one_member_at_a_time(
        lone in 0usize..4,
        existing in prop::collection::vec((0u16..3, 0u8..17), 0..12),
        batch in prop::collection::vec((0u16..3, 0u8..17), 0..12),
        taken_bundle in 0u16..3,
    ) {
        // Arrange: lone edges, then an I10 run built one member at a time.
        let wiring = Wiring::Plain { sink: VoteSink::Eat };
        let sink = CgpGraphBackendDef::site_sink(&wiring, Site::Sink).expect("the Eat sink");
        let mut def = CgpGraphBackendDef::new_with_fixed_outputs();
        for _ in 0..3 {
            def.bundles.push(Bundle::new(BundleSource::Memory { previous: false }, wiring));
        }
        let mut map = OriginRows::identity(&def);
        for tag in 0..lone {
            def.output_sinks.edit(sink, |inputs| inputs.push(generated_edge(None, 0, tag)));
            map.sinks[sink].push(generated_origin(sink, tag));
        }
        for (i, &(bundle, field)) in existing.iter().enumerate() {
            let tag = lone + i;
            let member = (generated_edge(Some(bundle), field, tag), generated_origin(sink, tag));
            insert_one(&mut def, &mut map, sink, member);
        }
        let first = lone + existing.len();
        let members: Vec<_> = batch
            .iter()
            .enumerate()
            .map(|(i, &(bundle, field))| {
                (generated_edge(Some(bundle), field, first + i), generated_origin(sink, first + i))
            })
            .collect();
        let (mut merged, mut merged_map) = (def.clone(), map.clone());

        // Act
        merged.insert_members(
            members
                .iter()
                .cloned()
                .map(|(edge, origin)| (edge, Site::Sink, origin))
                .collect(),
            &mut merged_map,
        );
        for member in members {
            insert_one(&mut def, &mut map, sink, member);
        }

        // Assert
        prop_assert_eq!(&merged.output_sinks[sink].inputs, &def.output_sinks[sink].inputs);
        prop_assert_eq!(&merged_map.sinks, &map.sinks);

        // Act: take one bundle's members both ways.
        let bundle = BundleId::new(taken_bundle);
        let taken = merged.take_members(bundle, &mut merged_map);
        let mut expected = Vec::new();
        let mut index = 0;
        while index < def.output_sinks[sink].inputs.len() {
            if def.output_sinks[sink].inputs[index].is_member_of(bundle) {
                let edge = def.output_sinks.edit(sink, |inputs| inputs.remove(index));
                expected.push((edge, Site::Sink, map.sinks[sink].remove(index)));
            } else {
                index += 1;
            }
        }

        // Assert
        prop_assert_eq!(taken, expected);
        prop_assert_eq!(&merged.output_sinks[sink].inputs, &def.output_sinks[sink].inputs);
        prop_assert_eq!(&merged_map.sinks, &map.sinks);
    }
}

// ── Sparse sink storage (T33.F03) ────────────────────────────────────────────

/// The 136-record catalog list the logical reads yield.
fn dense_sinks(def: &CgpGraphBackendDef) -> Vec<OutputSink> {
    def.output_sinks().iter().cloned().collect()
}

/// Invariant 3: every logical read agrees with the 136-record list `iter()`
/// yields, and the JSON deserializes back to an equal graph.
fn assert_logical_reads(def: &CgpGraphBackendDef) -> Result<(), TestCaseError> {
    let sinks = def.output_sinks();
    prop_assert!(sinks.storage_holds(), "invariant 1: {:?}", sinks.index);
    let dense = dense_sinks(def);
    prop_assert_eq!(dense.len(), FIXED_SINK_COUNT);
    prop_assert_eq!(sinks.len(), FIXED_SINK_COUNT);
    for (i, (sink, kind)) in dense.iter().zip(OutputSinkKind::catalog()).enumerate() {
        prop_assert_eq!(sink.kind, kind);
        prop_assert_eq!(&sinks[i], sink);
        prop_assert_eq!(sinks.get(i), Some(sink));
        prop_assert_eq!(def.sink(kind), sink);
    }
    prop_assert_eq!(sinks.get(FIXED_SINK_COUNT), None);
    let wired: Vec<(usize, OutputSink)> =
        sinks.wired().map(|(i, sink)| (i, sink.clone())).collect();
    let expected: Vec<(usize, OutputSink)> = dense
        .iter()
        .cloned()
        .enumerate()
        .filter(|(_, sink)| !sink.inputs.is_empty())
        .collect();
    prop_assert_eq!(&wired, &expected);
    prop_assert_eq!(sinks.records.len(), expected.len());
    let compute = def
        .compute_nodes()
        .iter()
        .enumerate()
        .flat_map(|(i, node)| (0..node.inputs.len()).map(move |index| compute(i, index)));
    let dense_sites: Vec<EdgeOccurrence> = compute
        .chain(dense.iter().enumerate().flat_map(|(i, sink)| {
            (0..sink.inputs.len()).map(move |index| sink_occurrence(i, index))
        }))
        .collect();
    prop_assert_eq!(def.edge_sites().collect::<Vec<_>>(), dense_sites);
    prop_assert_eq!(
        def.enters_visit(),
        !def.compute_nodes().is_empty() || !expected.is_empty()
    );
    prop_assert_eq!(format!("{sinks:?}"), format!("{dense:?}"));
    let json = serde_json::to_value(def).unwrap();
    prop_assert_eq!(
        &json["output_sinks"],
        &serde_json::to_value(&dense).unwrap()
    );
    let decoded: CgpGraphBackendDef = serde_json::from_value(json).unwrap();
    prop_assert_eq!(&decoded, def);
    Ok(())
}

/// One of the container's public sink and bundle edits; each `pick` selects
/// modulo what the graph holds and skips when it holds nothing.
#[derive(Debug, Clone)]
enum SparseEdit {
    Push { sink: usize, weight: f32 },
    Remove { pick: usize },
    Retarget { pick: usize },
    Split { pick: usize },
    SetWeight { pick: usize, weight: f32 },
    Replace { sink: usize, inputs: Vec<GraphEdge> },
    AddRing { kind: usize, offset: u8 },
    RemoveBundle { pick: usize },
    Relocate { pick: usize, offset: u8 },
    Detach { pick: usize },
}

fn sparse_edit_strategy() -> impl Strategy<Value = SparseEdit> {
    let sink = 0..FIXED_SINK_COUNT;
    prop_oneof![
        (sink.clone(), -4.0f32..4.0).prop_map(|(sink, weight)| SparseEdit::Push { sink, weight }),
        any::<usize>().prop_map(|pick| SparseEdit::Remove { pick }),
        any::<usize>().prop_map(|pick| SparseEdit::Retarget { pick }),
        any::<usize>().prop_map(|pick| SparseEdit::Split { pick }),
        (any::<usize>(), -4.0f32..4.0)
            .prop_map(|(pick, weight)| SparseEdit::SetWeight { pick, weight }),
        (sink, edges_strategy()).prop_map(|(sink, inputs)| SparseEdit::Replace { sink, inputs }),
        (0usize..3, 0u8..8).prop_map(|(kind, offset)| SparseEdit::AddRing { kind, offset }),
        any::<usize>().prop_map(|pick| SparseEdit::RemoveBundle { pick }),
        (any::<usize>(), 0u8..8).prop_map(|(pick, offset)| SparseEdit::Relocate { pick, offset }),
        any::<usize>().prop_map(|pick| SparseEdit::Detach { pick }),
    ]
}

fn picked<T: Copy>(items: &[T], pick: usize) -> Option<T> {
    (!items.is_empty()).then(|| items[pick % items.len()])
}

fn apply_sparse_edit(def: &mut CgpGraphBackendDef, edit: SparseEdit) {
    let refs = ring_refs();
    let sites = sink_edge_sites(def);
    let bundles: Vec<BundleId> = def.indexed_bundles().map(|(id, _)| id).collect();
    match edit {
        SparseEdit::Push { sink, weight } => {
            def.push_edge(
                EdgeSurface::SinkInput(sink),
                GraphEdge::new(leaf(0), weight),
            );
        }
        SparseEdit::Remove { pick } => {
            if let Some(site) = picked(&sites, pick) {
                def.remove_edge(site);
            }
        }
        SparseEdit::Retarget { pick } => {
            if let Some(site) = picked(&sites, pick) {
                def.retarget_edge(site, leaf(0), &refs);
            }
        }
        SparseEdit::Split { pick } => {
            if let Some(site) = picked(&sites, pick) {
                let identity = ComputeNode::new(ComputeNodeKind::Add, Vec::new());
                def.split_edge(site, identity, &refs);
            }
        }
        SparseEdit::SetWeight { pick, weight } => {
            if let Some(site) = picked(&sites, pick) {
                def.edge_mut(site).set_weight(weight);
            }
        }
        SparseEdit::Replace { sink, inputs } => {
            // A sink holding members keeps them: the bundle invariants.
            if def.output_sinks()[sink]
                .inputs
                .iter()
                .all(|edge| edge.membership().is_none())
            {
                let kind = OutputSinkKind::at_catalog_index(sink).expect("a catalog sink");
                *def = def.clone().with_sink_inputs(kind, inputs);
            }
        }
        SparseEdit::AddRing { kind, offset } => {
            def.add_ring_bundle(RING, DirectedVoteKind::ALL[kind], offset);
        }
        SparseEdit::RemoveBundle { pick } => {
            if let Some(bundle) = picked(&bundles, pick) {
                def.remove_bundle(bundle);
            }
        }
        SparseEdit::Relocate { pick, offset } => {
            if let Some(bundle) = picked(&bundles, pick) {
                let Wiring::Ring { kind, .. } = def.bundles()[bundle.index()].wiring else {
                    panic!("every generated bundle is a ring");
                };
                def.relocate_bundle(bundle, ring_wiring(kind, offset));
            }
        }
        SparseEdit::Detach { pick } => {
            let members: Vec<EdgeOccurrence> = sites
                .into_iter()
                .filter(|&site| def.edge_at(site).membership().is_some())
                .collect();
            if let Some(member) = picked(&members, pick) {
                let pattern = def.pattern(member, &refs);
                def.detach_at(member, pattern);
            }
        }
    }
}

proptest! {
    /// Random sequences of sink and bundle edits keep the sparse storage's
    /// invariant 1 after each edit, and every logical read agrees with the
    /// 136-record catalog list (invariant 3).
    #[test]
    fn sparse_sink_edits_keep_the_storage_and_the_logical_reads(
        base in def_strategy(),
        edits in prop::collection::vec(sparse_edit_strategy(), 0..24),
    ) {
        let mut def = base;
        assert_logical_reads(&def)?;
        for edit in edits {
            apply_sparse_edit(&mut def, edit);
            assert_logical_reads(&def)?;
        }
    }
}

#[test]
fn an_unwired_kind_reads_as_its_empty_record_of_that_kind() {
    let def = CgpGraphBackendDef::new_with_fixed_outputs();
    assert!(def.output_sinks().records.is_empty());
    assert_eq!(def.output_sinks().wired().count(), 0);
    for (i, kind) in OutputSinkKind::catalog().enumerate() {
        let sink = &def.output_sinks()[i];
        assert_eq!(sink.kind, kind);
        assert!(sink.inputs.is_empty());
        assert_eq!(def.sink(kind), sink);
    }
    assert!(def.output_sinks().get(FIXED_SINK_COUNT).is_none());
}

#[test]
fn pushing_into_an_unwired_kind_materializes_it_and_removing_its_last_edge_drops_it() {
    let mut def = CgpGraphBackendDef::new_with_fixed_outputs();
    let eat = OutputSinkKind::ActionVote(VoteSink::Eat);
    let surface = def.sink_surface(eat);
    def.push_edge(surface, GraphEdge::new(leaf(0), 0.5));
    let wired: Vec<usize> = def.output_sinks().wired().map(|(i, _)| i).collect();
    assert_eq!(wired, vec![eat.catalog_index()]);
    assert_eq!(def.output_sinks().records.len(), 1);
    assert_eq!(def.sink(eat).inputs.len(), 1);

    def.remove_edge(EdgeOccurrence::new(surface, 0));

    assert!(def.output_sinks().records.is_empty());
    assert!(def.output_sinks().index.iter().all(|&at| at == u8::MAX));
    assert_eq!(def, CgpGraphBackendDef::new_with_fixed_outputs());
}

#[test]
fn replacing_a_sinks_inputs_with_none_drops_its_record() {
    let eat = OutputSinkKind::ActionVote(VoteSink::Eat);
    let def = CgpGraphBackendDef::new_with_fixed_outputs()
        .with_sink_inputs(eat, vec![GraphEdge::new(leaf(0), 0.5)]);
    assert_eq!(def.output_sinks().records.len(), 1);

    let def = def.with_sink_inputs(eat, Vec::new());

    assert!(def.output_sinks().records.is_empty());
}

#[test]
fn a_json_round_trip_of_a_sparse_graph_emits_every_sink_and_rebuilds_the_records() {
    let def = CgpGraphBackendDef::new_with_fixed_outputs()
        .with_sink_inputs(
            OutputSinkKind::CustomOutput(3),
            vec![GraphEdge::new(leaf(0), 0.5)],
        )
        .with_sink_inputs(
            OutputSinkKind::ActionVote(VoteSink::Eat),
            vec![GraphEdge::new(leaf(1), -1.0)],
        );

    let json = serde_json::to_value(&def).unwrap();
    let decoded: CgpGraphBackendDef = serde_json::from_value(json.clone()).unwrap();

    assert_eq!(
        json["output_sinks"].as_array().unwrap().len(),
        FIXED_SINK_COUNT
    );
    assert_eq!(decoded.output_sinks().records, def.output_sinks().records);
    assert_eq!(decoded.output_sinks().records.len(), 2);
    assert_eq!(decoded, def);
}

#[test]
fn a_node_with_w_wired_sinks_stores_w_records_behind_24_inline_bytes() {
    let def = founder_def();
    let w = def
        .output_sinks()
        .iter()
        .filter(|sink| !sink.inputs.is_empty())
        .count();
    assert!(w > 0 && w < FIXED_SINK_COUNT);
    assert_eq!(def.output_sinks().records.len(), w);
    assert_eq!(std::mem::size_of::<OutputSinks>(), 24);
}
