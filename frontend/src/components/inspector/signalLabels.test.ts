import { describe, expect, it } from "vitest";
import type { OutputSinkKind } from "../../types/generated/OutputSinkKind.ts";
import type { VmInstruction } from "../../types/generated/VmInstruction.ts";
import { describeOutputSink } from "./graphNodeFormatters.ts";
import { describeInputRef } from "./inputRefUtils.ts";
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

	it("labels the WriteSignal opcode on the channel the server resolves", () => {
		// The server's `VmBrain.signal_channels` resolves operand 11 to 3; the
		// formatter renders that value and never wraps the operand itself.
		const readable = formatReadableInstruction(SIGNAL_WRITE, [], [], 0, 3);
		expect(readable.label).toBe("signal");
		expect(readable.operands).toBe("signal[3] ← r2");
		expect(readable.description).toMatch(/next tick/);
		expect(formatReadableInstruction(SIGNAL_WRITE, [], [], 0, 5).operands).toBe("signal[5] ← r2");
	});

	it("labels an OwnSignals read by its channel (T27.F04)", () => {
		const ref = { family: "static", key: "OwnSignals" } as const;
		expect(describeInputRef(ref, 0).label).toBe("OwnSignal[0]");
		const described = describeInputRef(ref, 5);
		expect(described.label).toBe("OwnSignal[5]");
		expect(described.description).toMatch(/signal channel 5/);
	});
});
