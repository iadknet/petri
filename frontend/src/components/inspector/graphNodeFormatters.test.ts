import { describe, expect, it } from "vitest";
import {
	driveSinkIndex,
	VOTE_SINK_COUNT,
	voteSinkFromIndex,
	voteSinkIndex,
} from "../../types/vote-sinks.ts";
import {
	describeComputeKind,
	describeGraphSource,
	describeOutputSink,
	voteSinkLabel,
} from "./graphNodeFormatters.ts";

describe("vote sink catalog", () => {
	it("places the six drives between Place[7] and Terminate", () => {
		expect(VOTE_SINK_COUNT).toBe(57);
		expect(voteSinkFromIndex(24)).toEqual({ Directed: ["StealEnergy", 7] });
		expect(voteSinkFromIndex(25)).toEqual({ Directed: ["GiveEnergy", 0] });
		expect(voteSinkFromIndex(32)).toEqual({ Directed: ["GiveEnergy", 7] });
		expect(voteSinkFromIndex(33)).toEqual({ Directed: ["PickUp", 0] });
		expect(voteSinkFromIndex(48)).toEqual({ Directed: ["Place", 7] });
		expect(voteSinkFromIndex(49)).toEqual({ Drive: "Move" });
		expect(voteSinkFromIndex(50)).toEqual({ Drive: "Reproduce" });
		expect(voteSinkFromIndex(51)).toEqual({ Drive: "StealEnergy" });
		expect(voteSinkFromIndex(52)).toEqual({ Drive: "GiveEnergy" });
		expect(voteSinkFromIndex(53)).toEqual({ Drive: "PickUp" });
		expect(voteSinkFromIndex(54)).toEqual({ Drive: "Place" });
		expect(voteSinkFromIndex(55)).toBe("Terminate");
		expect(voteSinkFromIndex(56)).toBe("Decide");
		expect(voteSinkFromIndex(57)).toBeNull();
		expect(driveSinkIndex("Reproduce")).toBe(50);
	});

	it("round-trips every index and names a drive by its kind", () => {
		for (let index = 0; index < VOTE_SINK_COUNT; index++) {
			const sink = voteSinkFromIndex(index);
			expect(sink).not.toBeNull();
			if (sink !== null) expect(voteSinkIndex(sink)).toBe(index);
		}
		expect(voteSinkLabel(49)).toBe("Drive Move");
		expect(voteSinkLabel(51)).toBe("Drive StealEnergy");
		expect(voteSinkLabel(26)).toBe("GiveEnergy[NE]");
		expect(voteSinkLabel(33)).toBe("PickUp[N]");
		expect(voteSinkLabel(45)).toBe("Place[S]");
		expect(voteSinkLabel(57)).toBe("invalid(57)");
	});

	it("names a directed sink by its compass direction", () => {
		expect(voteSinkLabel(1)).toBe("Move[N]");
		expect(voteSinkLabel(3)).toBe("Move[E]");
		expect(voteSinkLabel(8)).toBe("Move[NW]");
		expect(voteSinkLabel(13)).toBe("Reproduce[S]");
		expect(voteSinkLabel(24)).toBe("StealEnergy[NW]");
	});
});

describe("graph tooltips", () => {
	it("explains every compute kind, naming its parameter", () => {
		expect(describeComputeKind("Select").description).toMatch(/input 1/);
		expect(describeComputeKind({ DecayIntegrator: 0.25 }).description).toMatch(/0\.25/);
		expect(describeComputeKind({ Oscillator: 0.5 }).description).toMatch(/per run/);
	});

	it("names memory reads by tick and links the bus on both ends", () => {
		const slot = (previous: boolean) => ({ SharedMemory: { slot: 3, previous } });
		expect(describeGraphSource(slot(false), []).label).toBe("Mem[3]");
		expect(describeGraphSource(slot(true), []).label).toBe("PrevMem[3]");
		expect(describeGraphSource(slot(true), []).description).toMatch(/last tick/);
		expect(describeGraphSource({ InputLeaf: { ref_idx: 0xffff, sub_idx: 0 } }, []).label).toBe(
			"No input",
		);
		expect(describeOutputSink({ CustomOutput: 2 }).label).toBe("Bus[2]");
		expect(describeOutputSink({ ActionVote: { Drive: "Move" } }).description).toMatch(/heading/);
	});
});
