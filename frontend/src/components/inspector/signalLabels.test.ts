import { describe, expect, it } from "vitest";
import type { OutputSinkKind } from "../../types/generated/OutputSinkKind.ts";
import type { VmInstruction } from "../../types/generated/VmInstruction.ts";
import { describeOutputSink } from "./graphNodeFormatters.ts";
import { formatReadableInstruction } from "./vmInstructionFormat.ts";

// Fixtures in the serialized shape the Rust genome emits (T27.F02).
const SIGNAL_SINK = JSON.parse('{"WriteSignal":3}') as OutputSinkKind;
const SIGNAL_WRITE = JSON.parse('{"WriteSignal":{"channel":11,"src":2}}') as VmInstruction;

describe("held-signal labels", () => {
	it("labels a signal sink by its channel", () => {
		const described = describeOutputSink(SIGNAL_SINK);
		expect(described.label).toBe("Signal[3]");
		expect(described.description).toMatch(/NearestK\.signal3/);
	});

	it("labels the WriteSignal opcode on its wrapped channel", () => {
		const readable = formatReadableInstruction(SIGNAL_WRITE, [], [], 0);
		expect(readable.label).toBe("signal");
		expect(readable.operands).toBe("signal[3] ← r2");
		expect(readable.description).toMatch(/next tick/);
	});
});
