import { create } from "zustand";
import type { FertilityLayer } from "../types/generated/FertilityLayer.ts";
import type { FertilityLayerTarget } from "../types/generated/FertilityLayerTarget.ts";
import type { FoodConfig } from "../types/generated/FoodConfig.ts";
import type { FoodTypeConfig } from "../types/generated/FoodTypeConfig.ts";
import type { FounderProfile } from "../types/generated/FounderProfile.ts";
import type { SimulationConfig } from "../types/generated/SimulationConfig.ts";
import type { TerrainLayer } from "../types/generated/TerrainLayer.ts";
import type { WorldEdgeMode } from "../types/generated/WorldEdgeMode.ts";
import type { StartupRequest } from "../types/http.ts";
import { deepSet } from "../utils/deepSet.ts";

export interface StartupPreset {
	seed: number;
	population: {
		initial_creatures: number;
		founder_profile: FounderProfile;
	};
	world: {
		width: number;
		height: number;
		edge_mode: WorldEdgeMode;
		terrain: TerrainLayer[];
		world_seed: number | null;
		food: FoodConfig;
	};
	energy: {
		initial_energy: number;
	};
}

export interface StartupConfigState {
	/** Absent until the live config hydrates it; `fromServerConfig` is its one constructor. */
	preset: StartupPreset | null;
	touched: boolean;
	hydrated: boolean;

	updatePreset: (path: string, value: unknown) => void;
	/** Appends `template`, the projection's default food type, under the panel's label and colour. */
	addFoodType: (template: FoodTypeConfig) => void;
	removeFoodType: (index: number) => void;
	updateFoodType: (index: number, patch: Partial<FoodTypeConfig>) => void;
	/** Appends `template`, the projection's default fertility layer. */
	addFertilityLayer: (template: FertilityLayer) => void;
	updateFertilityLayerTarget: (index: number, target: FertilityLayerTarget) => void;
	randomizeSeed: () => void;
	hydrateFromServerConfig: (config: SimulationConfig) => void;
	applyRecipeConfig: (config: SimulationConfig) => void;
	reset: () => void;
}

export function randomSeed(): number {
	return Math.floor(Math.random() * 2 ** 32);
}

const FOOD_TYPE_COLORS = ["#22c55e", "#38bdf8", "#f97316", "#e879f9", "#facc15", "#2dd4bf"];

/** The default food type under the panel's label and colour for list position `index`. */
function newFoodType(template: FoodTypeConfig, index: number): FoodTypeConfig {
	return {
		...template,
		name: `Food ${index + 1}`,
		color: FOOD_TYPE_COLORS[index % FOOD_TYPE_COLORS.length] ?? template.color,
	};
}

function withFood(preset: StartupPreset, food: FoodConfig): StartupPreset {
	return { ...preset, world: { ...preset.world, food } };
}

/** Layer targets after removing food type `removedIndex`: its layers target all foods, later indices shift down. */
function updateFoodTypeTargetsAfterRemoval(
	layers: FertilityLayer[],
	removedIndex: number,
): FertilityLayer[] {
	return layers.map((layer) => {
		if (layer.target === "AllFoods") return layer;
		const currentIndex = layer.target.SingleType.type_idx;
		if (currentIndex === removedIndex) return { ...layer, target: "AllFoods" };
		if (currentIndex > removedIndex) {
			return { ...layer, target: { SingleType: { type_idx: currentIndex - 1 } } };
		}
		return layer;
	});
}

/** The preset a served config starts: its startup values under a fresh run seed. */
function fromServerConfig(config: SimulationConfig): StartupPreset {
	return {
		seed: randomSeed(),
		population: {
			initial_creatures: config.population.initial_creatures,
			founder_profile: config.population.founder_profile,
		},
		world: {
			width: config.world.width,
			height: config.world.height,
			edge_mode: config.world.edge_mode,
			terrain: structuredClone(config.world.terrain),
			world_seed: config.world.world_seed,
			food: structuredClone(config.world.food),
		},
		energy: { initial_energy: config.energy.lifecycle.initial_energy },
	};
}

/** Applies `update` to the held preset; nothing to edit until one is held. */
function editPreset(
	state: StartupConfigState,
	update: (preset: StartupPreset) => StartupPreset | null,
): Partial<StartupConfigState> {
	if (!state.preset) return {};
	const preset = update(state.preset);
	return preset ? { preset, touched: true } : {};
}

export const useStartupConfigStore = create<StartupConfigState>()((set) => ({
	preset: null,
	touched: false,
	hydrated: false,

	updatePreset: (path, value) =>
		set((s) =>
			editPreset(
				s,
				(preset) =>
					deepSet(
						preset as unknown as Record<string, unknown>,
						path,
						value,
					) as unknown as StartupPreset,
			),
		),

	addFoodType: (template) =>
		set((s) =>
			editPreset(s, (preset) => {
				const { food } = preset.world;
				return withFood(preset, {
					...food,
					types: [...food.types, newFoodType(template, food.types.length)],
				});
			}),
		),

	removeFoodType: (index) =>
		set((s) =>
			editPreset(s, (preset) => {
				const { food } = preset.world;
				if (food.types.length <= 1 || index < 0 || index >= food.types.length) return null;
				return withFood(preset, {
					...food,
					types: food.types.filter((_, currentIndex) => currentIndex !== index),
					fertility: {
						...food.fertility,
						layers: updateFoodTypeTargetsAfterRemoval(food.fertility.layers, index),
					},
				});
			}),
		),

	updateFoodType: (index, patch) =>
		set((s) =>
			editPreset(s, (preset) => {
				const { food } = preset.world;
				if (index < 0 || index >= food.types.length) return null;
				return withFood(preset, {
					...food,
					types: food.types.map((type, currentIndex) =>
						currentIndex === index ? { ...type, ...patch } : type,
					),
				});
			}),
		),

	addFertilityLayer: (template) =>
		set((s) =>
			editPreset(s, (preset) => {
				const { food } = preset.world;
				return withFood(preset, {
					...food,
					fertility: {
						...food.fertility,
						layers: [...food.fertility.layers, structuredClone(template)],
					},
				});
			}),
		),

	updateFertilityLayerTarget: (index, target) =>
		set((s) =>
			editPreset(s, (preset) => {
				const { food } = preset.world;
				if (index < 0 || index >= food.fertility.layers.length) return null;
				return withFood(preset, {
					...food,
					fertility: {
						...food.fertility,
						layers: food.fertility.layers.map((layer, currentIndex) =>
							currentIndex === index ? { ...layer, target: structuredClone(target) } : layer,
						),
					},
				});
			}),
		),

	randomizeSeed: () => set((s) => editPreset(s, (preset) => ({ ...preset, seed: randomSeed() }))),

	hydrateFromServerConfig: (config) =>
		set((s) => {
			if (s.hydrated || s.touched) {
				return s;
			}
			return {
				preset: fromServerConfig(config),
				hydrated: true,
			};
		}),

	applyRecipeConfig: (config) =>
		set((s) => {
			const preset = fromServerConfig(config);
			return {
				preset: s.preset ? { ...preset, seed: s.preset.seed } : preset,
				hydrated: true,
				touched: false,
			};
		}),

	reset: () =>
		set({
			preset: null,
			touched: false,
			hydrated: false,
		}),
}));

/** Build the startup API request from the current preset */
export function buildStartupRequest(preset: StartupPreset): StartupRequest {
	const seeds = [
		preset.seed,
		preset.world.world_seed,
		...preset.world.terrain.map((layer) => layer.seed),
		...preset.world.food.fertility.layers.map((layer) =>
			"Fbm" in layer.algorithm
				? layer.algorithm.Fbm.seed
				: "PoissonBlobs" in layer.algorithm
					? layer.algorithm.PoissonBlobs.seed
					: "Channels" in layer.algorithm
						? layer.algorithm.Channels.seed
						: null,
		),
	];
	if (seeds.some((seed) => seed != null && (!Number.isSafeInteger(seed) || seed < 0))) {
		throw new Error(
			"The numeric editor requires safe integer seeds (0–9007199254740991). Load the recipe again to preserve larger seeds exactly.",
		);
	}

	return {
		seed: preset.seed,
		population: {
			initial_creatures: preset.population.initial_creatures,
			founder_profile: preset.population.founder_profile,
		},
		world: {
			width: preset.world.width,
			height: preset.world.height,
			edge_mode: preset.world.edge_mode,
			terrain: structuredClone(preset.world.terrain),
			world_seed: preset.world.world_seed,
			food: structuredClone(preset.world.food),
		},
		energy: {
			lifecycle: { initial_energy: preset.energy.initial_energy },
		},
	};
}
