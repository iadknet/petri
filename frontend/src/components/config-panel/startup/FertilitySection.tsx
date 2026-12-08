import { randomSeed } from "../../../stores/startupConfig.ts";
import type { FertilityAlgorithm } from "../../../types/generated/FertilityAlgorithm.ts";
import type { FertilityBlend } from "../../../types/generated/FertilityBlend.ts";
import type { FertilityLayer } from "../../../types/generated/FertilityLayer.ts";
import type { FertilityLayerTarget } from "../../../types/generated/FertilityLayerTarget.ts";
import { FieldGroup } from "../shared/FieldGroup.tsx";
import { FieldRow } from "../shared/FieldRow.tsx";
import { NUMBER_INPUT_CLASS } from "../shared/FieldRow.tsx";
import { NumberInput } from "../shared/NumberInput.tsx";
import { RandomSeedButton } from "../shared/RandomSeedButton.tsx";
import { ToggleRow } from "../shared/ToggleRow.tsx";
import { Tooltip } from "../shared/Tooltip.tsx";
import { useConfigDefaults } from "../shared/defaults.ts";
import { getByPath } from "../shared/pathUtils.ts";
import type { BooleanFieldDef, FieldDef, StartupSectionProps } from "../shared/types.ts";

export const FERTILITY_TOGGLE: BooleanFieldDef = {
	path: "world.food.fertility.enabled",
	label: "Enable Fertility Layer",
	testId: "startup-field-fertility-enabled",
	tooltip: "When enabled, spatial fertility multipliers affect food growth rates across the world",
};

export const FERTILITY_FIELDS: FieldDef[] = [
	{
		path: "world.food.fertility.min_fertility",
		label: "Min Fertility",
		min: 0.0,
		max: 5.0,
		step: 0.1,
		testId: "startup-field-fertility-min",
		tooltip: "Minimum growth multiplier for barren zones",
	},
	{
		path: "world.food.fertility.max_fertility",
		label: "Max Fertility",
		min: 0.0,
		max: 5.0,
		step: 0.1,
		testId: "startup-field-fertility-max",
		tooltip: "Maximum growth multiplier for fertile zones",
	},
];

export const ANNEALING_TOGGLE: BooleanFieldDef = {
	path: "world.food.annealing.enabled",
	label: "Enable Warmup Annealing",
	testId: "startup-field-annealing-enabled",
	tooltip:
		"When enabled, fertility severity ramps gradually from friendly initial values to target values",
};

export const ANNEALING_FIELDS: FieldDef[] = [
	{
		path: "world.food.annealing.ramp_ticks",
		label: "Ramp Ticks",
		min: 0,
		max: 1000000,
		step: 100,
		testId: "startup-field-annealing-ramp-ticks",
		sliderMax: 50000,
		tooltip:
			"Ticks over which fertility severity ramps from initial to target values; 0 skips the ramp",
	},
	{
		path: "world.food.annealing.initial_min_fertility",
		label: "Initial Min Fertility",
		min: 0.0,
		max: 5.0,
		step: 0.1,
		testId: "startup-field-annealing-initial-min",
		tooltip: "Starting minimum fertility (friendlier for founders)",
	},
	{
		path: "world.food.annealing.initial_max_fertility",
		label: "Initial Max Fertility",
		min: 0.0,
		max: 5.0,
		step: 0.1,
		testId: "startup-field-annealing-initial-max",
		tooltip: "Starting maximum fertility (less extreme early)",
	},
];

type FertilityAlgorithmType = "Uniform" | "Fbm" | "PoissonBlobs" | "Channels";

const FBM_TOOLTIPS = {
	octaves:
		"How many detail layers are stacked together for richer texture. More octaves means more tiny detail.",
	frequency:
		"How zoomed in the pattern is. Higher makes smaller, busier patches. Lower makes larger zones.",
	lacunarity:
		"How much smaller each next detail layer gets. Higher values add finer little details.",
	persistence:
		"How strong those smaller detail layers stay. Lower fades them out faster, higher keeps them visible.",
	useSeed:
		"Turn this on to lock the random pattern so it repeats exactly when you use the same seed.",
	seed: "A number that picks the pattern. Same seed gives the same pattern; different seed gives a different one.",
} as const;

const UNIFORM_TOOLTIPS = {
	value:
		"One single flat fertility value everywhere. Higher boosts growth everywhere, lower slows growth everywhere.",
} as const;

const POISSON_TOOLTIPS = {
	blobCount: "How many fertility islands to drop on the map.",
	minRadius: "Smallest island size allowed.",
	maxRadius: "Largest island size allowed.",
	falloff: "How softly each island fades at the edges. Higher means gentler blending.",
	useSeed:
		"Turn this on to lock island placement so it repeats exactly when you use the same seed.",
	seed: "A number that picks island placement. Same seed gives the same island layout.",
} as const;

const CHANNELS_TOOLTIPS = {
	frequency:
		"How closely the channels are spaced. Higher packs more, shorter channels; lower spreads fewer, longer ones.",
	octaves: "How wavy the channels run. More octaves add finer bends.",
	width: "How many cells across each channel is.",
	value: "Fertility on a channel, from -1 (barren) to 1. Cells off the channels are barren.",
	useSeed:
		"Turn this on to lock the channel layout so it repeats exactly when you use the same seed.",
	seed: "A number that picks the channel layout. Same seed gives the same channels.",
} as const;

const BLEND_TOOLTIP =
	"Weighted Average mixes this layer into the others by weight. Max raises each cell to at least this layer's value without diluting the others; its weight is ignored.";

/**
 * A layer's algorithm after choosing `type`: Poisson Blobs starts from the
 * served default layer's algorithm; the core gives the others no default, so
 * they start from the panel's own values.
 */
function startingAlgorithm(
	type: FertilityAlgorithmType,
	defaultLayer: FertilityLayer,
): FertilityAlgorithm {
	switch (type) {
		case "Uniform":
			return { Uniform: { value: 0.0 } };
		case "Fbm":
			return {
				Fbm: {
					octaves: 4,
					frequency: 0.04,
					lacunarity: 2.0,
					persistence: 0.5,
					seed: null,
				},
			};
		case "PoissonBlobs":
			return structuredClone(defaultLayer.algorithm);
		case "Channels":
			return {
				Channels: {
					octaves: 4,
					frequency: 0.01,
					lacunarity: 2.0,
					persistence: 0.5,
					width: 3.0,
					value: 1.0,
					seed: null,
				},
			};
		default:
			return { Uniform: { value: 0.0 } };
	}
}

function targetValue(target: FertilityLayerTarget | undefined): string {
	if (!target || target === "AllFoods") {
		return "all_foods";
	}
	return `single_type:${target.SingleType.type_idx}`;
}

function parseTarget(value: string): FertilityLayerTarget {
	if (value === "all_foods") {
		return "AllFoods";
	}

	const [kind, idx] = value.split(":");
	if (kind === "single_type") {
		const parsed = Number(idx);
		if (Number.isFinite(parsed) && parsed >= 0) {
			return { SingleType: { type_idx: parsed } };
		}
	}

	return "AllFoods";
}

function algorithmType(algorithm: FertilityAlgorithm): FertilityAlgorithmType {
	if ("Uniform" in algorithm) return "Uniform";
	if ("Fbm" in algorithm) return "Fbm";
	if ("Channels" in algorithm) return "Channels";
	return "PoissonBlobs";
}

/** Set `seed`, or drop the key when `seed` is undefined (the server derives one). */
function withSeed<T extends { seed?: number | null }>(params: T, seed: number | undefined): T {
	const { seed: _previous, ...rest } = params;
	return (seed === undefined ? rest : { ...rest, seed }) as T;
}

/** A layer with `blend` set, or with the key dropped for the served default blend. */
function withBlend(
	layer: FertilityLayer,
	blend: FertilityBlend,
	defaultBlend: FertilityBlend,
): FertilityLayer {
	const { blend: _previous, ...rest } = layer;
	return blend === defaultBlend ? rest : { ...rest, blend };
}

interface LayerFieldProps {
	label: string;
	testId: string;
	value: number;
	onChange: (value: number) => void;
	tooltip?: string;
	min?: number;
	max?: number;
	step?: number;
	onRandomize?: () => void;
}

function LayerField({
	label,
	testId,
	value,
	onChange,
	tooltip,
	min,
	max,
	step,
	onRandomize,
}: LayerFieldProps) {
	return (
		<div className="flex items-center justify-between gap-2 py-0.5 pl-2">
			<label
				htmlFor={`${testId}-input`}
				className="flex items-center gap-1 text-[11px] text-slate-400"
			>
				{label}
				{tooltip && <Tooltip text={tooltip} />}
			</label>
			<div className="flex items-center gap-1">
				<NumberInput
					id={`${testId}-input`}
					data-testid={testId}
					value={value}
					min={min}
					max={max === undefined ? Number.MAX_SAFE_INTEGER : max}
					step={step}
					integer={step !== undefined && Number.isInteger(step)}
					onChange={onChange}
					className={NUMBER_INPUT_CLASS}
				/>
				{onRandomize && (
					<RandomSeedButton label={label} testId={`${testId}-randomize`} onClick={onRandomize} />
				)}
			</div>
		</div>
	);
}

interface FbmShape {
	octaves: number;
	frequency: number;
	lacunarity: number;
	persistence: number;
}

interface FbmShapeFieldsProps<T extends FbmShape> {
	shape: T;
	testIdPrefix: string;
	tooltips: Record<keyof FbmShape, string>;
	onChange: (shape: T) => void;
}

function FbmShapeFields<T extends FbmShape>({
	shape,
	testIdPrefix,
	tooltips,
	onChange,
}: FbmShapeFieldsProps<T>) {
	return (
		<>
			<LayerField
				label="Octaves"
				testId={`${testIdPrefix}-octaves`}
				value={shape.octaves}
				tooltip={tooltips.octaves}
				min={1}
				max={12}
				step={1}
				onChange={(value) => onChange({ ...shape, octaves: Math.round(value) })}
			/>
			<LayerField
				label="Frequency"
				testId={`${testIdPrefix}-frequency`}
				value={shape.frequency}
				tooltip={tooltips.frequency}
				min={0.001}
				max={1}
				step={0.001}
				onChange={(value) => onChange({ ...shape, frequency: value })}
			/>
			<LayerField
				label="Lacunarity"
				testId={`${testIdPrefix}-lacunarity`}
				value={shape.lacunarity}
				tooltip={tooltips.lacunarity}
				min={0.5}
				max={4}
				step={0.05}
				onChange={(value) => onChange({ ...shape, lacunarity: value })}
			/>
			<LayerField
				label="Persistence"
				testId={`${testIdPrefix}-persistence`}
				value={shape.persistence}
				tooltip={tooltips.persistence}
				min={0}
				max={1}
				step={0.01}
				onChange={(value) => onChange({ ...shape, persistence: value })}
			/>
		</>
	);
}

interface SeedFieldsProps {
	seed: number | null | undefined;
	testIdPrefix: string;
	tooltips: { useSeed: string; seed: string };
	/** `undefined` clears the seed so the server derives one from the world seed. */
	onChange: (seed: number | undefined) => void;
}

function SeedFields({ seed, testIdPrefix, tooltips, onChange }: SeedFieldsProps) {
	return (
		<>
			<div className="flex items-center justify-between gap-2 py-0.5 pl-2">
				<label
					htmlFor={`${testIdPrefix}-seed-enabled-input`}
					className="flex items-center gap-1 text-[11px] text-slate-400"
				>
					Use Seed
					<Tooltip text={tooltips.useSeed} />
				</label>
				<input
					id={`${testIdPrefix}-seed-enabled-input`}
					data-testid={`${testIdPrefix}-seed-enabled`}
					type="checkbox"
					role="switch"
					aria-checked={seed != null}
					checked={seed != null}
					onChange={(e) => onChange(e.target.checked ? (seed ?? 0) : undefined)}
					className="config-switch config-switch-startup config-switch-sm"
				/>
			</div>
			{seed != null && (
				<LayerField
					label="Seed"
					testId={`${testIdPrefix}-seed`}
					value={seed}
					tooltip={tooltips.seed}
					min={0}
					step={1}
					onChange={(value) => onChange(Math.max(0, Math.round(value)))}
					onRandomize={() => onChange(randomSeed())}
				/>
			)}
		</>
	);
}

interface FertilitySectionProps extends StartupSectionProps {
	addFertilityLayer: () => void;
	updateFertilityLayerTarget: (index: number, target: FertilityLayerTarget) => void;
}

export function FertilitySection({
	startupPreset,
	updateStartupPreset,
	addFertilityLayer,
	updateFertilityLayerTarget,
}: FertilitySectionProps) {
	const defaults = useConfigDefaults();
	const fertilityEnabled = (getByPath(startupPreset, FERTILITY_TOGGLE.path) as boolean) ?? false;
	const annealingEnabled = (getByPath(startupPreset, ANNEALING_TOGGLE.path) as boolean) ?? false;
	const fertilityLayers = startupPreset.world.food.fertility.layers;

	const setLayers = (layers: FertilityLayer[]) => {
		updateStartupPreset("world.food.fertility.layers", layers);
	};

	const updateLayer = (index: number, updater: (layer: FertilityLayer) => FertilityLayer) => {
		const next = fertilityLayers.map((layer, currentIndex) =>
			currentIndex === index ? updater(layer) : layer,
		);
		setLayers(next);
	};

	const handleFertilityToggle = (_path: string, enabled: boolean) => {
		updateStartupPreset(FERTILITY_TOGGLE.path, enabled);
		if (enabled && fertilityLayers.length === 0) {
			addFertilityLayer();
			addFertilityLayer();
		}
	};

	const addLayer = () => {
		addFertilityLayer();
	};

	const removeLayer = (index: number) => {
		setLayers(fertilityLayers.filter((_, currentIndex) => currentIndex !== index));
	};

	return (
		<>
			<FieldGroup title="Fertility Layer">
				<ToggleRow
					field={FERTILITY_TOGGLE}
					id={`startup-${FERTILITY_TOGGLE.path.replaceAll(".", "-")}`}
					value={fertilityEnabled}
					disabled={false}
					onChange={handleFertilityToggle}
					testId={FERTILITY_TOGGLE.testId}
				/>
				{fertilityEnabled &&
					FERTILITY_FIELDS.map((field) => (
						<FieldRow
							key={`startup-${field.path}`}
							field={field}
							id={`startup-${field.path.replaceAll(".", "-")}`}
							value={getByPath(startupPreset, field.path) as number}
							disabled={false}
							onChange={updateStartupPreset}
							testId={field.testId}
						/>
					))}
				{fertilityEnabled && (
					<div className="mt-1 border border-slate-800 rounded bg-slate-900/30 p-2 flex flex-col gap-2">
						<div className="flex items-center justify-between">
							<p className="text-[11px] font-medium text-slate-300">Fertility Layers</p>
							<button
								type="button"
								data-testid="startup-fertility-add-layer"
								onClick={addLayer}
								className="px-2 py-0.5 text-[11px] text-slate-200 bg-slate-700 hover:bg-slate-600 rounded"
							>
								Add Layer
							</button>
						</div>
						{fertilityLayers.length === 0 && (
							<p className="text-[11px] text-slate-400">
								No explicit layers configured. Add one to override backend defaults.
							</p>
						)}
						{fertilityLayers.map((layer, index) => {
							const algorithm = layer.algorithm;
							const baseTestId = `startup-field-fertility-layer-${index}`;
							const setAlgorithm = (next: FertilityAlgorithm) =>
								updateLayer(index, (currentLayer) => ({ ...currentLayer, algorithm: next }));
							return (
								<div
									key={`fertility-layer-${index}`}
									className="border border-slate-800 rounded p-2 bg-slate-900/40"
								>
									<div className="flex items-center justify-between gap-2">
										<p className="text-[11px] uppercase tracking-wide text-slate-400">
											Layer {index + 1}
										</p>
										<button
											type="button"
											data-testid={`startup-fertility-remove-layer-${index}`}
											onClick={() => removeLayer(index)}
											className="px-2 py-0.5 text-[11px] text-rose-200 bg-rose-900/30 hover:bg-rose-900/50 rounded"
										>
											Remove
										</button>
									</div>

									<div className="mt-2 flex items-center justify-between gap-2">
										<label
											htmlFor={`${baseTestId}-target-input`}
											className="text-[11px] text-slate-400"
										>
											Target
										</label>
										<select
											id={`${baseTestId}-target-input`}
											data-testid={`${baseTestId}-target`}
											value={targetValue(layer.target)}
											onChange={(e) =>
												updateFertilityLayerTarget(index, parseTarget(e.target.value))
											}
											className="px-1.5 py-0.5 text-xs bg-slate-800 border border-slate-700 rounded text-slate-200"
										>
											<option value="all_foods">All Foods</option>
											{startupPreset.world.food.types.map((foodType, typeIndex) => (
												<option
													key={`${baseTestId}-target-${typeIndex}`}
													value={`single_type:${typeIndex}`}
												>
													{`Type ${typeIndex + 1}: ${foodType.name}`}
												</option>
											))}
										</select>
									</div>

									<div className="mt-2 flex items-center justify-between gap-2">
										<label
											htmlFor={`${baseTestId}-algorithm-input`}
											className="text-[11px] text-slate-400"
										>
											Algorithm
										</label>
										<select
											id={`${baseTestId}-algorithm-input`}
											data-testid={`${baseTestId}-algorithm`}
											value={algorithmType(algorithm)}
											onChange={(e) =>
												setAlgorithm(
													startingAlgorithm(
														e.target.value as FertilityAlgorithmType,
														defaults.fertility_layer,
													),
												)
											}
											className="px-1.5 py-0.5 text-xs bg-slate-800 border border-slate-700 rounded text-slate-200"
										>
											<option value="Uniform">Uniform</option>
											<option value="Fbm">FBM</option>
											<option value="PoissonBlobs">Poisson Blobs</option>
											<option value="Channels">Channels</option>
										</select>
									</div>

									<div className="mt-2 flex items-center justify-between gap-2">
										<label
											htmlFor={`${baseTestId}-blend-input`}
											className="flex items-center gap-1 text-[11px] text-slate-400"
										>
											Blend
											<Tooltip text={BLEND_TOOLTIP} />
										</label>
										<select
											id={`${baseTestId}-blend-input`}
											data-testid={`${baseTestId}-blend`}
											value={layer.blend ?? defaults.fertility_blend}
											onChange={(e) =>
												updateLayer(index, (currentLayer) =>
													withBlend(
														currentLayer,
														e.target.value as FertilityBlend,
														defaults.fertility_blend,
													),
												)
											}
											className="px-1.5 py-0.5 text-xs bg-slate-800 border border-slate-700 rounded text-slate-200"
										>
											<option value="WeightedAverage">Weighted Average</option>
											<option value="Max">Max</option>
										</select>
									</div>

									<LayerField
										label="Weight"
										testId={`${baseTestId}-weight`}
										value={layer.weight}
										min={0}
										max={5}
										step={0.05}
										onChange={(value) =>
											updateLayer(index, (currentLayer) => ({ ...currentLayer, weight: value }))
										}
									/>

									{"Uniform" in algorithm && (
										<LayerField
											label="Value"
											testId={`${baseTestId}-uniform-value`}
											value={algorithm.Uniform.value}
											tooltip={UNIFORM_TOOLTIPS.value}
											min={-1}
											max={1}
											step={0.05}
											onChange={(value) => setAlgorithm({ Uniform: { value } })}
										/>
									)}

									{"Fbm" in algorithm && (
										<>
											<FbmShapeFields
												shape={algorithm.Fbm}
												testIdPrefix={`${baseTestId}-fbm`}
												tooltips={FBM_TOOLTIPS}
												onChange={(Fbm) => setAlgorithm({ Fbm })}
											/>
											<SeedFields
												seed={algorithm.Fbm.seed}
												testIdPrefix={`${baseTestId}-fbm`}
												tooltips={FBM_TOOLTIPS}
												onChange={(seed) => setAlgorithm({ Fbm: withSeed(algorithm.Fbm, seed) })}
											/>
										</>
									)}

									{"Channels" in algorithm && (
										<>
											<LayerField
												label="Width"
												testId={`${baseTestId}-channels-width`}
												value={algorithm.Channels.width}
												tooltip={CHANNELS_TOOLTIPS.width}
												min={1}
												max={1000}
												step={0.5}
												onChange={(value) =>
													setAlgorithm({ Channels: { ...algorithm.Channels, width: value } })
												}
											/>
											<LayerField
												label="Value"
												testId={`${baseTestId}-channels-value`}
												value={algorithm.Channels.value}
												tooltip={CHANNELS_TOOLTIPS.value}
												min={-1}
												max={1}
												step={0.05}
												onChange={(value) =>
													setAlgorithm({ Channels: { ...algorithm.Channels, value } })
												}
											/>
											<FbmShapeFields
												shape={algorithm.Channels}
												testIdPrefix={`${baseTestId}-channels`}
												tooltips={{ ...FBM_TOOLTIPS, ...CHANNELS_TOOLTIPS }}
												onChange={(Channels) => setAlgorithm({ Channels })}
											/>
											<SeedFields
												seed={algorithm.Channels.seed}
												testIdPrefix={`${baseTestId}-channels`}
												tooltips={CHANNELS_TOOLTIPS}
												onChange={(seed) =>
													setAlgorithm({ Channels: withSeed(algorithm.Channels, seed) })
												}
											/>
										</>
									)}

									{"PoissonBlobs" in algorithm && (
										<>
											<LayerField
												label="Blob Count"
												testId={`${baseTestId}-poisson-blob-count`}
												value={algorithm.PoissonBlobs.blob_count}
												tooltip={POISSON_TOOLTIPS.blobCount}
												min={1}
												max={100000}
												step={1}
												onChange={(value) =>
													setAlgorithm({
														PoissonBlobs: {
															...algorithm.PoissonBlobs,
															blob_count: Math.max(1, Math.round(value)),
														},
													})
												}
											/>
											<LayerField
												label="Min Radius"
												testId={`${baseTestId}-poisson-min-radius`}
												value={algorithm.PoissonBlobs.min_radius}
												tooltip={POISSON_TOOLTIPS.minRadius}
												min={0.1}
												max={10000}
												step={0.1}
												onChange={(value) =>
													setAlgorithm({
														PoissonBlobs: { ...algorithm.PoissonBlobs, min_radius: value },
													})
												}
											/>
											<LayerField
												label="Max Radius"
												testId={`${baseTestId}-poisson-max-radius`}
												value={algorithm.PoissonBlobs.max_radius}
												tooltip={POISSON_TOOLTIPS.maxRadius}
												min={0.1}
												max={10000}
												step={0.1}
												onChange={(value) =>
													setAlgorithm({
														PoissonBlobs: { ...algorithm.PoissonBlobs, max_radius: value },
													})
												}
											/>
											<LayerField
												label="Falloff"
												testId={`${baseTestId}-poisson-falloff`}
												value={algorithm.PoissonBlobs.falloff}
												tooltip={POISSON_TOOLTIPS.falloff}
												min={0.01}
												max={10}
												step={0.01}
												onChange={(value) =>
													setAlgorithm({
														PoissonBlobs: { ...algorithm.PoissonBlobs, falloff: value },
													})
												}
											/>
											<SeedFields
												seed={algorithm.PoissonBlobs.seed}
												testIdPrefix={`${baseTestId}-poisson`}
												tooltips={POISSON_TOOLTIPS}
												onChange={(seed) =>
													setAlgorithm({ PoissonBlobs: withSeed(algorithm.PoissonBlobs, seed) })
												}
											/>
										</>
									)}
								</div>
							);
						})}
					</div>
				)}
			</FieldGroup>
			{fertilityEnabled && (
				<FieldGroup title="Warmup Annealing">
					<ToggleRow
						field={ANNEALING_TOGGLE}
						id={`startup-${ANNEALING_TOGGLE.path.replaceAll(".", "-")}`}
						value={annealingEnabled}
						disabled={false}
						onChange={updateStartupPreset}
						testId={ANNEALING_TOGGLE.testId}
					/>
					{annealingEnabled &&
						ANNEALING_FIELDS.map((field) => (
							<FieldRow
								key={`startup-${field.path}`}
								field={field}
								id={`startup-${field.path.replaceAll(".", "-")}`}
								value={getByPath(startupPreset, field.path) as number}
								disabled={false}
								onChange={updateStartupPreset}
								testId={field.testId}
							/>
						))}
				</FieldGroup>
			)}
		</>
	);
}
