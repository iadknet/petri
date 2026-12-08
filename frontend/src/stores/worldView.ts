import { create } from "zustand";
import {
	type BarrierDiff,
	type BarrierGrid,
	buildBarrierGrid,
	patchBarrierGrid,
} from "../adapters/barrierGrid.ts";
import { buildFrameFromTransport } from "../adapters/worldFrame.ts";
import type { PredationEventSnapshot } from "../types/generated/PredationEventSnapshot.ts";
import type { SnapshotResponse } from "../types/generated/SnapshotResponse.ts";
import type { ViewDetailPayload } from "../types/generated/ViewDetailPayload.ts";
import type { ViewOverviewPayload } from "../types/generated/ViewOverviewPayload.ts";
import type { WorldStaticPayload } from "../types/generated/WorldStaticPayload.ts";
import type { Frame, WorldStaticBase } from "../types/protocol.ts";

interface WorldStaticEvent {
	projectionRevision: number;
	worldStaticRevision: number;
	tick: number;
	payload: WorldStaticPayload;
}

interface WorldBarriersEvent {
	projectionRevision: number;
	worldStaticRevision: number;
	barrierMask: number[];
}

interface WorldBarrierDiffEvent extends BarrierDiff {
	projectionRevision: number;
}

interface ViewEventBase<TPayload> {
	requestId: number;
	projectionRevision: number;
	worldStaticRevision: number;
	tick: number;
	payload: TPayload;
}

interface StoredViewBase<TKind extends "overview" | "detail", TPayload> {
	kind: TKind;
	requestId: number;
	projectionRevision: number;
	worldStaticRevision: number;
	tick: number;
	payload: TPayload;
}

type StoredOverviewView = StoredViewBase<"overview", ViewOverviewPayload>;
type StoredDetailView = StoredViewBase<"detail", ViewDetailPayload>;
type StoredView = StoredOverviewView | StoredDetailView;

export interface WorldViewState {
	projectionRevision: number;
	worldStaticRevision: number;
	worldStatic: WorldStaticBase | null;
	/** The barrier grid at its own static revision (T28.F03). */
	barriers: BarrierGrid | null;
	currentView: StoredView | null;
	frame: Frame | null;
	predationEvents: PredationEventSnapshot[];
	applySnapshot: (snapshot: SnapshotResponse, requestIdFloor?: number) => void;
	applyWorldStatic: (event: WorldStaticEvent) => void;
	/** A barrier-only change as the full mask (T28.F02): rebuilds the grid. */
	applyWorldBarriers: (event: WorldBarriersEvent) => void;
	/**
	 * A barrier-only change as changed cells (T28.F03), accepted by static
	 * revision alone: ignored at or below the grid's revision, applied from
	 * it, and `false` for a diff from any other revision (a gap).
	 */
	applyWorldBarrierDiff: (event: WorldBarrierDiffEvent) => boolean;
	applyOverviewView: (event: ViewEventBase<ViewOverviewPayload>) => void;
	applyDetailView: (event: ViewEventBase<ViewDetailPayload>) => void;
	setPredationEvents: (events: PredationEventSnapshot[]) => void;
	reset: () => void;
}

const initialState = {
	projectionRevision: 0,
	worldStaticRevision: 0,
	worldStatic: null as WorldStaticBase | null,
	barriers: null as BarrierGrid | null,
	currentView: null as StoredView | null,
	frame: null as Frame | null,
	predationEvents: [] as PredationEventSnapshot[],
};

function buildLegacyFrame(barriers: BarrierGrid | null, view: StoredView | null): Frame | null {
	return buildFrameFromTransport(barriers, view?.kind === "detail" ? view.payload : null);
}

/** The static base and barrier grid of a full `world_static` payload. */
function splitWorldStatic(
	payload: WorldStaticPayload,
	revision: number,
): { worldStatic: WorldStaticBase; barriers: BarrierGrid } {
	const { barrier_mask, ...worldStatic } = payload;
	return {
		worldStatic,
		barriers: buildBarrierGrid(barrier_mask, payload.width, payload.height, revision),
	};
}

function applyViewUpdate(state: WorldViewState, nextView: StoredView): Partial<WorldViewState> {
	if (nextView.projectionRevision < state.projectionRevision) {
		return {};
	}

	if (state.currentView && nextView.requestId < state.currentView.requestId) {
		return {};
	}

	const worldStaticRevision = Math.max(state.worldStaticRevision, nextView.worldStaticRevision);

	return {
		projectionRevision: nextView.projectionRevision,
		worldStaticRevision,
		currentView: {
			...nextView,
			worldStaticRevision,
		},
		frame: buildLegacyFrame(state.barriers, nextView),
		predationEvents: nextView.kind === "detail" ? nextView.payload.predation_events : [],
	};
}

export const useWorldViewStore = create<WorldViewState>()((set, get) => ({
	...initialState,

	applySnapshot: (snapshot, requestIdFloor = 0) =>
		set((state) => {
			if (snapshot.projection_revision < state.projectionRevision) {
				return state;
			}

			const fresh = snapshot.world_static_revision >= state.worldStaticRevision;
			const { worldStatic, barriers } = fresh
				? splitWorldStatic(snapshot.world_static, snapshot.world_static_revision)
				: state;
			const worldStaticRevision = fresh
				? snapshot.world_static_revision
				: state.worldStaticRevision;

			// Snapshots borrow the next live request id as a floor so any delayed
			// view message from a previous websocket session cannot supersede the
			// freshly bootstrapped snapshot before the current subscription replies.
			const currentView: StoredView =
				snapshot.view.kind === "overview"
					? {
							kind: "overview",
							requestId: requestIdFloor,
							projectionRevision: snapshot.projection_revision,
							worldStaticRevision: snapshot.world_static_revision,
							tick: snapshot.tick,
							payload: snapshot.view,
						}
					: {
							kind: "detail",
							requestId: requestIdFloor,
							projectionRevision: snapshot.projection_revision,
							worldStaticRevision: snapshot.world_static_revision,
							tick: snapshot.tick,
							payload: snapshot.view,
						};

			return {
				projectionRevision: snapshot.projection_revision,
				worldStaticRevision,
				worldStatic,
				barriers,
				currentView,
				frame: buildLegacyFrame(barriers, currentView),
				predationEvents: snapshot.view.kind === "detail" ? snapshot.view.predation_events : [],
			};
		}),

	applyWorldStatic: (event) =>
		set((state) => {
			if (event.projectionRevision < state.projectionRevision) {
				return state;
			}
			if (event.worldStaticRevision < state.worldStaticRevision) {
				return state;
			}

			const { worldStatic, barriers } = splitWorldStatic(event.payload, event.worldStaticRevision);
			return {
				projectionRevision: event.projectionRevision,
				worldStaticRevision: event.worldStaticRevision,
				worldStatic,
				barriers,
				frame: buildLegacyFrame(barriers, state.currentView),
			};
		}),

	applyWorldBarriers: (event) =>
		set((state) => {
			if (
				!state.barriers ||
				event.projectionRevision < state.projectionRevision ||
				event.worldStaticRevision < state.worldStaticRevision
			) {
				return state;
			}
			const barriers = buildBarrierGrid(
				event.barrierMask,
				state.barriers.width,
				state.barriers.height,
				event.worldStaticRevision,
			);
			return {
				projectionRevision: event.projectionRevision,
				worldStaticRevision: event.worldStaticRevision,
				barriers,
				frame: buildLegacyFrame(barriers, state.currentView),
			};
		}),

	applyWorldBarrierDiff: (event) => {
		const state = get();
		if (!state.barriers) return false;
		if (event.revision <= state.barriers.revision) return true;
		if (event.fromRevision !== state.barriers.revision) return false;
		const barriers = patchBarrierGrid(state.barriers, event);
		set({
			projectionRevision: Math.max(state.projectionRevision, event.projectionRevision),
			worldStaticRevision: Math.max(state.worldStaticRevision, event.revision),
			barriers,
			frame: buildLegacyFrame(barriers, state.currentView),
		});
		return true;
	},

	applyOverviewView: (event) =>
		set((state) =>
			applyViewUpdate(state, {
				kind: "overview",
				requestId: event.requestId,
				projectionRevision: event.projectionRevision,
				worldStaticRevision: event.worldStaticRevision,
				tick: event.tick,
				payload: event.payload,
			}),
		),

	applyDetailView: (event) =>
		set((state) =>
			applyViewUpdate(state, {
				kind: "detail",
				requestId: event.requestId,
				projectionRevision: event.projectionRevision,
				worldStaticRevision: event.worldStaticRevision,
				tick: event.tick,
				payload: event.payload,
			}),
		),

	setPredationEvents: (predationEvents) => set({ predationEvents }),
	reset: () => set(initialState),
}));
