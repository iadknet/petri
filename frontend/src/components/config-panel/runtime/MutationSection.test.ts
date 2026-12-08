import { describe, expect, it } from "vitest";
import { MOCK_DEFAULTS } from "../../../test/fixtures.ts";
import { fieldTooltip } from "../shared/defaults.ts";
import { MUTATION_FIELDS } from "./MutationSection.tsx";
import { RUNTIME_CATEGORIES } from "./groups.ts";

function fieldFor(path: string) {
	const field = MUTATION_FIELDS.find((candidate) => candidate.path === path);
	if (!field) {
		throw new Error(`no field at ${path}`);
	}
	return field;
}

describe("per-chromosome mutation rates (T29.F04)", () => {
	it("offers the body rate beside the brain rate in the supply group, bounded to [0, 1]", () => {
		expect(fieldFor("mutation.body_per_unit_rate")).toMatchObject({ min: 0, max: 1 });
		const supply = RUNTIME_CATEGORIES.find((group) => group.id === "mutation")?.subgroups.find(
			(subgroup) => subgroup.title === "Supply",
		);
		const paths = supply?.fields.map((field) => field.path) ?? [];
		expect(paths.indexOf("mutation.body_per_unit_rate")).toBe(
			paths.indexOf("mutation.per_unit_rate") + 1,
		);
	});

	it("names the brain units on the brain rate and the body units on the body rate", () => {
		const founder = { ...MOCK_DEFAULTS.founder, brain_units: 81, body_units: 6 };
		const brain = fieldTooltip(fieldFor("mutation.per_unit_rate"), founder) ?? "";
		const body = fieldTooltip(fieldFor("mutation.body_per_unit_rate"), founder) ?? "";
		expect(brain).toMatch(/brain unit/);
		expect(brain).toContain("81 brain units");
		expect(brain).not.toMatch(/body/);
		expect(body).toMatch(/body gene/);
		expect(body).toContain("6 body genes");
	});
});
