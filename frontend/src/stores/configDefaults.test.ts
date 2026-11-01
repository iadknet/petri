import { renderHook, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { WsClientEvent } from "../api/protocol.ts";
import { api } from "../api/rest.ts";
import type { WsClient } from "../api/websocket.ts";
import { useViewSubscription } from "../hooks/useViewSubscription.ts";
import { MOCK_CONFIG, MOCK_DEFAULTS } from "../test/fixtures.ts";
import { useConfigStore } from "./config.ts";
import { loadMissingConfigSources, useConfigDefaultsStore } from "./configDefaults.ts";
import { useStartupConfigStore } from "./startupConfig.ts";

vi.mock("../api/rest.ts", async (importOriginal) => ({
	...(await importOriginal<typeof import("../api/rest.ts")>()),
	api: {
		getConfig: vi.fn(),
		getDefaults: vi.fn(),
		getSnapshot: vi.fn(() => new Promise(() => {})),
	},
}));

const CONFIG_RESPONSE = {
	protocol_version: "v3alpha2",
	state: "idle",
	config: MOCK_CONFIG,
} as const;

beforeEach(() => {
	vi.clearAllMocks();
	useConfigStore.getState().reset();
	useStartupConfigStore.getState().reset();
	useConfigDefaultsStore.getState().reset();
});

describe("loadMissingConfigSources", () => {
	it("fetches both sources and hydrates the config, the preset and the projection", async () => {
		vi.mocked(api.getConfig).mockResolvedValue(CONFIG_RESPONSE);
		vi.mocked(api.getDefaults).mockResolvedValue(MOCK_DEFAULTS);

		await loadMissingConfigSources();

		expect(useConfigStore.getState().serverConfig).toEqual(MOCK_CONFIG);
		expect(useStartupConfigStore.getState().preset?.world.width).toBe(MOCK_CONFIG.world.width);
		expect(useConfigDefaultsStore.getState()).toMatchObject({
			defaults: MOCK_DEFAULTS,
			status: "idle",
		});
	});

	it("fetches only the missing source, and nothing once both are held", async () => {
		vi.mocked(api.getConfig).mockResolvedValue(CONFIG_RESPONSE);
		vi.mocked(api.getDefaults).mockRejectedValueOnce(new Error("offline"));

		await loadMissingConfigSources();
		expect(useConfigDefaultsStore.getState().status).toBe("failed");
		expect(useConfigDefaultsStore.getState().defaults).toBeNull();

		vi.mocked(api.getDefaults).mockResolvedValue(MOCK_DEFAULTS);
		await loadMissingConfigSources();
		expect(api.getConfig).toHaveBeenCalledOnce();
		expect(api.getDefaults).toHaveBeenCalledTimes(2);
		expect(useConfigDefaultsStore.getState().status).toBe("idle");

		await loadMissingConfigSources();
		expect(api.getConfig).toHaveBeenCalledOnce();
		expect(api.getDefaults).toHaveBeenCalledTimes(2);
	});
});

describe("useViewSubscription", () => {
	it("fetches a missing source on every successful WebSocket connection", async () => {
		const listeners = new Set<(event: WsClientEvent) => void>();
		const client = {
			subscribe: (listener: (event: WsClientEvent) => void) => {
				listeners.add(listener);
				return () => listeners.delete(listener);
			},
			connect: () => {},
			disconnect: () => {},
			send: () => false,
		} as unknown as WsClient;
		const connect = () => {
			for (const listener of listeners) listener({ type: "connection", status: "connected" });
		};
		vi.mocked(api.getConfig).mockResolvedValue(CONFIG_RESPONSE);
		vi.mocked(api.getDefaults).mockRejectedValueOnce(new Error("offline"));
		renderHook(() => useViewSubscription(client));

		connect();
		await waitFor(() => expect(useConfigDefaultsStore.getState().status).toBe("failed"));

		vi.mocked(api.getDefaults).mockResolvedValue(MOCK_DEFAULTS);
		connect();
		await waitFor(() => expect(useConfigDefaultsStore.getState().defaults).toEqual(MOCK_DEFAULTS));
		expect(api.getConfig).toHaveBeenCalledOnce();
	});
});
