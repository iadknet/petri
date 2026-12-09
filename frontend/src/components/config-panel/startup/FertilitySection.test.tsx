import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, it } from "vitest";
import { buildStartupRequest, useStartupConfigStore } from "../../../stores/startupConfig.ts";
import { heldPreset, hydrateStartupPreset, WithMockDefaults } from "../../../test/configPanel.tsx";
import { MOCK_DEFAULTS } from "../../../test/fixtures.ts";
import { FertilitySection } from "./FertilitySection.tsx";

function Harness() {
	const preset = useStartupConfigStore((s) => s.preset);
	const update = useStartupConfigStore((s) => s.updatePreset);
	const addLayer = useStartupConfigStore((s) => s.addFertilityLayer);
	const updateTarget = useStartupConfigStore((s) => s.updateFertilityLayerTarget);
	return (
		<FertilitySection
			startupPreset={preset!}
			updateStartupPreset={update}
			addFertilityLayer={() => addLayer(MOCK_DEFAULTS.fertility_layer)}
			updateFertilityLayerTarget={updateTarget}
		/>
	);
}

function firstRequestLayer() {
	return buildStartupRequest(heldPreset()).world?.food?.fertility?.layers[0];
}

beforeEach(() => hydrateStartupPreset());

it("edits a channels layer with max blend into the startup request", () => {
	render(<Harness />, { wrapper: WithMockDefaults });
	const algorithm = screen.getByTestId("startup-field-fertility-layer-0-algorithm");
	fireEvent.change(algorithm, { target: { value: "Channels" } });
	expect((algorithm as HTMLSelectElement).value).toBe("Channels");
	fireEvent.change(screen.getByTestId("startup-field-fertility-layer-0-channels-width"), {
		target: { value: "4" },
	});
	fireEvent.change(screen.getByTestId("startup-field-fertility-layer-0-channels-value"), {
		target: { value: "0.25" },
	});
	fireEvent.change(screen.getByTestId("startup-field-fertility-layer-0-blend"), {
		target: { value: "Max" },
	});

	const layer = firstRequestLayer();
	expect(layer?.blend).toBe("Max");
	expect(layer?.algorithm).toMatchObject({ Channels: { width: 4, value: 0.25 } });

	fireEvent.change(screen.getByTestId("startup-field-fertility-layer-0-blend"), {
		target: { value: "WeightedAverage" },
	});
	expect(firstRequestLayer()).not.toHaveProperty("blend");
});

it("adds a layer and starts a Poisson Blobs choice from the projection's default layer", () => {
	render(<Harness />, { wrapper: WithMockDefaults });
	fireEvent.click(screen.getByTestId("startup-fertility-add-layer"));
	expect(heldPreset().world.food.fertility.layers[2]).toEqual(MOCK_DEFAULTS.fertility_layer);

	fireEvent.change(screen.getByTestId("startup-field-fertility-layer-1-algorithm"), {
		target: { value: "PoissonBlobs" },
	});
	expect(heldPreset().world.food.fertility.layers[1]?.algorithm).toEqual(
		MOCK_DEFAULTS.fertility_layer.algorithm,
	);
});

it("reads an omitted blend as the projection's default blend", () => {
	render(<Harness />, { wrapper: WithMockDefaults });
	expect(heldPreset().world.food.fertility.layers[0]).not.toHaveProperty("blend");
	expect(screen.getByTestId("startup-field-fertility-layer-0-blend")).toHaveValue(
		MOCK_DEFAULTS.fertility_blend,
	);
});

it("resets fertility rows to the projection config's values", () => {
	render(<Harness />, { wrapper: WithMockDefaults });
	fireEvent.click(screen.getByTestId("reset-world-food-fertility-max_fertility"));
	expect(heldPreset().world.food.fertility.max_fertility).toBe(
		MOCK_DEFAULTS.config.world.food.fertility.max_fertility,
	);
});
