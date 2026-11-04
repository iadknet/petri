import { describe, expect, it } from "vitest";
import type { ViewDetailPayload } from "../types/generated/ViewDetailPayload.ts";
import { buildBarrierGrid } from "./barrierGrid.ts";
import { buildFrameFromTransport } from "./worldFrame.ts";

function detail(partial?: Partial<ViewDetailPayload>): ViewDetailPayload {
	return {
		rect: { x: 0, y: 0, width: 4, height: 2 },
		width: 4,
		height: 2,
		food: [],
		creatures: [],
		predation_events: [],
		...partial,
	};
}

describe("buildFrameFromTransport", () => {
	it("carries the barrier grid and its dimensions", () => {
		const grid = buildBarrierGrid([0b0010_0001], 4, 2, 1);

		const frame = buildFrameFromTransport(grid, detail());

		expect(frame?.barriers).toBe(grid);
		expect(frame?.width).toBe(4);
		expect(frame?.height).toBe(2);
	});

	it("has no frame before the world's barriers are known", () => {
		expect(buildFrameFromTransport(null, detail())).toBeNull();
	});

	it("keeps only food cells with density", () => {
		const frame = buildFrameFromTransport(
			buildBarrierGrid([0], 4, 2, 1),
			detail({
				food: [
					{ x: 0, y: 0, type_idx: 0, density: 0.5 },
					{ x: 1, y: 0, type_idx: 0, density: 0 },
				],
			}),
		);

		expect(frame?.food).toEqual([{ x: 0, y: 0, type_idx: 0, density: 0.5 }]);
	});
});
