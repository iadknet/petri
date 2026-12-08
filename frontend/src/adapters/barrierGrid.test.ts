import { describe, expect, it } from "vitest";
import {
	MAX_PATCHES,
	buildBarrierGrid,
	forEachBarrierCell,
	isBarrierCell,
	patchBarrierGrid,
	patchesSince,
} from "./barrierGrid.ts";

function walled(grid: ReturnType<typeof buildBarrierGrid>): number[] {
	const cells: number[] = [];
	for (let index = 0; index < grid.width * grid.height; index++) {
		if (isBarrierCell(grid, index)) cells.push(index);
	}
	return cells;
}

describe("buildBarrierGrid", () => {
	it("reads the mask's bits as cell indices y * width + x", () => {
		// bits 0 and 5 set: cells (0,0) and (1,1) of a 4x2 world.
		const grid = buildBarrierGrid([0b0010_0001], 4, 2, 3);

		expect(walled(grid)).toEqual([0, 5]);
		expect(grid.revision).toBe(3);
		expect(grid.patches).toEqual([]);
	});

	it("copies the mask so a patch never writes the payload", () => {
		const mask = [0b0000_0001];
		const grid = buildBarrierGrid(mask, 4, 2, 1);
		patchBarrierGrid(grid, { fromRevision: 1, revision: 2, added: [3], removed: [0] });

		expect(mask).toEqual([0b0000_0001]);
	});
});

describe("forEachBarrierCell", () => {
	it("visits set cells in index order and never the padding bits", () => {
		// A 5x5 world: cells 0 and 23 set, byte 1 empty, and byte 3's bits
		// above cell 24 set as padding.
		const grid = buildBarrierGrid([0b0000_0001, 0, 0b1000_0000, 0b1111_1110], 5, 5, 1);
		const visited: number[] = [];
		forEachBarrierCell(grid, (index) => visited.push(index));

		expect(visited).toEqual([0, 23]);
		expect(visited).toEqual(walled(grid));
	});
});

describe("patchBarrierGrid", () => {
	it("writes the diff in place and returns a grid sharing the bits", () => {
		const grid = buildBarrierGrid([0b0010_0001], 4, 2, 3);

		const next = patchBarrierGrid(grid, {
			fromRevision: 3,
			revision: 5,
			added: [2, 7],
			removed: [0],
		});

		expect(next).not.toBe(grid);
		expect(next.bits).toBe(grid.bits);
		expect(next.revision).toBe(5);
		expect(walled(next)).toEqual([2, 5, 7]);
		expect(next.patches).toEqual([{ fromRevision: 3, revision: 5, added: [2, 7], removed: [0] }]);
	});

	it("keeps the last patches only", () => {
		let grid = buildBarrierGrid([0, 0], 4, 4, 0);
		for (let revision = 1; revision <= MAX_PATCHES + 2; revision++) {
			grid = patchBarrierGrid(grid, {
				fromRevision: revision - 1,
				revision,
				added: [revision % 16],
				removed: [],
			});
		}

		expect(grid.patches).toHaveLength(MAX_PATCHES);
		expect(grid.patches[0]?.fromRevision).toBe(2);
	});
});

describe("patchesSince", () => {
	it("returns the patches after a covered revision and null past the history", () => {
		let grid = buildBarrierGrid([0, 0], 4, 4, 1);
		grid = patchBarrierGrid(grid, { fromRevision: 1, revision: 3, added: [1], removed: [] });
		grid = patchBarrierGrid(grid, { fromRevision: 3, revision: 4, added: [2], removed: [] });

		expect(patchesSince(grid, 4)).toEqual([]);
		expect(patchesSince(grid, 3)?.map((patch) => patch.revision)).toEqual([4]);
		expect(patchesSince(grid, 1)?.map((patch) => patch.revision)).toEqual([3, 4]);
		expect(patchesSince(grid, 0)).toBeNull();
		expect(patchesSince(grid, 2)).toBeNull();
	});
});
