import { describe, expect, it } from "vitest";
import type { SamplerPosition } from "../../../stores/samplePlayback.ts";
import { annotation } from "../../../test/brainFixtures.ts";
import {
	zeroDecisionInputs,
	zeroKindCounts,
	zeroRing,
	zeroVotes,
} from "../../../test/traceFixtures.ts";
import type { BrainView } from "../../../types/generated/BrainView.ts";
import type { ExecutionSamplePayload } from "../../../types/generated/ExecutionSamplePayload.ts";
import { deriveTraceFocus } from "./traceFocus.ts";

const genome: BrainView = {
	entry_node_id: 1,
	nodes: [
		{
			node_id: 1,
			annotation: annotation(),
			input_refs: [{ family: "world", key: "FoodHere" }],
			targets: [
				{ target_id: 2, slot: 0, gate_bias: 0.0 },
				{ target_id: 4, slot: 1, gate_bias: 0.0 },
			],
			backend: {
				Vm: {
					register_count: 1,
					constants: [],
					program: [{ WriteRouteGate: { slot: 0, src: 0 } }, "Halt"],
				},
			},
		},
		{
			node_id: 2,
			annotation: annotation(),
			input_refs: [{ family: "upstream", key: "UpstreamSlot", slot: 0 }],
			targets: [],
			backend: {
				Graph: {
					bundles: [],
					compute_nodes: [],
					output_sinks: [{ kind: { RouterGate: 0 }, edges: [] }],
				},
			},
		},
		{
			node_id: 4,
			annotation: annotation(),
			input_refs: [{ family: "upstream", key: "UpstreamSlot", slot: 0 }],
			targets: [],
			backend: {
				Vm: {
					register_count: 1,
					constants: [],
					program: ["Halt"],
				},
			},
		},
	],
};

const sample: ExecutionSamplePayload = {
	creature_id: 44,
	ticks: [
		{
			tick_number: 12,
			heading: "N",
			energy_before: 10,
			energy_after: 9,
			static_inputs: {
				food_here: 1,
				neighbor_food: zeroRing(),
				neighbor_barrier: zeroRing(),
				neighbor_occupied: zeroRing(),
				age_ticks: 8,
				carried: [0, 0, 0, 0],
				previous_outcome: [0, 0, 0, 0],
			},
			hops: [
				{
					hop_index: 0,
					pass_index: 0,
					vote_contribution: zeroVotes(),
					decision_inputs: zeroDecisionInputs(),
					node_id: 1,
					input_refs: [{ family: "world", key: "FoodHere" }],
					upstream_slots: [1],
					energy_before: 10,
					energy_after: 9.5,
					output_slots: [0.7],
					route: { gate_scores: [], selected_target_idx: 1, selected_target_id: 4 },
					backend_trace: {
						Vm: {
							register_count: 1,
							constants: [],
							steps: [
								{
									pc: 0,
									instruction: { WriteRouteGate: { slot: 0, src: 0 } },
									energy_cost: 0.1,
									energy_after: 9.9,
									register_changes: [],
								},
							],
							final_registers: [0.7],
							final_payload: [],
							slot_writes: [],
						},
					},
				},
			],
			passes: [],
			final_actions: ["NoOp"],
			termination_reason: "NoDecision",
			debug_perception: null,
			priority_bid: 0,
			signal_writes: [null, null, null, null, null, null, null, null],
			commit_counts: zeroKindCounts(),
		},
	],
};

const position: SamplerPosition = {
	tickIndex: 0,
	hopIndex: 0,
	detailIndex: 0,
};

describe("deriveTraceFocus", () => {
	it("derives active node and selected route target from the current hop", () => {
		const focus = deriveTraceFocus(genome, sample, position);

		expect(focus.activeNodeId).toBe(1);
		expect(focus.activeEdgeId).toBe("1->4");
		expect(focus.routeTargetId).toBe(4);
		expect(focus.currentTickNumber).toBe(12);
		expect(focus.currentHopIndex).toBe(0);
		expect(focus.backendLabel).toBe("VM");
	});

	it("returns an idle focus model when no sample is loaded", () => {
		const focus = deriveTraceFocus(genome, null, position);

		expect(focus.activeNodeId).toBeNull();
		expect(focus.activeEdgeId).toBeNull();
		expect(focus.routeTargetId).toBeNull();
		expect(focus.currentTickNumber).toBeNull();
	});

	it("disambiguates duplicate route targets when deriving the active edge id", () => {
		const routeNode = genome.nodes[0];
		const graphNode = genome.nodes[1];
		const terminalNode = genome.nodes[2];
		const sourceTick = sample.ticks[0];
		const sourceHop = sourceTick?.hops[0];
		if (!routeNode || !graphNode || !terminalNode || !sourceTick || !sourceHop) {
			throw new Error("missing duplicate-route trace fixture");
		}

		const duplicateGenome: BrainView = {
			...genome,
			nodes: [
				{
					...routeNode,
					targets: [
						{ target_id: 4, slot: 0, gate_bias: 0.0 },
						{ target_id: 4, slot: 1, gate_bias: 0.0 },
					],
				},
				graphNode,
				terminalNode,
			],
		};
		const duplicateSample: ExecutionSamplePayload = {
			...sample,
			ticks: [
				{
					...sourceTick,
					hops: [
						{
							...sourceHop,
							route: {
								gate_scores: [],
								selected_target_idx: 1,
								selected_target_id: 4,
							},
						},
					],
				},
			],
		};

		const focus = deriveTraceFocus(duplicateGenome, duplicateSample, position);

		expect(focus.activeEdgeId).toBe("1->4#1");
	});
});
