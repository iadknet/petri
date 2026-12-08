import type { ViewDetailPayload } from "../types/generated/ViewDetailPayload.ts";
import type { Frame } from "../types/protocol.ts";
import type { BarrierGrid } from "./barrierGrid.ts";

function buildVisibleFoodCells(payload: ViewDetailPayload): Frame["food"] {
	const food: Frame["food"] = [];

	for (const cell of payload.food) {
		const density = cell.density ?? 0;
		if (density <= 0) continue;
		const type_idx = cell.type_idx ?? Number.MAX_SAFE_INTEGER;

		food.push({
			x: cell.x,
			y: cell.y,
			type_idx,
			density,
		});
	}

	return food;
}

export function buildFrameFromTransport(
	barriers: BarrierGrid | null,
	detailView: ViewDetailPayload | null,
): Frame | null {
	if (!barriers) return null;

	return {
		width: barriers.width,
		height: barriers.height,
		barriers,
		creatures: detailView?.creatures ?? [],
		food: detailView ? buildVisibleFoodCells(detailView) : [],
	};
}
