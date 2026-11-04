import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { WsClientEvent } from "../api/protocol.ts";
import { api } from "../api/rest.ts";
import type { WsClient } from "../api/websocket.ts";
import type { WorldRenderer } from "../canvas/renderer.ts";
import { usePatternStore } from "../stores/pattern.ts";
import { useSimulationStore } from "../stores/simulation.ts";
import { useStatsHistoryStore } from "../stores/stats.ts";
import { useViewportStore } from "../stores/viewport.ts";
import { useWorldViewStore } from "../stores/worldView.ts";
import { MOCK_HEALTH_CENSUS, MOCK_STATUS } from "../test/fixtures.ts";
import type { ClientMessage } from "../types/generated/ClientMessage.ts";
import type { HealthPayload } from "../types/generated/HealthPayload.ts";
import type { ServerMessage } from "../types/generated/ServerMessage.ts";
import type { SnapshotResponse } from "../types/generated/SnapshotResponse.ts";
import type { StatusEventPayload } from "../types/generated/StatusEventPayload.ts";
import type { ViewDetailPayload } from "../types/generated/ViewDetailPayload.ts";
import type { ViewOverviewPayload } from "../types/generated/ViewOverviewPayload.ts";
import type { WorldStaticPayload } from "../types/generated/WorldStaticPayload.ts";
import { usePaintInteraction } from "./usePaintInteraction.ts";
import { usePatternPreview } from "./usePatternPreview.ts";
import {
	applyServerMessageToStores,
	applySnapshotToStores,
	defaultRequestFromSnapshot,
	holdsLiveViewSubscription,
	useViewSubscription,
} from "./useViewSubscription.ts";

vi.mock("../stores/configDefaults.ts", () => ({
	loadMissingConfigSources: () => Promise.resolve(),
}));

function buildStatusPayload(): StatusEventPayload {
	return {
		...MOCK_STATUS,
		state: "running",
		population: 7,
		mean_energy: 15,
		last_tick_actions: {
			move: 2,
			eat: 1,
			reproduce: 0,
			noop: 0,
			steal: 0,
			give: 0,
			pick_up: 0,
			place: 0,
			predation_kills: 0,
		},
		reproduction_actions_attempted_total: 4,
		reproduction_actions_spawned_total: 1,
		reproduction_actions_rejected_total: 3,
		predation_actions_attempted_total: 2,
		predation_actions_transferred_total: 1,
		predation_actions_rejected_total: 1,
		predation_kills_total: 0,
		predation_actions_by_result: {},
		give_actions_attempted_total: 0,
		give_actions_transferred_total: 0,
		give_actions_rejected_total: 0,
		give_actions_by_result: {},
		mutation_events_attempted_total: 3,
		mutation_events_applied_total: 2,
		mutation_events_skipped_total: 1,
		mutation_events_attempted_total_by_domain: {},
		mutation_events_applied_total_by_domain: {},
		mutation_events_attempted_total_by_operator: {},
		mutation_events_applied_total_by_operator: {},
		mutation_events_skipped_total_by_operator: {},
		mutation_target_reachability_total: {
			reachable: 2,
			unreachable: 0,
			executed: 2,
			not_applicable: 0,
		},
		move_actions_blocked_total_by_cause: {},
		reproduction_actions_rejected_invalid_target_total_by_cause: {},
		last_tick_compute_energy_total_mean: 2,
		last_tick_compute_energy_total_min: 1,
		last_tick_compute_energy_total_max: 4,
		last_tick_compute_energy_vm_mean: 1,
		last_tick_compute_energy_graph_mean: 1,
		perf: { projection_publish_ms: 1, ws_frame_publish_ms: 2, subscriber_count: 1 },
	};
}

function buildHealthPayload(): HealthPayload {
	return {
		...MOCK_HEALTH_CENSUS,
		population: 7,
		mean_energy: 15,
		mutation_events_attempted_total: 3,
		mutation_events_applied_total: 2,
		mutation_events_skipped_total: 1,
		mutation_events_attempted_total_by_domain: {},
		mutation_events_applied_total_by_domain: {},
		mutation_events_attempted_total_by_operator: {},
		mutation_events_applied_total_by_operator: {},
		mutation_events_skipped_total_by_operator: { duplicate_mutation: 1 },
		mutation_target_reachability_total: {
			reachable: 1,
			unreachable: 1,
			executed: 1,
			not_applicable: 0,
		},
		move_actions_blocked_total_by_cause: { barrier: 2 },
		reproduction_actions_rejected_invalid_target_total_by_cause: { occupied: 1 },
		reproduction_actions_attempted_total: 4,
		reproduction_actions_spawned_total: 1,
		reproduction_actions_rejected_total: 3,
		reproduction_actions_rejected_total_by_reason: {},
		mutation_events_skipped_total_by_reason: {},
		predation_actions_attempted_total: 2,
		predation_actions_transferred_total: 1,
		predation_actions_rejected_total: 1,
		predation_kills_total: 0,
		predation_actions_by_result: {},
		give_actions_attempted_total: 0,
		give_actions_transferred_total: 0,
		give_actions_rejected_total: 0,
		give_actions_by_result: {},
		genome_complexity_mean: 8,
		genome_complexity_min: 7,
		genome_complexity_max: 9,
	};
}

function buildWorldStaticPayload(partial?: Partial<WorldStaticPayload>): WorldStaticPayload {
	return {
		width: 12,
		height: 10,
		barrier_mask: new Array(15).fill(0),
		food_fertility_u8: [],
		food_types: [
			{
				type_idx: 0,
				name: "base",
				color: "#22c55e",
				growth_inhibitor: 0.2,
			},
		],
		...partial,
	};
}

function buildOverviewPayload(partial?: Partial<ViewOverviewPayload>): ViewOverviewPayload {
	return {
		rect: { x: 0, y: 0, width: 12, height: 10 },
		grid_width: 6,
		grid_height: 5,
		food: [],
		creature_count_u16: new Array(30).fill(0),
		...partial,
	};
}

function buildDetailPayload(partial?: Partial<ViewDetailPayload>): ViewDetailPayload {
	return {
		rect: { x: 2, y: 3, width: 4, height: 2 },
		width: 4,
		height: 2,
		food: [],
		creatures: [
			{
				id: 42,
				x: 3,
				y: 4,
				energy: 8,
				generation: 1,
				phenotype_rgb: [1, 2, 3],
			},
		],
		predation_events: [],
		...partial,
	};
}

function buildSnapshot(partial?: Partial<SnapshotResponse>): SnapshotResponse {
	return {
		protocol_version: "v3alpha2",
		projection_revision: 5,
		world_static_revision: 2,
		tick: 11,
		status: buildStatusPayload(),
		health: buildHealthPayload(),
		world_static: buildWorldStaticPayload(),
		view: { kind: "overview", ...buildOverviewPayload() },
		...partial,
	};
}

describe("useViewSubscription store helpers", () => {
	beforeEach(() => {
		useSimulationStore.getState().reset();
		useStatsHistoryStore.getState().reset();
		useViewportStore.getState().reset();
		useWorldViewStore.getState().reset();
	});

	it("hydrates stores from a bootstrap snapshot", () => {
		applySnapshotToStores(buildSnapshot());

		expect(useSimulationStore.getState().tick).toBe(11);
		expect(useSimulationStore.getState().status?.population).toBe(7);
		expect(useWorldViewStore.getState().projectionRevision).toBe(5);
		expect(useViewportStore.getState().worldSize).toEqual({ width: 12, height: 10 });
		expect(useStatsHistoryStore.getState().samples).toEqual([]);
		expect(useStatsHistoryStore.getState().reproAttempted).toBe(4);
		expect(useStatsHistoryStore.getState().mutationSkippedByOperator.duplicate_mutation).toBe(1);
		expect(useStatsHistoryStore.getState().mutationTargetReachabilityTotal.unreachable).toBe(1);
	});

	it("uses measured canvas size for the bootstrap fallback request when available", () => {
		useViewportStore.getState().setCanvasSize(1920, 1080);

		const request = defaultRequestFromSnapshot(buildSnapshot());

		expect(request.canvas).toEqual({ width: 1920, height: 1080 });
		expect(request.rect).toEqual({ x: 0, y: 0, width: 12, height: 10 });
		expect(request.zoomTier).toBe("overview");
	});

	it("routes typed view_detail events into the world view store", () => {
		applySnapshotToStores(buildSnapshot());

		const message: ServerMessage = {
			type: "view_detail",
			protocol_version: "v3alpha2",
			request_id: 12,
			projection_revision: 6,
			world_static_revision: 2,
			tick: 12,
			payload: buildDetailPayload(),
		};

		applyServerMessageToStores(message);

		const currentView = useWorldViewStore.getState().currentView;
		expect(currentView?.kind).toBe("detail");
		expect(currentView?.requestId).toBe(12);
		if (!currentView || currentView.kind !== "detail") {
			throw new Error("expected detail view");
		}
		expect(currentView.payload.creatures[0]?.id).toBe(42);
	});

	it("ignores stale status events from an older projection after a restart snapshot resets tick", () => {
		applySnapshotToStores(buildSnapshot({ projection_revision: 7, tick: 25 }));
		applySnapshotToStores(
			buildSnapshot({
				projection_revision: 8,
				tick: 0,
				status: { ...buildStatusPayload(), state: "idle", population: 0, mean_energy: 0 },
				health: { ...buildHealthPayload(), population: 0, mean_energy: 0 },
			}),
		);

		applyServerMessageToStores({
			type: "status",
			protocol_version: "v3alpha2",
			projection_revision: 7,
			world_static_revision: 2,
			tick: 26,
			payload: buildStatusPayload(),
		});

		const simulation = useSimulationStore.getState();
		expect(simulation.projectionRevision).toBe(8);
		expect(simulation.tick).toBe(0);
		expect(simulation.simState).toBe("idle");
	});
});

describe("useViewSubscription live subscription", () => {
	/** A socket that records sends and lets the test emit events. */
	function fakeClient() {
		const listeners = new Set<(event: WsClientEvent) => void>();
		const send = vi.fn((_message: ClientMessage) => true);
		const client = {
			subscribe(listener: (event: WsClientEvent) => void) {
				listeners.add(listener);
				return () => listeners.delete(listener);
			},
			connect() {},
			disconnect() {},
			send,
		} as unknown as WsClient;
		const emit = (event: WsClientEvent) => {
			for (const listener of listeners) listener(event);
		};
		const subscribes = () =>
			send.mock.calls.filter(([message]) => message.type === "subscribe_view").length;
		return { client, emit, subscribes };
	}

	/** Mount the hook on a connected socket whose bootstrap has subscribed. */
	async function subscribed() {
		const socket = fakeClient();
		renderHook(() => useViewSubscription(socket.client));
		act(() => socket.emit({ type: "connection", status: "connected" }));
		await vi.waitFor(() => expect(socket.subscribes()).toBe(1));
		return socket;
	}

	beforeEach(() => {
		useSimulationStore.getState().reset();
		useViewportStore.getState().reset();
		useWorldViewStore.getState().reset();
		usePatternStore.getState().clearPattern();
		vi.spyOn(api, "getSnapshot").mockResolvedValue(buildSnapshot());
		vi.spyOn(api, "paint").mockResolvedValue({} as never);
		vi.spyOn(api, "patternApply").mockResolvedValue({} as never);
	});

	afterEach(() => {
		cleanup();
		vi.restoreAllMocks();
	});

	it("holds a live subscription once the bootstrap subscribes on a connected socket", async () => {
		const socket = await subscribed();
		expect(holdsLiveViewSubscription()).toBe(true);

		act(() => socket.emit({ type: "connection", status: "disconnected" }));
		expect(holdsLiveViewSubscription()).toBe(false);
	});

	it("re-sends the active view request on a barrier diff gap", async () => {
		const socket = await subscribed();
		const diff = (from: number, to: number): WsClientEvent => ({
			type: "message",
			message: {
				type: "world_barrier_diff",
				protocol_version: "v3alpha23",
				projection_revision: 6,
				from_world_static_revision: from,
				world_static_revision: to,
				tick: 12,
				added: [0],
				removed: [],
			},
		});

		act(() => socket.emit(diff(2, 3)));
		expect(socket.subscribes()).toBe(1);
		expect(useWorldViewStore.getState().barriers?.revision).toBe(3);

		act(() => socket.emit(diff(5, 6)));
		expect(socket.subscribes()).toBe(2);
		expect(useWorldViewStore.getState().barriers?.revision).toBe(3);
	});

	/** The renderer surface the edit hooks touch. */
	const rendererRef = {
		current: {
			canvasToWorld: () => ({ x: 1, y: 1 }),
			setPreview() {},
			invalidate() {},
		} as unknown as WorldRenderer,
	};

	async function stroke() {
		const paint = renderHook(() => usePaintInteraction(rendererRef));
		act(() => {
			paint.result.current.handleMouseDown({ button: 0, clientX: 0, clientY: 0 } as never);
			paint.result.current.handleMouseUp();
		});
		await vi.waitFor(() => expect(api.paint).toHaveBeenCalledTimes(1));
		await act(async () => {
			await Promise.resolve();
		});
	}

	async function applyPattern() {
		usePatternStore.getState().setAreaBounds({ x: 0, y: 0, width: 2, height: 2 });
		const pattern = renderHook(() => usePatternPreview(rendererRef));
		await act(async () => {
			await pattern.result.current.applyPattern();
		});
		expect(api.patternApply).toHaveBeenCalledTimes(1);
	}

	it("takes a stroke and a pattern apply from the socket when subscribed", async () => {
		await subscribed();
		const bootstrapFetches = vi.mocked(api.getSnapshot).mock.calls.length;

		await stroke();
		await applyPattern();

		expect(api.getSnapshot).toHaveBeenCalledTimes(bootstrapFetches);
	});

	it("fetches a snapshot after a stroke and after a pattern apply when not subscribed", async () => {
		applySnapshotToStores(buildSnapshot());

		await stroke();
		await vi.waitFor(() => expect(api.getSnapshot).toHaveBeenCalledTimes(1));
		await applyPattern();

		expect(api.getSnapshot).toHaveBeenCalledTimes(2);
	});
});
