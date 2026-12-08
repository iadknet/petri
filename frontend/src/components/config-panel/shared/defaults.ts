import { createContext, useContext } from "react";
import type { DefaultsResponse } from "../../../types/generated/DefaultsResponse.ts";
import type { FounderUnits } from "../../../types/generated/FounderUnits.ts";
import { baselineValueAt } from "./baseline.ts";
import type { AnyFieldDef } from "./types.ts";

/**
 * The server's defaults projection. The panel renders its fields only once it
 * holds one, so every row and section reads it from here.
 */
export const ConfigDefaultsContext = createContext<DefaultsResponse | null>(null);

export function useConfigDefaults(): DefaultsResponse {
	const defaults = useContext(ConfigDefaultsContext);
	if (!defaults) throw new Error("config fields render only inside ConfigDefaultsContext");
	return defaults;
}

/**
 * A row's reset value: given explicitly, or the projection config's value at
 * the row's path (a Restart row's preset path mapped to its config path).
 * Undefined when the projection has no value there, so the row shows no reset.
 */
export function useDefaultValue<T>(path: string, explicit?: T): T | undefined {
	const { config } = useConfigDefaults();
	if (explicit !== undefined) return explicit;
	return baselineValueAt(config, path) as T | undefined;
}

/** A field's help text, rendered from the founder's unit counts where it names them. */
export function fieldTooltip(field: AnyFieldDef, founder: FounderUnits): string | undefined {
	return typeof field.tooltip === "function" ? field.tooltip(founder) : field.tooltip;
}
