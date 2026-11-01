import { useCallback, useState } from "react";
import { ApiRequestError, type DeepPartial, api } from "../api/rest.ts";
import { useConfigStore } from "../stores/config.ts";
import { loadMissingConfigSources } from "../stores/configDefaults.ts";
import { usePanelLayout } from "../stores/layout.tsx";
import { useSimulationStore } from "../stores/simulation.ts";
import { buildStartupRequest, useStartupConfigStore } from "../stores/startupConfig.ts";
import { useStatsHistoryStore } from "../stores/stats.ts";
import { useViewportStore } from "../stores/viewport.ts";
import { describeApiFailure } from "../types/errors.ts";
import type { SimulationConfig } from "../types/generated/SimulationConfig.ts";
import type { SimulationStatus } from "../types/generated/SimulationStatus.ts";
import { RUNTIME_PATCH_FIELDS } from "./config-panel/runtime/RuntimeConfigPanel.tsx";
import { buildPatch, getByPath, mergePatch } from "./config-panel/shared/pathUtils.ts";

function formatTps(tps: number): string {
	if (tps === 0) return "0";
	if (tps < 10) return tps.toFixed(1);
	return Math.round(tps).toLocaleString();
}

function ConnectionDot({ status }: { status: string }) {
	const color =
		status === "connected"
			? "bg-emerald-500"
			: status === "connecting"
				? "bg-amber-500"
				: "bg-red-500";

	return (
		<span
			data-testid="connection-status"
			className="flex items-center gap-1.5 text-xs text-slate-400"
		>
			<span className={`inline-block w-2 h-2 rounded-full ${color}`} />
			{status}
		</span>
	);
}

function SimButton({
	label,
	disabled,
	active,
	onClick,
	pulse,
	testId,
}: {
	label: string;
	disabled: boolean;
	active?: boolean;
	onClick: () => void;
	pulse?: boolean;
	testId?: string;
}) {
	return (
		<button
			type="button"
			data-testid={testId}
			disabled={disabled}
			onClick={onClick}
			className={`
				px-3 py-1 text-sm font-medium rounded transition-colors
				${
					disabled
						? "bg-slate-800 text-slate-500 opacity-50 cursor-not-allowed"
						: active
							? "bg-emerald-600 text-white hover:bg-emerald-500"
							: "bg-slate-700 text-slate-200 hover:bg-slate-600"
				}
			`}
		>
			{pulse ? (
				<span className="flex items-center gap-1.5">
					<span className="inline-block w-1.5 h-1.5 rounded-full bg-emerald-400 animate-pulse motion-reduce:animate-none" />
					{label}
				</span>
			) : (
				label
			)}
		</button>
	);
}

function buttonEnabled(state: SimulationStatus) {
	return {
		start: state === "idle" || state === "paused",
		restart: true,
		pause: state === "running",
		step: state === "paused",
	};
}

/** Renders a failed restart, including any per-field reasons, as one line. */
function describeRestartFailure(e: unknown): string {
	if (e instanceof ApiRequestError) return describeApiFailure(e.message, e.fieldErrors);
	return e instanceof Error ? e.message : "Restart failed";
}

export function ControlBar() {
	const simState = useSimulationStore((s) => s.simState);
	const tick = useSimulationStore((s) => s.tick);
	const population = useSimulationStore((s) => s.status?.population ?? 0);
	const ticksPerSecond = useSimulationStore((s) => s.ticksPerSecond);
	const connectionStatus = useSimulationStore((s) => s.connectionStatus);
	const { configOpen, statsOpen, toggleConfig, toggleStats } = usePanelLayout();
	const showFertilityOverlay = useViewportStore((s) => s.showFertilityOverlay);
	const toggleFertilityOverlay = useViewportStore((s) => s.toggleFertilityOverlay);
	const [restarting, setRestarting] = useState(false);
	const [restartError, setRestartError] = useState<string | null>(null);

	const enabled = buttonEnabled(simState);
	// Restart sends the startup preset, so it waits for one.
	const hasPreset = useStartupConfigStore((s) => s.preset !== null);

	const handleStart = useCallback(async () => {
		try {
			const res = await api.start();
			useSimulationStore.getState().setSimState(res.state);
			useSimulationStore.getState().setTick(res.tick);
		} catch (e) {
			console.error("Start failed:", e);
		}
	}, []);

	const handlePause = useCallback(async () => {
		try {
			const res = await api.pause();
			useSimulationStore.getState().setSimState(res.state);
			useSimulationStore.getState().setTick(res.tick);
		} catch (e) {
			console.error("Pause failed:", e);
		}
	}, []);

	const handleStep = useCallback(async () => {
		try {
			const res = await api.step({ steps: 1 });
			useSimulationStore.getState().setSimState(res.state);
			useSimulationStore.getState().setTick(res.tick);
		} catch (e) {
			console.error("Step failed:", e);
		}
	}, []);

	const handleRestart = useCallback(async () => {
		if (
			(simState === "running" || simState === "paused") &&
			!window.confirm("Restart the simulation with the current startup settings?")
		) {
			return;
		}

		setRestarting(true);
		setRestartError(null);
		try {
			// Capture current runtime config before startup resets it
			const prevConfig = useConfigStore.getState().serverConfig;

			const startup = useStartupConfigStore.getState().preset;
			if (!startup) return;
			const res = await api.startup(buildStartupRequest(startup));

			useSimulationStore.getState().setSimState(res.state);
			useSimulationStore.getState().setTick(res.tick);
			useStatsHistoryStore.getState().reset();

			// Re-apply current runtime config values so they survive restart. A
			// rejection here loses those values, so it is surfaced rather than
			// logged, and the config store is still refreshed from the server so
			// the panel shows what actually applied.
			if (prevConfig) {
				const patch: Record<string, unknown> = {};
				for (const field of RUNTIME_PATCH_FIELDS) {
					mergePatch(
						patch,
						buildPatch(field.path, getByPath(prevConfig, field.path) as number | boolean | string),
					);
				}
				try {
					await api.patchConfig(patch as DeepPartial<SimulationConfig>);
				} catch (e) {
					setRestartError(describeRestartFailure(e));
				}
			}

			const configRes = await api.getConfig();
			useConfigStore.getState().commitServerConfig(configRes.config, configRes.state);
			void loadMissingConfigSources();
		} catch (e) {
			setRestartError(describeRestartFailure(e));
		} finally {
			setRestarting(false);
		}
	}, [simState]);

	return (
		<header className="flex items-center gap-3 px-4 h-12 bg-petri-panel border-b border-petri-border">
			{/* Brand */}
			<h1 className="font-semibold text-slate-200 tracking-tight text-sm mr-2">PETRI</h1>

			{/* Divider */}
			<div className="w-px h-6 bg-petri-border" />

			{/* Lifecycle buttons */}
			<fieldset
				aria-busy={restarting}
				className="flex min-w-0 m-0 p-0 border-0 items-center gap-1.5"
			>
				<legend className="sr-only">Simulation lifecycle controls</legend>
				<SimButton
					label="Start"
					testId="control-start"
					disabled={restarting || !enabled.start}
					active={simState === "running"}
					pulse={simState === "running"}
					onClick={handleStart}
				/>
				<SimButton
					label={restarting ? "Restarting..." : "Restart"}
					testId="control-restart"
					disabled={!enabled.restart || !hasPreset || restarting}
					onClick={handleRestart}
				/>
				<SimButton
					label="Pause"
					testId="control-pause"
					disabled={restarting || !enabled.pause}
					onClick={handlePause}
				/>
				<SimButton
					label="Step"
					testId="control-step"
					disabled={restarting || !enabled.step}
					onClick={handleStep}
				/>
			</fieldset>
			<output aria-live="polite" aria-atomic="true" className="sr-only">
				{restarting ? "Restarting simulation" : ""}
			</output>
			{restartError && (
				<p
					data-testid="control-restart-error"
					className="min-w-0 truncate text-xs text-red-400"
					title={restartError}
				>
					{restartError}
				</p>
			)}

			{/* Divider */}
			<div className="w-px h-6 bg-petri-border" />

			{/* Tick counter */}
			<span data-testid="tick-value" className="font-mono text-sm text-slate-300 tabular-nums">
				Tick: {tick.toLocaleString()}
			</span>

			{/* Population */}
			<span className="font-mono text-xs text-slate-400 tabular-nums">
				Pop: {population.toLocaleString()}
			</span>

			{/* TPS */}
			<span data-testid="tps-value" className="font-mono text-xs text-slate-300 tabular-nums">
				TPS: {formatTps(ticksPerSecond)}
			</span>

			{/* Spacer */}
			<div className="flex-1" />

			{/* Connection indicator */}
			<ConnectionDot status={connectionStatus} />

			{/* Panel toggles */}
			<button
				type="button"
				data-testid="toggle-fertility"
				onClick={toggleFertilityOverlay}
				aria-pressed={showFertilityOverlay}
				aria-label={
					showFertilityOverlay
						? "Hide primary food fertility overlay"
						: "Show primary food fertility overlay"
				}
				className={`px-2 py-1 text-xs rounded transition-colors ${
					showFertilityOverlay
						? "bg-emerald-700 text-white hover:bg-emerald-600"
						: "text-slate-400 hover:text-slate-200 bg-slate-800"
				}`}
			>
				Primary Fertility
			</button>
			<button
				type="button"
				data-testid="toggle-config"
				onClick={toggleConfig}
				aria-pressed={configOpen}
				className={`px-2 py-1 text-xs rounded transition-colors ${
					configOpen
						? "bg-slate-600 text-slate-100 ring-1 ring-inset ring-slate-300 hover:bg-slate-500"
						: "text-slate-400 hover:text-slate-200 bg-slate-800"
				}`}
			>
				Config
			</button>
			<button
				type="button"
				data-testid="toggle-stats"
				onClick={toggleStats}
				aria-pressed={statsOpen}
				className={`px-2 py-1 text-xs rounded transition-colors ${
					statsOpen
						? "bg-slate-600 text-slate-100 ring-1 ring-inset ring-slate-300 hover:bg-slate-500"
						: "text-slate-400 hover:text-slate-200 bg-slate-800"
				}`}
			>
				Stats
			</button>
		</header>
	);
}
