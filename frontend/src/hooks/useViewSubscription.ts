import { useEffect, useEffectEvent, useRef } from "react";
import type { WsClientEvent, WsConnectionStatus } from "../api/protocol.ts";
import { api } from "../api/rest.ts";
import type { WsClient } from "../api/websocket.ts";
import { wsClient } from "../api/websocket.ts";
import { loadMissingConfigSources } from "../stores/configDefaults.ts";
import { useSimulationStore } from "../stores/simulation.ts";
import { useStatsHistoryStore } from "../stores/stats.ts";
import type { ViewRequest } from "../stores/viewport.ts";
import { deriveViewRequest, useViewportStore } from "../stores/viewport.ts";
import { useWorldViewStore } from "../stores/worldView.ts";
import type { HealthPayload } from "../types/generated/HealthPayload.ts";
import type { ServerMessage } from "../types/generated/ServerMessage.ts";
import type { SnapshotResponse } from "../types/generated/SnapshotResponse.ts";
import type { StatusEventPayload } from "../types/generated/StatusEventPayload.ts";

function applyStatusToStores(
	projectionRevision: number,
	tick: number,
	status: StatusEventPayload,
	options?: { recordHistory?: boolean },
): void {
	const sim = useSimulationStore.getState();
	const isStaleProjection = projectionRevision < sim.projectionRevision;
	const isStaleTick = projectionRevision === sim.projectionRevision && tick < sim.tick;
	if (isStaleProjection || isStaleTick) {
		return;
	}

	sim.setStatus(projectionRevision, tick, status);
	if (options?.recordHistory === false) {
		return;
	}
	useStatsHistoryStore
		.getState()
		.recordStatus(status.last_tick_actions, status.last_tick_compute_energy_total_mean);
}

function applyHealthToStores(
	projectionRevision: number,
	tick: number,
	health: HealthPayload,
	options?: { recordHistory?: boolean },
): void {
	const sim = useSimulationStore.getState();
	const isStaleProjection = projectionRevision < sim.projectionRevision;
	const isStaleTick = projectionRevision === sim.projectionRevision && tick < sim.tick;
	if (isStaleProjection || isStaleTick) {
		return;
	}

	sim.setHealth(projectionRevision, tick, health);
	useStatsHistoryStore.getState().recordHealth(tick, health, options);
}

export function defaultRequestFromSnapshot(snapshot: SnapshotResponse): ViewRequest {
	const canvasSize = useViewportStore.getState().canvasSize;
	const fallbackCanvas =
		canvasSize.width > 0 && canvasSize.height > 0
			? canvasSize
			: {
					// Cold boot can fetch the bootstrap snapshot before the first measured
					// canvas size arrives from the viewport shell. Fall back to world-space
					// dimensions only as a temporary coarse approximation until the first
					// real viewport subscription is emitted.
					width: snapshot.world_static.width,
					height: snapshot.world_static.height,
				};

	return {
		rect: snapshot.view.rect,
		canvas: fallbackCanvas,
		zoomTier: snapshot.view.kind,
	};
}

/** Minimum spacing between camera-driven view subscriptions, in milliseconds. */
const VIEW_REQUEST_INTERVAL_MS = 50;

function sameViewRequest(a: ViewRequest | null, b: ViewRequest | null): boolean {
	if (a === b) return true;
	if (!a || !b) return false;

	return (
		a.zoomTier === b.zoomTier &&
		a.canvas.width === b.canvas.width &&
		a.canvas.height === b.canvas.height &&
		a.rect.x === b.rect.x &&
		a.rect.y === b.rect.y &&
		a.rect.width === b.rect.width &&
		a.rect.height === b.rect.height
	);
}

export function applySnapshotToStores(snapshot: SnapshotResponse, requestIdFloor = 0): void {
	applyStatusToStores(snapshot.projection_revision, snapshot.tick, snapshot.status, {
		recordHistory: false,
	});
	applyHealthToStores(snapshot.projection_revision, snapshot.tick, snapshot.health, {
		recordHistory: false,
	});
	useWorldViewStore.getState().applySnapshot(snapshot, requestIdFloor);
	useViewportStore
		.getState()
		.setWorldSize(snapshot.world_static.width, snapshot.world_static.height);
}

/**
 * Whether this client holds an active view subscription on a connected
 * socket (T28.F03): the publication an edit triggers then reaches it, so an
 * edit needs no snapshot.
 */
let viewSubscriptionLive = false;

export function holdsLiveViewSubscription(): boolean {
	return viewSubscriptionLive && useSimulationStore.getState().connectionStatus === "connected";
}

/**
 * Route one server message into the stores. Returns `false` when the message
 * cannot be applied to the state the client holds — a barrier diff from a
 * revision other than the grid's — and the view must be re-subscribed, whose
 * priming sends a full `world_static`.
 */
export function applyServerMessageToStores(message: ServerMessage): boolean {
	switch (message.type) {
		case "status":
			applyStatusToStores(message.projection_revision, message.tick, message.payload);
			return true;
		case "health":
			applyHealthToStores(message.projection_revision, message.tick, message.payload);
			return true;
		case "world_static":
			useWorldViewStore.getState().applyWorldStatic({
				projectionRevision: message.projection_revision,
				worldStaticRevision: message.world_static_revision,
				tick: message.tick,
				payload: message.payload,
			});
			useViewportStore.getState().setWorldSize(message.payload.width, message.payload.height);
			return true;
		case "world_barriers":
			useWorldViewStore.getState().applyWorldBarriers({
				projectionRevision: message.projection_revision,
				worldStaticRevision: message.world_static_revision,
				barrierMask: message.barrier_mask,
			});
			return true;
		case "world_barrier_diff":
			return useWorldViewStore.getState().applyWorldBarrierDiff({
				projectionRevision: message.projection_revision,
				fromRevision: message.from_world_static_revision,
				revision: message.world_static_revision,
				added: message.added,
				removed: message.removed,
			});
		case "view_overview":
			useWorldViewStore.getState().applyOverviewView({
				requestId: message.request_id,
				projectionRevision: message.projection_revision,
				worldStaticRevision: message.world_static_revision,
				tick: message.tick,
				payload: message.payload,
			});
			return true;
		case "view_detail":
			useWorldViewStore.getState().applyDetailView({
				requestId: message.request_id,
				projectionRevision: message.projection_revision,
				worldStaticRevision: message.world_static_revision,
				tick: message.tick,
				payload: message.payload,
			});
			return true;
	}
}

function setConnectionStatus(status: WsConnectionStatus): void {
	useSimulationStore.getState().setConnectionStatus(status);
}

export function useViewSubscription(client: WsClient = wsClient): void {
	const nextRequestIdRef = useRef(1);
	const activeRequestRef = useRef<ViewRequest | null>(null);

	const sendViewRequest = useEffectEvent((request: ViewRequest | null, requestId?: number) => {
		activeRequestRef.current = request;
		if (!request) {
			viewSubscriptionLive = false;
			client.send({ type: "unsubscribe_view" });
			return;
		}

		const nextRequestId = requestId ?? nextRequestIdRef.current;
		const didSend = client.send({
			type: "subscribe_view",
			request_id: nextRequestId,
			x: request.rect.x,
			y: request.rect.y,
			width: request.rect.width,
			height: request.rect.height,
			canvas_width: request.canvas.width,
			canvas_height: request.canvas.height,
			zoom_tier: request.zoomTier,
		});

		viewSubscriptionLive = didSend;
		if (didSend) {
			nextRequestIdRef.current = Math.max(nextRequestIdRef.current, nextRequestId + 1);
		}
	});

	const bootstrapSnapshot = useEffectEvent(async () => {
		try {
			const snapshot = await api.getSnapshot();
			const requestIdFloor = nextRequestIdRef.current;
			applySnapshotToStores(snapshot, requestIdFloor);

			const request =
				useViewportStore.getState().getViewRequest() ?? defaultRequestFromSnapshot(snapshot);
			sendViewRequest(request, requestIdFloor);
		} catch {
			// Bootstrap failures are non-fatal; the next successful reconnect will retry.
		}
	});

	const handleClientEvent = useEffectEvent((event: WsClientEvent) => {
		if (event.type === "connection") {
			setConnectionStatus(event.status);
			if (event.status === "connected") {
				void bootstrapSnapshot();
				void loadMissingConfigSources();
			} else {
				viewSubscriptionLive = false;
			}
			return;
		}

		if (!applyServerMessageToStores(event.message) && activeRequestRef.current) {
			sendViewRequest(activeRequestRef.current);
		}
	});

	// biome-ignore lint/correctness/useExhaustiveDependencies: useEffectEvent returns stable callbacks by contract.
	useEffect(() => {
		const unsubscribeClient = client.subscribe(handleClientEvent);
		// Panning and zoom glides move the camera every frame. The first change in
		// a burst subscribes at once; the rest coalesce into one trailing request
		// for the latest view, so the server is not re-asked per mousemove.
		let lastSent: ViewRequest | null = null;
		let lastSentAt = Number.NEGATIVE_INFINITY;
		let pending: ReturnType<typeof setTimeout> | null = null;
		const flush = () => {
			pending = null;
			const request = deriveViewRequest(useViewportStore.getState());
			if (sameViewRequest(request, lastSent)) return;
			lastSent = request;
			lastSentAt = performance.now();
			sendViewRequest(request);
		};
		const unsubscribeViewport = useViewportStore.subscribe((state, prev) => {
			const nextRequest = deriveViewRequest(state);
			if (sameViewRequest(nextRequest, deriveViewRequest(prev))) return;
			if (pending !== null) return;
			const wait = VIEW_REQUEST_INTERVAL_MS - (performance.now() - lastSentAt);
			if (wait <= 0) {
				flush();
			} else {
				pending = setTimeout(flush, wait);
			}
		});

		client.connect();

		return () => {
			if (pending !== null) clearTimeout(pending);
			unsubscribeViewport();
			unsubscribeClient();
			viewSubscriptionLive = false;
			client.disconnect();
		};
	}, [client]);
}
