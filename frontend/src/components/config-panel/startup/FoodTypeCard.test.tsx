import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, it } from "vitest";
import { buildStartupRequest, useStartupConfigStore } from "../../../stores/startupConfig.ts";
import { heldPreset, hydrateStartupPreset, WithMockDefaults } from "../../../test/configPanel.tsx";
import { MOCK_DEFAULTS } from "../../../test/fixtures.ts";
import { FoodTypesSection } from "./FoodTypesSection.tsx";

function Harness() {
	const state = useStartupConfigStore();
	return (
		<FoodTypesSection
			startupPreset={state.preset!}
			addFoodType={() => state.addFoodType(MOCK_DEFAULTS.food_type)}
			removeFoodType={state.removeFoodType}
			updateFoodType={state.updateFoodType}
			sharedEatReward={5}
			maxFoodDensity={1}
		/>
	);
}
beforeEach(() => hydrateStartupPreset());
it("makes shared inheritance explicit and preserves an explicit zero override", () => {
	render(<Harness />, { wrapper: WithMockDefaults });
	const input = screen.getByLabelText("Energy per density unit");
	expect(input).toBeDisabled();
	fireEvent.click(screen.getByLabelText("Use shared Energy per density unit"));
	expect(input).not.toBeDisabled();
	fireEvent.change(input, { target: { value: "0" } });
	fireEvent.click(screen.getByLabelText("Seed only positive-fertility cells"));
	expect(buildStartupRequest(heldPreset()).world?.food?.types?.[0]).toMatchObject({
		energy_per_unit: 0,
		initial_fertility_only: true,
	});
	fireEvent.click(screen.getByLabelText("Use shared Energy per density unit"));
	expect(buildStartupRequest(heldPreset()).world?.food?.types?.[0]?.energy_per_unit).toBeNull();
});
it("resets a card row to the projection's default food type", () => {
	render(<Harness />, { wrapper: WithMockDefaults });
	fireEvent.click(screen.getByTestId("reset-world-food-types-0-initial_coverage"));
	fireEvent.click(screen.getByTestId("reset-world-food-types-0-initial_density"));
	fireEvent.click(screen.getByTestId("reset-world-food-types-0-growth_inhibitor"));
	expect(heldPreset().world.food.types[0]).toMatchObject({
		initial_coverage: MOCK_DEFAULTS.food_type.initial_coverage,
		initial_density: MOCK_DEFAULTS.food_type.initial_density,
		growth_inhibitor: MOCK_DEFAULTS.food_type.growth_inhibitor,
	});
});
it("adds a food type that starts from the projection's default food type", () => {
	render(<Harness />, { wrapper: WithMockDefaults });
	fireEvent.click(screen.getByTestId("startup-food-type-add"));
	expect(heldPreset().world.food.types[1]).toMatchObject({
		initial_density: MOCK_DEFAULTS.food_type.initial_density,
		initial_coverage: MOCK_DEFAULTS.food_type.initial_coverage,
		growth_inhibitor: MOCK_DEFAULTS.food_type.growth_inhibitor,
		name: "Food 2",
	});
});
