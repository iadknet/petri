import type { ApplyResponse } from "../types/generated/ApplyResponse.ts";
import type { ConfigResponse } from "../types/generated/ConfigResponse.ts";
import type { CreatureDetailResponse } from "../types/generated/CreatureDetailResponse.ts";
import type { DefaultsResponse } from "../types/generated/DefaultsResponse.ts";
import type { ErrorEnvelope } from "../types/generated/ErrorEnvelope.ts";
import type { FieldError } from "../types/generated/FieldError.ts";
import type { LifecycleResponse } from "../types/generated/LifecycleResponse.ts";
import type { PaintRequest } from "../types/generated/PaintRequest.ts";
import type { PaintResponse } from "../types/generated/PaintResponse.ts";
import type { PatternRequest } from "../types/generated/PatternRequest.ts";
import type { PreviewResponse } from "../types/generated/PreviewResponse.ts";
import type { SampleResponse } from "../types/generated/SampleResponse.ts";
import type { SimulationConfig } from "../types/generated/SimulationConfig.ts";
import type { SnapshotResponse } from "../types/generated/SnapshotResponse.ts";
import type { StartSampleResponse } from "../types/generated/StartSampleResponse.ts";
import type { StartupResponse } from "../types/generated/StartupResponse.ts";
import type { StatusResponse } from "../types/generated/StatusResponse.ts";
import type { StepRequest } from "../types/generated/StepRequest.ts";
import type { StepResponse } from "../types/generated/StepResponse.ts";
import type { ZoomTier } from "../types/generated/ZoomTier.ts";
import type { StartupRequest } from "../types/http.ts";

const BASE_URL = import.meta.env.VITE_API_URL ?? "";

class ApiClient {
	private baseUrl: string;

	constructor(baseUrl: string = BASE_URL) {
		this.baseUrl = baseUrl;
	}

	private async response(path: string, options?: RequestInit): Promise<Response> {
		const res = await fetch(`${this.baseUrl}${path}`, {
			headers: { "Content-Type": "application/json" },
			...options,
		});
		if (!res.ok) {
			const body = (await res.json()) as ErrorEnvelope;
			throw new ApiRequestError(res.status, body);
		}
		return res;
	}

	private async request<T>(path: string, options?: RequestInit): Promise<T> {
		return (await this.response(path, options)).json() as Promise<T>;
	}

	async getRecipe(): Promise<string> {
		return (await this.response("/v3/simulation/config?format=recipe")).text();
	}

	async loadRecipe(text: string, seed: number): Promise<StartupResponse> {
		const parsed: unknown = JSON.parse(text);
		if (parsed === null || typeof parsed !== "object" || Array.isArray(parsed)) {
			throw new Error("Recipe must be a JSON object.");
		}
		if (Object.hasOwn(parsed, "seed")) {
			throw new Error("Recipe must not contain a run seed. Use the Run Seed field.");
		}
		if (!Number.isSafeInteger(seed) || seed < 0) {
			throw new Error("Run seed must be a nonnegative safe integer.");
		}
		// Validate with JSON.parse, but transfer original bytes: Number would round u64 seeds.
		const object = text.trim();
		const body = `${object.slice(0, -1)}${Object.keys(parsed).length ? "," : ""}"seed":${seed}}`;
		return this.request("/v3/simulation/startup", { method: "POST", body });
	}

	async startup(req: StartupRequest): Promise<StartupResponse> {
		return this.request("/v3/simulation/startup", {
			method: "POST",
			body: JSON.stringify(req),
		});
	}

	async start(): Promise<LifecycleResponse> {
		return this.request("/v3/simulation/start", { method: "POST" });
	}

	async pause(): Promise<LifecycleResponse> {
		return this.request("/v3/simulation/pause", { method: "POST" });
	}

	async step(req?: StepRequest): Promise<StepResponse> {
		return this.request("/v3/simulation/step", {
			method: "POST",
			body: req ? JSON.stringify(req) : undefined,
		});
	}

	async getStatus(): Promise<StatusResponse> {
		return this.request("/v3/simulation/status");
	}

	async getSnapshot(query?: {
		x?: number;
		y?: number;
		width?: number;
		height?: number;
		canvas_width?: number;
		canvas_height?: number;
		zoom_tier?: ZoomTier;
	}): Promise<SnapshotResponse> {
		const params = new URLSearchParams();
		if (query) {
			for (const [key, value] of Object.entries(query)) {
				if (value === undefined) continue;
				params.set(key, String(value));
			}
		}
		const suffix = params.size > 0 ? `?${params.toString()}` : "";
		return this.request(`/v3/simulation/snapshot${suffix}`);
	}

	async getConfig(): Promise<ConfigResponse> {
		return this.request("/v3/simulation/config");
	}

	/** The defaults the config panel resets to and the founder counts it names. */
	async getDefaults(): Promise<DefaultsResponse> {
		return this.request("/v3/simulation/defaults");
	}

	async patchConfig(patch: DeepPartial<SimulationConfig>): Promise<ConfigResponse> {
		return this.request("/v3/simulation/config", {
			method: "PATCH",
			body: JSON.stringify(patch),
		});
	}

	async getCreature(
		id: number,
		signal?: AbortSignal,
		query?: { since_tick?: number; exclude?: string },
	): Promise<CreatureDetailResponse> {
		const params = new URLSearchParams();
		if (query?.since_tick !== undefined) {
			params.set("since_tick", String(query.since_tick));
		}
		if (query?.exclude) {
			params.set("exclude", query.exclude);
		}
		const suffix = params.size > 0 ? `?${params.toString()}` : "";
		return this.request(`/v3/simulation/creature/${id}${suffix}`, { signal });
	}

	async paint(req: PaintRequest): Promise<PaintResponse> {
		return this.request("/v3/simulation/paint", {
			method: "POST",
			body: JSON.stringify(req),
		});
	}

	async patternPreview(req: PatternRequest, signal?: AbortSignal): Promise<PreviewResponse> {
		return this.request("/v3/simulation/pattern/preview", {
			method: "POST",
			body: JSON.stringify(req),
			signal,
		});
	}

	async patternApply(req: PatternRequest): Promise<ApplyResponse> {
		return this.request("/v3/simulation/pattern/apply", {
			method: "POST",
			body: JSON.stringify(req),
		});
	}

	async startSample(id: number, ticks = 10, signal?: AbortSignal): Promise<StartSampleResponse> {
		return this.request(`/v3/simulation/creature/${id}/sample`, {
			method: "POST",
			body: JSON.stringify({ ticks }),
			signal,
		});
	}

	async getSample(id: number, signal?: AbortSignal): Promise<SampleResponse> {
		return this.request(`/v3/simulation/creature/${id}/sample`, { signal });
	}
}

/**
 * Builds a non-empty message for a failed request. An empty message renders as
 * no message at all, which is how config rejections used to go unnoticed.
 */
function errorMessage(status: number, body: ErrorEnvelope): string {
	const message = body?.error?.message;
	if (message) return message;
	const code = body?.error?.code;
	return code ? `${code} (HTTP ${status})` : `Request failed (HTTP ${status})`;
}

export class ApiRequestError extends Error {
	status: number;
	body: ErrorEnvelope;
	/** Per-field reasons from `error.details.field_errors`; empty when absent. */
	fieldErrors: FieldError[];

	constructor(status: number, body: ErrorEnvelope) {
		super(errorMessage(status, body));
		this.name = "ApiRequestError";
		this.status = status;
		this.body = body;
		this.fieldErrors = body?.error?.details?.field_errors ?? [];
	}
}

/** Deep partial utility for nested config patches */
export type DeepPartial<T> = {
	[P in keyof T]?: T[P] extends object ? DeepPartial<T[P]> : T[P];
};

export const api = new ApiClient();
