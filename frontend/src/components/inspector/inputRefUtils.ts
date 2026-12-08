import type { InputKey } from "../../types/generated/InputKey.ts";
import type { InputRef } from "../../types/generated/InputRef.ts";
import type { WorldAction } from "../../types/generated/WorldAction.ts";
import { VOTE_KINDS, voteSinkFromIndex } from "../../types/vote-sinks.ts";
import directionPairsFixture from "./directionPairs.json";
import { directionName, directionWord } from "./directions.ts";
import nearbyFields from "./nearbyFields.json";
import ringSensorsFixture from "./ringSensors.json";
import { actionCodeLegend, formatVoteSink } from "./voteSinks.ts";

export { directionName } from "./directions.ts";

export function formatAction(action: WorldAction | null | undefined): string {
	if (!action) return "?";
	if (typeof action === "string") return action;
	if ("Eat" in action) return `Eat(food${action.Eat.type_idx})`;
	if ("Move" in action) return `Move(${action.Move})`;
	if ("Reproduce" in action) return `Reproduce(${action.Reproduce.direction})`;
	if ("StealEnergy" in action) return `Steal(${action.StealEnergy.direction})`;
	if ("GiveEnergy" in action) return `Give(${action.GiveEnergy.direction})`;
	return "?";
}

export function formatActionList(actions: WorldAction[] | null | undefined): string {
	if (!actions || actions.length === 0) return "NoOp";
	if (actions.length === 1) return formatAction(actions[0]);
	return `${formatAction(actions[0])} +${actions.length - 1}`;
}

interface SubField {
	name: string;
	description: string;
}

const NONE_VISIBLE = " 0 when none visible.";

/** Offset-to-nearest tooltip; offsets are fractions of the vision radius. */
function nearestOffset(axis: "x" | "y", thing: string, none: string): string {
	const sign = axis === "x" ? "+ east, − west" : "+ south, − north";
	return `${axis.toUpperCase()} offset to the nearest ${thing}, as a fraction of vision radius (${sign}).${none}`;
}

/** One `(x, y)` offset pair a world family declares and the thing's facts. */
export interface DirectionPair {
	x: number;
	y: number;
	facts: readonly number[];
}

/** `WorldInputKey::direction_pairs()`, from the fixture v3-core pins. */
const DIRECTION_PAIRS: Record<string, readonly DirectionPair[]> = directionPairsFixture;

/** The pairs `ref` declares; none for a non-world reference. */
export function directionPairs(ref: InputRef | undefined): readonly DirectionPair[] {
	if (ref?.family !== "world") return [];
	return DIRECTION_PAIRS[ref.key] ?? [];
}

/** Area summary sub-fields, in the index order of `perception.rs`. */
const AREA_FIELDS: Record<string, readonly SubField[]> = {
	AreaFoodSummary: [
		{ name: "amount", description: "Total food in view, as a fraction of the view's capacity." },
		{ name: "gradX", description: "Which side holds more food: + east, − west." },
		{ name: "gradY", description: "Which side holds more food: + south, − north." },
		{ name: "nearestDx", description: nearestOffset("x", "food", "") },
		{ name: "nearestDy", description: nearestOffset("y", "food", "") },
		{
			name: "nearestDist",
			description:
				"Distance to the nearest food (0 = on this cell, 1 = edge of view). Also 0 when no food is visible.",
		},
		{ name: "max", description: "Richest single cell in view (0 to 1)." },
	],
	AreaBarrierSummary: [
		{ name: "density", description: "Share of the view that is barrier (0 to 1)." },
		{ name: "adjacent", description: "Share of the 8 neighboring cells that are barrier." },
		{ name: "gradX", description: "Which side holds more barrier: + east, − west." },
		{ name: "gradY", description: "Which side holds more barrier: + south, − north." },
		{ name: "nearestDx", description: nearestOffset("x", "barrier", NONE_VISIBLE) },
		{ name: "nearestDy", description: nearestOffset("y", "barrier", NONE_VISIBLE) },
		{
			name: "nearestDist",
			description: "Distance to the nearest barrier (1 = edge of view). 0 when none visible.",
		},
	],
	AreaOccupancySummary: [
		{ name: "count", description: "Other creatures in view, as a share of the view's cells." },
		{ name: "centerX", description: "Average x of the creatures in view: + east, − west." },
		{ name: "centerY", description: "Average y of the creatures in view: + south, − north." },
		{ name: "nearestDx", description: nearestOffset("x", "creature", NONE_VISIBLE) },
		{ name: "nearestDy", description: nearestOffset("y", "creature", NONE_VISIBLE) },
		{
			name: "nearestDist",
			description: "Distance to the nearest creature (1 = edge of view). 0 when none visible.",
		},
		{ name: "crowding", description: "How crowded the view is, closer creatures counting more." },
	],
};

const OUTCOME_FIELDS: readonly SubField[] = [
	{
		name: "energy",
		description: "Energy change over the last tick, as a fraction of max energy (−1 to 1).",
	},
	{
		name: "success",
		description: "Share of last tick's attempted actions that succeeded (0 if none attempted).",
	},
	{
		name: "damage",
		description:
			"Energy stolen from this creature last tick, as a negative fraction of max energy.",
	},
	{ name: "offspring", description: "Offspring born last tick (a raw count)." },
];

const QUEUE_FIELDS: readonly SubField[] = [
	{ name: "type", description: `Action code: ${actionCodeLegend()}.` },
	{ name: "param0", description: "Direction index (N=0 … NW=7); for Eat, the food type." },
	{ name: "param1", description: "Reproduce: energy share given; StealEnergy: effort modifier." },
];

const ORDINALS = ["nearest", "2nd-nearest", "3rd-nearest", "4th-nearest"] as const;
const QUEUE_ORDINALS = ["1st", "2nd", "3rd", "4th", "5th", "6th", "7th", "8th"] as const;

/** Every input's name and plain-words explanation, by its key: the one
 * label map, so an unlabeled or unknown key fails to type-check. A world
 * sensor's view is the (2r+1)² square around the creature (r = vision
 * radius, default 5); barriers block line of sight. */
const INPUT_LABELS: Record<InputKey, InputDescription> = {
	FoodHere: { label: "FoodHere", description: "Food on the creature's own cell (0 to 1)." },
	NeighborFoodRing: {
		label: "FoodRing",
		description: "Food on each of the 8 neighboring cells (0 to 1).",
	},
	NeighborBarrierRing: {
		label: "BarrierRing",
		description: "Whether each of the 8 neighboring cells is a barrier (1) or open (0).",
	},
	NeighborOccupiedRing: {
		label: "OccRing",
		description: "Whether another creature stands on each of the 8 neighboring cells.",
	},
	AgeTicks: { label: "Age", description: "Age as a fraction of the reference age (caps at 1)." },
	OwnRed: { label: "OwnRed", description: "Own red: this creature's own red channel (0 to 1)." },
	OwnGreen: {
		label: "OwnGreen",
		description: "Own green: this creature's own green channel (0 to 1).",
	},
	OwnBlue: {
		label: "OwnBlue",
		description: "Own blue: this creature's own blue channel (0 to 1).",
	},
	CarriedSlot0: {
		label: "Carry0",
		description: "What carry slot 0 holds: 0 empty, 1 a bite of food.",
	},
	CarriedSlot1: {
		label: "Carry1",
		description: "What carry slot 1 holds: 0 empty, 1 a bite of food.",
	},
	CarriedSlot2: {
		label: "Carry2",
		description: "What carry slot 2 holds: 0 empty, 1 a bite of food.",
	},
	CarriedSlot3: {
		label: "Carry3",
		description: "What carry slot 3 holds: 0 empty, 1 a bite of food.",
	},
	OwnSignals: {
		label: "OwnSignal",
		description: "The signals this creature holds, as its neighbours see them (0 until written).",
	},
	EnergyCurrent: { label: "Energy", description: "Current energy as a fraction of max energy." },
	EnergyConsumedThisTick: {
		label: "EnergySpent",
		description: "Energy spent so far this tick, as a fraction of max energy.",
	},
	ActionQueue: {
		label: "Queue",
		description: "Actions already committed this tick (empty in the first pass).",
	},
	AreaFoodSummary: { label: "AreaFood", description: "Summary of the food the creature can see." },
	AreaBarrierSummary: {
		label: "AreaBarrier",
		description: "Summary of the barriers the creature can see.",
	},
	NearbyCreature: {
		label: "Nearby",
		description: "Position, vitals, kinship and colour of the 4 nearest visible creatures.",
	},
	AreaOccupancySummary: {
		label: "AreaOcc",
		description: "Summary of the other creatures the creature can see.",
	},
	ActionVotes: { label: "Votes", description: "This pass's running vote for each action." },
	PreviousPassVotes: {
		label: "PrevVotes",
		description: "The votes at the end of the previous pass (0 in the first pass).",
	},
	CommitCounts: {
		label: "Commits",
		description: "How many times each action kind has been committed this tick.",
	},
	HopsThisTick: {
		label: "Hops",
		description: "Mesh nodes run so far this tick, this one included (a raw count).",
	},
	PreviousOutcome: { label: "PrevOutcome", description: "How the last tick went." },
	// `busSlot` prefixes this description with the slot it names.
	UpstreamSlot: {
		label: "Bus",
		description: "the value the previous mesh node wrote there (0 at tick start).",
	},
	UpstreamBus: {
		label: "Bus",
		description: "Every bus slot: the values the previous mesh node wrote there (0 at tick start).",
	},
};

/** The neighbor-ring world families, from the fixture v3-core pins. */
const RING_SENSORS: ReadonlySet<string> = new Set(ringSensorsFixture);

/** True if the given World key is a ring sensor (compound with 8 directional sub-values). */
export function isRingSensor(worldKey: string): boolean {
	return RING_SENSORS.has(worldKey);
}

/** A readable name for an input and a plain-words explanation for its tooltip. */
export interface InputDescription {
	label: string;
	description: string;
}

/** A typed food sensor's description suffix; empty for any other input. */
function foodNote(ref: InputRef): string {
	return ref.food_type === undefined ? "" : ` Food type ${ref.food_type} only.`;
}

/** Describe a whole input reference (no sub-value selected). */
export function describeWholeInputRef(ref: InputRef): InputDescription {
	if (ref.key === "UpstreamSlot") return busSlot(ref.slot ?? 0);
	const whole = INPUT_LABELS[ref.key];
	if (ref.food_type === undefined) return whole;
	return {
		label: `${whole.label}[t${ref.food_type}]`,
		description: `${whole.description}${foodNote(ref)}`,
	};
}

/** One bus slot, read whole by `UpstreamSlot` or as a field of `UpstreamBus`. */
function busSlot(slot: number): InputDescription {
	const { label, description } = INPUT_LABELS.UpstreamSlot;
	return { label: `${label}[${slot}]`, description: `${label} slot ${slot}: ${description}` };
}

export function formatInputRef(ref: InputRef): string {
	return describeWholeInputRef(ref).label;
}

/** Name one sub-value of an input: a direction, rank or field, never a bare
 * index. Scalars stay bare; an index past the compound's width shows raw. */
export function describeInputRef(ref: InputRef, subIdx: number): InputDescription {
	const whole = describeWholeInputRef(ref);
	const raw = (): InputDescription => ({
		label: subIdx > 0 ? `${whole.label}[${subIdx}]` : whole.label,
		description: whole.description,
	});

	if (ref.family === "decision" || ref.family === "action_queue") {
		switch (ref.key) {
			case "ActionVotes":
			case "PreviousPassVotes": {
				const sink = voteSinkFromIndex(subIdx);
				if (sink === null) return raw();
				const name = formatVoteSink(sink);
				const description =
					ref.key === "ActionVotes"
						? `This pass's running vote for ${name}.`
						: `The vote for ${name} at the end of the previous pass (0 in the first pass).`;
				return { label: `${whole.label}.${name}`, description };
			}
			case "CommitCounts": {
				const kind = VOTE_KINDS[subIdx];
				if (kind === undefined) return raw();
				return {
					label: `${whole.label}.${kind}`,
					description: `${kind} commits so far this tick; each raises the bar the next ${kind} vote must clear.`,
				};
			}
			case "PreviousOutcome":
				return field(whole.label, OUTCOME_FIELDS[subIdx]) ?? raw();
			case "ActionQueue": {
				const slot = Math.floor(subIdx / QUEUE_FIELDS.length);
				const queueField = QUEUE_FIELDS[subIdx % QUEUE_FIELDS.length];
				const ordinal = QUEUE_ORDINALS[slot] ?? `#${slot + 1}`;
				if (!queueField) return raw();
				return {
					label: `Queue${slot + 1}.${queueField.name}`,
					description: `The ${ordinal} action committed this tick. ${queueField.description}`,
				};
			}
			default:
				return raw();
		}
	}

	if (ref.key === "UpstreamBus") return busSlot(subIdx);

	if (ref.key === "OwnSignals") {
		return {
			label: `${whole.label}[${subIdx}]`,
			description: `The value this creature holds on signal channel ${subIdx}, as its neighbours see it (0 until written).`,
		};
	}

	if (ref.family !== "world") return raw();

	if (isRingSensor(ref.key)) {
		const cell = `the cell to the ${directionWord(subIdx)}`;
		const description =
			ref.key === "NeighborFoodRing"
				? `Food on ${cell} (0 to 1).${foodNote(ref)}`
				: ref.key === "NeighborBarrierRing"
					? `1 when ${cell} is a barrier, 0 when open.`
					: `1 when another creature stands on ${cell}.`;
		return { label: `${whole.label}[${directionName(subIdx)}]`, description };
	}

	const area = AREA_FIELDS[ref.key];
	if (area) {
		const described = field(whole.label, area[subIdx]);
		if (!described) return raw();
		return { ...described, description: `${described.description}${foodNote(ref)}` };
	}

	if (ref.key === "NearbyCreature") {
		const { slots, fields } = nearbyFields;
		const slot = Math.floor(subIdx / fields.length);
		const nearbyField = fields[subIdx % fields.length];
		if (slot >= slots || !nearbyField) return raw();
		return {
			label: `Nearest${slot + 1}.${nearbyField.name}`,
			description: `The ${ORDINALS[slot]} visible creature: ${lowerFirst(nearbyField.description)} All 0 when the slot is empty.`,
		};
	}

	return raw();
}

function field(base: string, subField: SubField | undefined): InputDescription | null {
	if (!subField) return null;
	return { label: `${base}.${subField.name}`, description: subField.description };
}

function lowerFirst(text: string): string {
	return text.charAt(0).toLowerCase() + text.slice(1);
}

export function formatInputRefWithSubIndex(ref: InputRef, subIdx: number): string {
	return describeInputRef(ref, subIdx).label;
}

const STRING_REF_COLORS: Record<string, string> = {
	ActionQueue: "#f59e0b", // amber
	ActionVotes: "#a78bfa", // violet: the in-tick decision state
	PreviousPassVotes: "#a78bfa",
	CommitCounts: "#a78bfa",
	PreviousOutcome: "#60a5fa", // blue: introspection
};

export function inputRefColor(ref: InputRef): string {
	switch (ref.family) {
		case "world":
			return "#34d399"; // green
		case "static":
		case "dynamic":
			return "#60a5fa"; // blue
		case "upstream":
			return "#94a3b8"; // gray
		case "action_queue":
		case "decision":
			return STRING_REF_COLORS[ref.key] ?? "#94a3b8";
	}
}
