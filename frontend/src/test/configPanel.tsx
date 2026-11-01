import type { ReactNode } from "react";
import { ConfigDefaultsContext } from "../components/config-panel/shared/defaults.ts";
import { type StartupPreset, useStartupConfigStore } from "../stores/startupConfig.ts";
import type { SimulationConfig } from "../types/generated/SimulationConfig.ts";
import { MOCK_CONFIG, MOCK_DEFAULTS } from "./fixtures.ts";

/** A served config with fertility on and two Poisson layers: test data for the Restart tab. */
export const STARTUP_CONFIG: SimulationConfig = {
	...MOCK_CONFIG,
	world: {
		...MOCK_CONFIG.world,
		food: {
			...MOCK_CONFIG.world.food,
			fertility: {
				...MOCK_CONFIG.world.food.fertility,
				enabled: true,
				layers: [
					{
						weight: 1.0,
						target: "AllFoods",
						algorithm: {
							PoissonBlobs: {
								blob_count: 900,
								min_radius: 5,
								max_radius: 15,
								falloff: 0.5,
								seed: null,
							},
						},
					},
					{
						weight: 1.0,
						target: "AllFoods",
						algorithm: { Uniform: { value: 0.5 } },
					},
				],
			},
		},
	},
};

/** Renders config rows and sections inside the mock defaults projection. */
export function WithMockDefaults({ children }: { children: ReactNode }) {
	return <ConfigDefaultsContext value={MOCK_DEFAULTS}>{children}</ConfigDefaultsContext>;
}

/** Resets the startup store and hydrates its preset from `config`. */
export function hydrateStartupPreset(config: SimulationConfig = STARTUP_CONFIG): void {
	useStartupConfigStore.getState().reset();
	useStartupConfigStore.getState().hydrateFromServerConfig(config);
}

/** The startup store's preset; a test that reads it has hydrated one. */
export function heldPreset(): StartupPreset {
	const { preset } = useStartupConfigStore.getState();
	if (!preset) throw new Error("no startup preset is held");
	return preset;
}
