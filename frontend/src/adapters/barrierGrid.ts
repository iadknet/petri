import type { ByteArrayLike } from "../types/bytes.ts";

/**
 * The client's barrier state (T28.F03): the server's mask bits, one bit per
 * cell at index `y * width + x`, at a `world_static_revision`. A diff patches
 * `bits` in place and records its cells in `patches` so a cached layer drawn
 * from an earlier revision can repaint just those cells.
 */
export interface BarrierGrid {
	width: number;
	height: number;
	bits: Uint8Array;
	revision: number;
	/** The last {@link MAX_PATCHES} diffs applied to `bits`, oldest first. */
	patches: readonly BarrierDiff[];
}

/** The cells one barrier diff changed, from one static revision to the next. */
export interface BarrierDiff {
	fromRevision: number;
	revision: number;
	added: number[];
	removed: number[];
}

export const MAX_PATCHES = 16;

/** A grid from a full mask (`world_static`, `world_barriers`, a snapshot). */
export function buildBarrierGrid(
	mask: ByteArrayLike,
	width: number,
	height: number,
	revision: number,
): BarrierGrid {
	const bits = new Uint8Array(Math.ceil((width * height) / 8));
	bits.set(mask.length > bits.length ? mask.slice(0, bits.length) : mask);
	return { width, height, bits, revision, patches: [] };
}

/** Whether the cell at `index` is a barrier. */
export function isBarrierCell(grid: BarrierGrid, index: number): boolean {
	return ((grid.bits[index >> 3] ?? 0) & (1 << (index & 7))) !== 0;
}

/** Calls `visit` with each barrier cell's index in ascending order; skips the padding bits past the last cell. */
export function forEachBarrierCell(grid: BarrierGrid, visit: (index: number) => void): void {
	const { bits } = grid;
	const cellCount = grid.width * grid.height;
	for (let byteIndex = 0; byteIndex < bits.length; byteIndex++) {
		const byte = bits[byteIndex] ?? 0;
		if (byte === 0) continue;
		for (let bit = 0; bit < 8; bit++) {
			if ((byte & (1 << bit)) === 0) continue;
			const index = byteIndex * 8 + bit;
			if (index >= cellCount) return;
			visit(index);
		}
	}
}

/**
 * The grid after `diff`, which must start at `grid.revision`: writes `bits`
 * in place and returns a new grid value sharing them at the diff's revision.
 */
export function patchBarrierGrid(grid: BarrierGrid, diff: BarrierDiff): BarrierGrid {
	const { bits } = grid;
	for (const cell of diff.added) {
		bits[cell >> 3] = (bits[cell >> 3] ?? 0) | (1 << (cell & 7));
	}
	for (const cell of diff.removed) {
		bits[cell >> 3] = (bits[cell >> 3] ?? 0) & ~(1 << (cell & 7));
	}
	// The diff's own fields only: a caller's event may carry more.
	const patch: BarrierDiff = {
		fromRevision: diff.fromRevision,
		revision: diff.revision,
		added: diff.added,
		removed: diff.removed,
	};
	return {
		...grid,
		revision: diff.revision,
		patches: [...grid.patches, patch].slice(-MAX_PATCHES),
	};
}

/**
 * The patches that take a layer drawn from `grid.bits` at `revision` to the
 * grid's revision, oldest first; `null` when `grid.patches` no longer covers
 * every revision since.
 */
export function patchesSince(grid: BarrierGrid, revision: number): readonly BarrierDiff[] | null {
	if (revision === grid.revision) return [];
	const start = grid.patches.findIndex((patch) => patch.fromRevision === revision);
	return start < 0 ? null : grid.patches.slice(start);
}
