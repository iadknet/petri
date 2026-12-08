import { create } from "zustand";
import { api } from "../api/rest.ts";
import type { DefaultsResponse } from "../types/generated/DefaultsResponse.ts";
import { useConfigStore } from "./config.ts";
import { useStartupConfigStore } from "./startupConfig.ts";

/** Where fetching the panel's two sources stands: the live config and the defaults projection. */
export type ConfigSourcesStatus = "idle" | "loading" | "failed";

export interface ConfigDefaultsState {
	/** The server's defaults projection; fixed while a server runs, so never refreshed. */
	defaults: DefaultsResponse | null;
	status: ConfigSourcesStatus;

	setDefaults: (defaults: DefaultsResponse) => void;
	setStatus: (status: ConfigSourcesStatus) => void;
	reset: () => void;
}

export const useConfigDefaultsStore = create<ConfigDefaultsState>()((set) => ({
	defaults: null,
	status: "idle",

	setDefaults: (defaults) => set({ defaults }),
	setStatus: (status) => set({ status }),
	reset: () => set({ defaults: null, status: "idle" }),
}));

let inFlight: Promise<void> | null = null;

/**
 * Fetches whichever of the live config and the defaults projection the panel
 * does not hold yet. Runs at startup, on every WebSocket connection, after a
 * config fetch and from the panel's Retry; a call while one runs joins it.
 */
export function loadMissingConfigSources(): Promise<void> {
	if (inFlight) return inFlight;
	const sources = useConfigDefaultsStore.getState();
	const needConfig =
		useConfigStore.getState().serverConfig === null ||
		useStartupConfigStore.getState().preset === null;
	const needDefaults = sources.defaults === null;
	if (!needConfig && !needDefaults) return Promise.resolve();

	sources.setStatus("loading");
	inFlight = Promise.allSettled([
		needConfig &&
			api.getConfig().then((res) => {
				useConfigStore.getState().setServerConfig(res.config, res.state);
				useStartupConfigStore.getState().hydrateFromServerConfig(res.config);
			}),
		needDefaults && api.getDefaults().then(useConfigDefaultsStore.getState().setDefaults),
	])
		.then((results) => {
			const failed = results.some((result) => result.status === "rejected");
			useConfigDefaultsStore.getState().setStatus(failed ? "failed" : "idle");
		})
		.finally(() => {
			inFlight = null;
		});
	return inFlight;
}
