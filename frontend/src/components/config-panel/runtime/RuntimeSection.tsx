import type { FieldDef } from "../shared/types.ts";

export const RUNTIME_FIELDS: FieldDef[] = [
	{
		path: "runtime.max_mesh_hops",
		label: "Max Mesh Hops",
		min: 1,
		max: 1024,
		step: 1,
		tooltip:
			"Most mesh nodes one pass may run, repeats included; reaching it ends the pass and keeps the actions already committed",
	},
	{
		path: "runtime.max_vm_steps",
		label: "Max VM Steps",
		min: 1,
		max: 1000000,
		step: 1,
		sliderMax: 20000,
		tooltip: "Most instructions one VM node may execute each time it runs",
	},
	{
		path: "runtime.graph_node_base_cost",
		label: "Node Base Cost",
		min: 0,
		max: 100,
		step: 0.000001,
		slider: false,
		tooltip: "Energy charged for each graph node evaluated",
	},
	{
		path: "runtime.vm.opcode_cost_multiplier",
		label: "VM Instruction Cost ×",
		min: 0,
		max: 10,
		step: 0.0000001,
		slider: false,
		tooltip: "Multiplier on every VM instruction's energy cost",
	},
	{
		path: "runtime.vm.step_ramp_allowance",
		label: "Step Ramp Allowance",
		min: 0,
		max: 10000,
		step: 1,
		tooltip: "Instructions one VM node may run each time before Step Ramp Cost starts charging",
	},
	{
		path: "runtime.vm.step_ramp_cost",
		label: "Step Ramp Cost",
		min: 0,
		max: 1,
		step: 0.000001,
		slider: false,
		tooltip:
			"Ramp slope: the k-th instruction past the allowance costs k × this, so long loops get expensive fast. Resets each time the node runs",
	},
	{
		path: "runtime.hop_ramp_allowance",
		label: "Hop Ramp Allowance",
		min: 0,
		max: 100000,
		step: 1,
		sliderMax: 1024,
		testId: "config-field-runtime-hop-ramp-allowance",
		tooltip:
			"Mesh node runs per tick before Hop Ramp Cost starts charging; 0 charges from the first",
	},
	{
		path: "runtime.hop_ramp_cost",
		label: "Hop Ramp Cost",
		min: 0,
		max: 1,
		step: 0.00001,
		slider: false,
		testId: "config-field-runtime-hop-ramp-cost",
		tooltip:
			"Ramp slope: the k-th node run past the allowance costs k × this. Resets each tick; 0 turns the ramp off",
	},
	{
		path: "runtime.max_actions_per_turn",
		label: "Max Actions per Tick",
		min: 1,
		max: 20,
		step: 1,
		tooltip: "Most actions a creature may commit in one tick; reaching it ends the tick",
	},
	{
		path: "runtime.perception.vision_radius",
		label: "Vision Radius",
		min: 1,
		max: 8,
		step: 1,
		tooltip:
			"How far a creature sees, in cells, for the area and nearby-creature sensors (view is a square 2r+1 wide)",
	},
];
