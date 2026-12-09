import { beforeEach, describe, expect, it, vi } from "vitest";
import { heldPreset, hydrateStartupPreset, STARTUP_CONFIG } from "../test/configPanel.tsx";
import { MOCK_CONFIG, MOCK_DEFAULTS } from "../test/fixtures.ts";
import type { SimulationConfig } from "../types/generated/SimulationConfig.ts";
import { buildStartupRequest, useStartupConfigStore } from "./startupConfig.ts";

describe("StartupConfigStore", () => {
	beforeEach(() => {
		hydrateStartupPreset();
		vi.restoreAllMocks();
	});

	it("holds no preset until the live config hydrates it", () => {
		useStartupConfigStore.getState().reset();
		const store = useStartupConfigStore.getState();
		expect(store.preset).toBeNull();
		store.updatePreset("world.width", 512);
		store.addFoodType(MOCK_DEFAULTS.food_type);
		store.addFertilityLayer(MOCK_DEFAULTS.fertility_layer);
		store.randomizeSeed();
		expect(useStartupConfigStore.getState().preset).toBeNull();
	});

	it("hydrates once from server config", () => {
		hydrateStartupPreset(MOCK_CONFIG);
		const preset = heldPreset();
		expect(preset.population.initial_creatures).toBe(50);
		expect(preset.world.width).toBe(400);
		expect(preset.world.food).toEqual(MOCK_CONFIG.world.food);
		expect(preset.world.food).not.toBe(MOCK_CONFIG.world.food);
		expect(preset.energy.initial_energy).toBe(20);

		const wider = { ...MOCK_CONFIG, world: { ...MOCK_CONFIG.world, width: 300 } };
		useStartupConfigStore.getState().hydrateFromServerConfig(wider);
		expect(heldPreset()).toBe(preset);

		useStartupConfigStore.getState().reset();
		useStartupConfigStore.getState().hydrateFromServerConfig(wider);
		expect(heldPreset().world.width).toBe(300);
	});

	it("takes the served food config as it is", () => {
		const config = structuredClone(MOCK_CONFIG);
		config.world.food.types = [];
		hydrateStartupPreset(config);
		expect(buildStartupRequest(heldPreset()).world?.food?.types).toEqual([]);
	});

	it("does not overwrite user edits after touch", () => {
		useStartupConfigStore.getState().updatePreset("world.width", 512);

		useStartupConfigStore.getState().hydrateFromServerConfig({
			...MOCK_CONFIG,
			world: { ...MOCK_CONFIG.world, width: 300 },
		});

		expect(heldPreset().world.width).toBe(512);
	});

	it("randomizeSeed updates the seed", () => {
		vi.spyOn(Math, "random").mockReturnValue(0.123456);
		const before = heldPreset().seed;
		useStartupConfigStore.getState().randomizeSeed();
		const after = heldPreset().seed;
		expect(after).not.toBe(before);
		expect(after).toBe(Math.floor(0.123456 * 2 ** 32));
	});

	it("buildStartupRequest sends no retired startup ramp section", () => {
		const req = buildStartupRequest(heldPreset());
		expect(req).not.toHaveProperty("startup");
		expect(req).not.toHaveProperty("nutrition");
	});

	it("hydrates fertility and annealing values from server config", () => {
		const configWithFertility: SimulationConfig = {
			...MOCK_CONFIG,
			world: {
				...MOCK_CONFIG.world,
				food: {
					...MOCK_CONFIG.world.food,
					fertility: {
						enabled: true,
						min_fertility: 0.4,
						max_fertility: 1.8,
						layers: [{ algorithm: { Uniform: { value: 0.0 } }, weight: 1.0, target: "AllFoods" }],
					},
					annealing: {
						enabled: true,
						ramp_ticks: 9000,
						initial_min_fertility: 0.6,
						initial_max_fertility: 1.4,
					},
				},
			},
		};

		hydrateStartupPreset(configWithFertility);

		const preset = heldPreset();
		const [primaryType] = preset.world.food.types;
		expect(primaryType!.initial_density).toBe(1.0);
		expect(primaryType!.initial_coverage).toBe(0.15);
		expect(preset.world.food.fertility).toEqual(configWithFertility.world.food.fertility);
		expect(preset.world.food.annealing).toEqual(configWithFertility.world.food.annealing);
	});

	it("adds a food type as the default food type under the panel's label and colour", () => {
		useStartupConfigStore.getState().addFoodType(MOCK_DEFAULTS.food_type);

		expect(heldPreset().world.food.types[1]).toEqual({
			...MOCK_DEFAULTS.food_type,
			name: "Food 2",
			color: "#38bdf8",
		});
	});

	it("adds a fertility layer as the default layer", () => {
		useStartupConfigStore.getState().addFertilityLayer(MOCK_DEFAULTS.fertility_layer);

		const layers = heldPreset().world.food.fertility.layers;
		expect(layers).toHaveLength(3);
		expect(layers[2]).toEqual(MOCK_DEFAULTS.fertility_layer);
		expect(layers[2]).not.toBe(MOCK_DEFAULTS.fertility_layer);
	});

	it("supports typed food type actions and retargets fertility layers on removal", () => {
		const store = useStartupConfigStore.getState();
		store.updateFertilityLayerTarget(0, { SingleType: { type_idx: 0 } });
		store.addFoodType(MOCK_DEFAULTS.food_type);
		store.updateFertilityLayerTarget(1, { SingleType: { type_idx: 1 } });
		store.updateFoodType(1, {
			name: "Blue Food",
			color: "#3b82f6",
			initial_density: 0.8,
			initial_coverage: 0.3,
			growth_inhibitor: 0.45,
		});

		expect(heldPreset().world.food.types).toHaveLength(2);
		expect(heldPreset().world.food.types[1]).toMatchObject({
			name: "Blue Food",
			color: "#3b82f6",
			initial_density: 0.8,
			initial_coverage: 0.3,
			growth_inhibitor: 0.45,
		});

		store.removeFoodType(0);

		const preset = heldPreset();
		expect(preset.world.food.types).toHaveLength(1);
		expect(preset.world.food.types[0]).toMatchObject({ name: "Blue Food" });
		expect(preset.world.food.fertility.layers[0]!.target).toEqual("AllFoods");
		expect(preset.world.food.fertility.layers[1]!.target).toEqual({
			SingleType: { type_idx: 0 },
		});
	});

	it("keeps the last food type", () => {
		useStartupConfigStore.getState().removeFoodType(0);
		expect(heldPreset().world.food.types).toHaveLength(1);
	});

	it("serializes explicit fertility targets in startup requests", () => {
		const store = useStartupConfigStore.getState();
		store.addFoodType(MOCK_DEFAULTS.food_type);
		store.updateFertilityLayerTarget(0, { SingleType: { type_idx: 1 } });

		const req = buildStartupRequest(heldPreset());
		expect(req.world?.food?.fertility?.layers[0]?.target).toEqual({
			SingleType: { type_idx: 1 },
		});
	});

	it("rejects unsafe channels layer seeds", () => {
		useStartupConfigStore.getState().updatePreset("world.food.fertility.layers", [
			{
				weight: 1.0,
				target: "AllFoods",
				algorithm: {
					Channels: {
						octaves: 4,
						frequency: 0.01,
						lacunarity: 2.0,
						persistence: 0.5,
						width: 3,
						value: 0.25,
						seed: Number.MAX_SAFE_INTEGER + 1,
					},
				},
			},
		]);
		expect(() => buildStartupRequest(heldPreset())).toThrow(/requires safe integer seeds/);
	});

	it("carries channels layers and max blend through startup requests", () => {
		const channels = {
			Channels: {
				octaves: 4,
				frequency: 0.01,
				lacunarity: 2.0,
				persistence: 0.5,
				width: 3,
				value: 0.25,
				seed: 11,
			},
		};
		useStartupConfigStore.getState().updatePreset("world.food.fertility.layers", [
			{ weight: 1.0, target: "AllFoods", algorithm: { Uniform: { value: 0.5 } } },
			{ weight: 1.0, target: "AllFoods", algorithm: channels, blend: "Max" },
		]);

		const layers = buildStartupRequest(heldPreset()).world?.food?.fertility?.layers;
		expect(layers?.[0]).not.toHaveProperty("blend");
		expect(layers?.[1]).toEqual({
			algorithm: channels,
			weight: 1.0,
			target: "AllFoods",
			blend: "Max",
		});
	});

	it("buildStartupRequest includes split food, fertility, and annealing settings", () => {
		const store = useStartupConfigStore.getState();
		store.updatePreset("world.food.fertility.enabled", true);
		store.updatePreset("world.food.fertility.min_fertility", 0.5);
		store.updatePreset("world.food.fertility.max_fertility", 1.6);
		store.updatePreset("world.food.types.0.initial_density", 0.75);
		store.updatePreset("world.food.types.0.initial_coverage", 0.4);
		store.updatePreset("world.food.annealing.enabled", true);
		store.updatePreset("world.food.annealing.ramp_ticks", 12000);
		store.updatePreset("world.food.annealing.initial_min_fertility", 0.7);
		store.updatePreset("world.food.annealing.initial_max_fertility", 1.3);
		store.updatePreset("world.food.fertility.layers", [
			{
				weight: 0.65,
				target: "AllFoods",
				algorithm: {
					Fbm: {
						octaves: 4,
						frequency: 0.07,
						lacunarity: 2.1,
						persistence: 0.48,
						seed: 42,
					},
				},
			},
		]);

		const req = buildStartupRequest(heldPreset());
		expect(req.world?.food).toMatchObject({
			shared: {
				occupancy_depletion: {
					enabled: true,
					deposit_per_occupied_tick: 0.08,
				},
				grazing: {
					enabled: true,
					factor: 0.5,
					floor: 0.05,
					recovery_ticks: 1000,
				},
			},
			types: expect.arrayContaining([
				expect.objectContaining({
					name: "Primary Food",
					color: "#22c55e",
					initial_density: 0.75,
					initial_coverage: 0.4,
					growth_inhibitor: 0.2,
				}),
			]),
			fertility: {
				enabled: true,
				min_fertility: 0.5,
				max_fertility: 1.6,
				layers: [
					{
						target: "AllFoods",
					},
				],
			},
			annealing: {
				enabled: true,
				ramp_ticks: 12000,
				initial_min_fertility: 0.7,
				initial_max_fertility: 1.3,
			},
		});
	});

	it("buildStartupRequest preserves fertility layer algorithm configuration", () => {
		useStartupConfigStore.getState().updatePreset("world.food.fertility.layers", [
			{
				weight: 0.65,
				target: "AllFoods",
				algorithm: {
					Fbm: {
						octaves: 4,
						frequency: 0.07,
						lacunarity: 2.1,
						persistence: 0.48,
						seed: 42,
					},
				},
			},
		]);

		const req = buildStartupRequest(heldPreset());
		expect(req.world?.food?.fertility?.layers).toEqual([
			{
				weight: 0.65,
				algorithm: {
					Fbm: {
						octaves: 4,
						frequency: 0.07,
						lacunarity: 2.1,
						persistence: 0.48,
						seed: 42,
					},
				},
				target: "AllFoods",
			},
		]);
	});

	it("sends the preset's food config as held", () => {
		expect(buildStartupRequest(heldPreset()).world?.food).toEqual(STARTUP_CONFIG.world.food);
	});
});

it("hydrates ordered terrain layers and optional map/layer seeds without aliasing", () => {
	const config = structuredClone(MOCK_CONFIG);
	config.world.world_seed = 123;
	config.world.terrain = [
		{
			params: { pattern_type: "Noise", density: 0.2, cluster_size: 3 },
			seed: 456,
			bounds: { x: 2, y: 3, width: 20, height: 30 },
		},
		{
			params: { pattern_type: "Maze", corridor_width: 2, wall_thickness: 1, open_center_radius: 0 },
			seed: null,
			bounds: null,
		},
	];
	hydrateStartupPreset(config);
	const request = buildStartupRequest(heldPreset());
	expect(request.world?.terrain).toEqual(config.world.terrain);
	expect(request.world?.world_seed).toBe(123);
	config.world.terrain.reverse();
	expect(request.world?.terrain?.[0]?.params.pattern_type).toBe("Noise");
});

it("rejects unsafe hydrated seeds before a normal restart", () => {
	const config = structuredClone(MOCK_CONFIG);
	config.world.world_seed = Number.MAX_SAFE_INTEGER + 1;
	hydrateStartupPreset(config);
	expect(() => buildStartupRequest(heldPreset())).toThrow(/safe integer/);
});

it("refreshes recipe startup controls without changing the selected run seed", () => {
	hydrateStartupPreset();
	useStartupConfigStore.getState().updatePreset("seed", 42);
	useStartupConfigStore.getState().applyRecipeConfig(MOCK_CONFIG);
	expect(heldPreset().seed).toBe(42);
	expect(heldPreset().world.width).toBe(MOCK_CONFIG.world.width);
});

it("retains overrides, zero and inheritance through hydration and startup requests", () => {
	const config = structuredClone(MOCK_CONFIG);
	Object.assign(config.world.food.types[0]!, {
		energy_per_unit: 12,
		growth_rate: null,
		recovery_spawn_rate: 0,
		initial_fertility_only: true,
	});
	hydrateStartupPreset(config);
	const first = buildStartupRequest(heldPreset()).world?.food?.types?.[0];
	expect(first).toMatchObject({
		energy_per_unit: 12,
		growth_rate: null,
		recovery_spawn_rate: 0,
		initial_fertility_only: true,
	});
	useStartupConfigStore.getState().updateFoodType(0, { energy_per_unit: null });
	expect(buildStartupRequest(heldPreset()).world?.food?.types?.[0]).toMatchObject({
		energy_per_unit: null,
		growth_rate: null,
		recovery_spawn_rate: 0,
	});
});

it("hydrates the founder profile and carries it through startup requests", () => {
	const config = structuredClone(MOCK_CONFIG);
	config.population.founder_profile = "forage_first_sparse_balanced";
	hydrateStartupPreset(config);
	const preset = heldPreset();
	expect(preset.population.founder_profile).toBe("forage_first_sparse_balanced");
	expect(buildStartupRequest(preset).population).toEqual({
		initial_creatures: 50,
		founder_profile: "forage_first_sparse_balanced",
	});
});
