.DEFAULT_GOAL := help

# Default to Aqua's standard global root so every local checkout and git
# worktree shares one toolchain. Overridable via the environment; CI sets
# AQUA_ROOT_DIR explicitly for hermetic, per-job installs.
XDG_DATA_HOME ?= $(HOME)/.local/share
AQUA_ROOT_DIR ?= $(XDG_DATA_HOME)/aquaproj-aqua
export AQUA_ROOT_DIR
# uv-managed tools (skill-scanner, pre-commit) share the same global root so a
# fresh worktree reuses one install. Overridable via the environment.
PETRI_TOOL_ROOT ?= $(XDG_DATA_HOME)/petri-tools
export PETRI_TOOL_ROOT
export AQUA_ENFORCE_CHECKSUM := true
export AQUA_ENFORCE_REQUIRE_CHECKSUM := true
export PATH := $(AQUA_ROOT_DIR)/bin:$(PATH)
# Trust the local aqua registry (cargo-mutants, jscpd) without a per-user allow step.
export AQUA_POLICY_CONFIG := $(CURDIR)/aqua-policy.yaml

.PHONY: help setup run build rust-check rust-format-check rust-viability rust-test-all rust-test-core-unit rust-test-creature-workflow rust-test-temporal-fixtures rust-test-priority-bid rust-test-terrain rust-test-baseline-worlds rust-test-reproducibility rust-test-vm-all-opcodes rust-test-slow rust-test-cli rust-test-server rust-test-lab rust-test-telemetry rust-test-doc rust-clippy rust-mutants rust-mutants-ci frontend-check frontend-lint frontend-test frontend-build roadmap-check roadmap-check-test architecture-check architecture-check-test implementer-gate-test compile-check-test dependency-policy-check-test workflow-policy-check-test tracked-size-check-test retro-digest retro-due retro-aggregate retro-digest-test clone-check clone-check-test policy-check quality-check dependency-audit skill-check check check-docs audit precommit project-precommit format clean bench lab telemetry-up telemetry-down telemetry-clean

help: ## Show the stable project command interface.
	@awk 'BEGIN {FS = ":.*## "} /^[a-zA-Z0-9_-]+:.*## / {printf "  %-18s %s\\n", $$1, $$2}' $(MAKEFILE_LIST)

setup: ## Install required tools, hooks, and frontend dependencies.
	@aqua install -l
	@jscpd --version >/dev/null # aqua builds the cargo-pinned jscpd on first use; do it here, not in a hook
	@scripts/bootstrap-check
	@scripts/install-skill-scanner
	@scripts/install-pre-commit
	@cd frontend && npm ci

run: ## Run the local Petri development stack.
	@scripts/dev.sh

build: ## Build Rust workspace and frontend.
	@cargo build --workspace
	@cd frontend && npm run build

rust-check: ## Check Rust formatting, viability, tests, and Clippy.
	@$(MAKE) rust-format-check
	@$(MAKE) rust-viability
	@$(MAKE) rust-test-all
	@$(MAKE) rust-clippy

rust-format-check: ## Check Rust formatting.
	@cargo fmt --all -- --check

rust-viability: ## Run the Rust viability merge gate.
	@cargo test -p v3-core --test viability

rust-test-all: rust-test-core-unit rust-test-creature-workflow rust-test-temporal-fixtures rust-test-priority-bid rust-test-terrain rust-test-baseline-worlds rust-test-reproducibility rust-test-vm-all-opcodes rust-test-cli rust-test-server rust-test-lab rust-test-telemetry rust-test-doc ## Run every Rust test subset except the separately ordered viability gate.

rust-test-core-unit: ## Run v3-core unit tests.
	@cargo test -p v3-core --lib
	@cargo test -p v3-core --features telemetry-seams --lib

rust-test-creature-workflow: ## Run v3-core creature workflow integration tests.
	@cargo test -p v3-core --test creature_workflow_e2e

rust-test-temporal-fixtures: ## Run v3-core temporal controller fixture tests (T11.F05).
	@cargo test -p v3-core --test temporal_fixtures

rust-test-priority-bid: ## Run v3-core priority-bid integration tests.
	@cargo test -p v3-core --test priority_bid_reachability

rust-test-terrain: ## Run v3-core startup terrain integration tests.
	@cargo test -p v3-core --test terrain

rust-test-baseline-worlds: ## Run v3-core saved baseline world and food-substrate tests.
	@cargo test -p v3-core --test baseline_worlds

rust-test-reproducibility: ## Run the v3-core seeded-run and sampled-trajectory reproducibility tests.
	@cargo test -p v3-core --test reproducibility --test applied_trajectory

rust-test-vm-all-opcodes: ## Run v3-core VM opcode integration tests.
	@cargo test -p v3-core --test vm_all_opcodes_e2e

rust-test-slow: ## Run the opt-in slow test tier (lab end-to-end runs); a spec's Verification Plan declares it.
	@cargo test -p v3-lab --test lab_run -- --ignored --exact same_seed_rows_are_byte_identical_across_threads_and_processes the_lab_command_records_one_measurement_after_its_run execute_returns_the_measurement_of_the_written_summary timing_counts_gate_and_campaign_creature_ticks an_arm_with_its_own_genome_file_labels_its_verdict_with_that_start a_v2_summary_renders_without_readings_and_a_v4_summary_renders_readings_and_the_ladder

rust-test-cli: ## Run v3-cli tests.
	@cargo test -p v3-cli

bench: ## Run gate/goal/goal-long/sweep. FEATURE labels the run; OUT overrides local raw output, SUMMARY_OUT overrides its summary; BENCH_ARGS supplies sweep parameters or --threads.
	@case "$(PROFILE)" in \
		gate|goal|goal-long) if [ -z "$(FEATURE)" ]; then echo "error: FEATURE is required for PROFILE=$(PROFILE)" >&2; exit 1; fi ;; \
		sweep) if [ -z "$(FEATURE)" ] && [ -z "$(OUT)" ]; then echo "error: FEATURE or OUT is required for PROFILE=sweep" >&2; exit 1; fi ;; \
		*) echo "error: set PROFILE=gate, goal, goal-long, or sweep" >&2; exit 1 ;; \
	esac; \
	set -- --profile "$(PROFILE)"; \
	if [ -n "$(FEATURE)" ]; then set -- "$$@" --feature "$(FEATURE)"; fi; \
	if [ -n "$(OUT)" ]; then set -- "$$@" --out "$(OUT)"; fi; \
	if [ -n "$(SUMMARY_OUT)" ]; then set -- "$$@" --summary-out "$(SUMMARY_OUT)"; fi; \
	scripts/bench-wait cargo run --release -p v3-cli -- bench "$$@" $(BENCH_ARGS)

rust-test-server: ## Run v3-server tests.
	@cargo test -p v3-server

rust-test-lab: ## Run v3-lab capability-lab tests (T22).
	@cargo test -p v3-lab

rust-test-telemetry: ## Run v3-telemetry run-identity and exporter-bound tests (T21).
	@cargo test -p v3-telemetry

LAB_ARGS ?= run --assay food-seeking --quick
lab: ## Run a capability-lab assay (T22). LAB_ARGS defaults to the quick food-seeking run.
	@cargo run --release -p v3-lab -- $(LAB_ARGS)

rust-test-doc: ## Run Rust documentation tests.
	@cargo test --workspace --doc

rust-clippy: ## Run Clippy with warnings denied.
	@cargo clippy --workspace --all-targets -- -D warnings

rust-mutants: ## Mutation-test the feature diff (full package tests; not part of check). Fresh by default; MUTANTS_ITERATE=1 reuses results for remediation only. Env: MUTANTS_BASE, MUTANTS_OUT, MUTANTS_JOBS, MUTANTS_TIMEOUT, BENCH_WAIT_TIMEOUT.
	@scripts/rust-mutants

rust-mutants-ci: ## Run the fresh mutation gate for the committed feature branch on GitHub Actions (pushes the branch, waits, downloads the merged result). Env: MUTANTS_BASE, MUTANTS_OUT.
	@scripts/rust-mutants-ci

frontend-check: ## Lint, test, and build the frontend.
	@$(MAKE) frontend-lint frontend-test frontend-build

frontend-lint: ## Lint the frontend.
	@cd frontend && npm run lint

frontend-test: ## Run frontend unit tests.
	@cd frontend && npm run test

frontend-build: ## Build the frontend.
	@cd frontend && npm run build

roadmap-check: ## Validate the live roadmap contract (set ROADMAP_ROOT for a fixture root).
	@if [ -n "$(ROADMAP_ROOT)" ]; then scripts/roadmap-check.mjs --root "$(ROADMAP_ROOT)"; else scripts/roadmap-check.mjs; fi

roadmap-check-test: ## Run the roadmap checker regression suite through Aqua's Node runtime.
	@$(AQUA_ROOT_DIR)/bin/node --test scripts/roadmap-check.test.mjs

architecture-check: ## Check v3-core imports against docs/architecture.md and its listed debts.
	@scripts/architecture-check.mjs

architecture-check-test: ## Run the architecture checker regression suite through Aqua's Node runtime.
	@$(AQUA_ROOT_DIR)/bin/node --test scripts/architecture-check.test.mjs

implementer-gate-test: ## Run the roadmap-implementer SubagentStop gate regression suite.
	@$(AQUA_ROOT_DIR)/bin/node --test scripts/implementer-gate.test.mjs

compile-check-test: ## Run the roadmap-implementer compile-feedback hook regression suite.
	@$(AQUA_ROOT_DIR)/bin/node --test scripts/implementer-compile-check.test.mjs

dependency-policy-check-test: ## Run dependency-policy regression tests.
	@scripts/dependency-policy-check-test

workflow-policy-check-test: ## Run workflow-policy regression tests.
	@scripts/workflow-policy-check-test

tracked-size-check-test: ## Run tracked-file size limit regression tests.
	@scripts/tracked-size-check-test

retro-digest: ## Digest one feature's Claude and Codex transcripts for the process retro (FEATURE=TNN.FNN).
	@[ -n "$(FEATURE)" ] || { echo 'retro-digest: set FEATURE=TNN.FNN' >&2; exit 2; }
	@$(AQUA_ROOT_DIR)/bin/node scripts/retro-digest.mjs digest "$(FEATURE)"

retro-due: ## Report whether a process retro is due (features closed since the last retro record).
	@$(AQUA_ROOT_DIR)/bin/node scripts/retro-digest.mjs due

retro-aggregate: ## Merge the digests of the features no retro record covers into one report.
	@$(AQUA_ROOT_DIR)/bin/node scripts/retro-digest.mjs aggregate

retro-digest-test: ## Run the retro digest regression suite.
	@$(AQUA_ROOT_DIR)/bin/node --test scripts/retro-digest.test.mjs

clone-check: ## Fail on a copy-paste clone in Rust source that scripts/clone-baseline.json does not list.
	@scripts/clone-check

clone-check-test: ## Run the clone-check regression suite.
	@scripts/clone-check-test

policy-check: ## Validate roadmap, repository, provenance, and retirement policy.
	@$(MAKE) roadmap-check roadmap-check-test architecture-check architecture-check-test implementer-gate-test compile-check-test dependency-policy-check-test workflow-policy-check-test tracked-size-check-test retro-digest-test
	@scripts/policy-check

quality-check: ## Check whitespace, shell syntax, ShellCheck, and actionlint.
	@scripts/quality-check
	@$(AQUA_ROOT_DIR)/bin/node --test scripts/benchmark-artifacts.test.mjs scripts/historical-benchmarks.test.mjs scripts/telemetry-stats.test.mjs
	@scripts/bench-wait-test
	@sh scripts/codex-review-test
	@sh scripts/rust-mutants-test
	@sh scripts/rust-mutants-merge-test
	@sh scripts/rust-mutants-ci-test
	@sh scripts/dev-sh-test
	@sh scripts/skill-check-test
	@sh scripts/telemetry-cleanup-test
	@sh scripts/telemetry-stack-test
	@sh scripts/telemetry-window-store-test

dependency-audit: ## Scan Cargo and npm dependency locks with OSV.
	@scripts/dependency-audit

skill-check: ## Fail on high-severity curated-skill findings (cached per skill-tree digest).
	@scripts/skill-check

check: ## Run all project completion checks.
	@$(MAKE) policy-check quality-check clone-check clone-check-test rust-check frontend-check dependency-audit skill-check

check-docs: ## Run the checks a documentation-only change can affect.
	@$(MAKE) policy-check quality-check

audit: ## Scan full Git history with Gitleaks.
	@scripts/secret-scan history

precommit: ## Run staged roadmap, policy, quality, dependency, skill, and secret checks.
	@$(PETRI_TOOL_ROOT)/bin/pre-commit run

project-precommit: ## Run the project-validation pre-commit entry point.
	@scripts/project-precommit

# The main checkout's compose file, so the stack never binds a linked worktree's
# paths (removing that worktree would break it; see scripts/telemetry-stack.sh).
TELEMETRY_COMPOSE = docker compose -f $(dir $(shell git rev-parse --path-format=absolute --git-common-dir))telemetry/compose.yaml
telemetry-up: ## Start the local telemetry stack (Grafana on 127.0.0.1:3300, OTLP on 4317/4318) and print each store's disk use.
	@volume=petri-telemetry; \
		docker volume inspect "$$volume" >/dev/null 2>&1 || docker volume create "$$volume" >/dev/null
	@$(TELEMETRY_COMPOSE) up -d
	@waited=0; until $(TELEMETRY_COMPOSE) exec -T lgtm du -s /data/prometheus /data/tempo /data/loki 2>/dev/null; do \
		waited=$$((waited + 1)); \
		if [ "$$waited" -ge 60 ]; then echo 'telemetry-up: stores not ready after 60 s' >&2; exit 1; fi; \
		sleep 1; \
	done

telemetry-down: ## Stop the local telemetry stack; its data volume stays.
	@$(TELEMETRY_COMPOSE) down

telemetry-clean: ## Preview retiring telemetry before CUTOFF=YYYY-MM-DD (00:00 UTC) or RFC3339; PROCEED=1 deletes.
	@if [ -z "$(CUTOFF)" ]; then echo 'error: set CUTOFF=YYYY-MM-DD or RFC3339' >&2; exit 2; fi
	@scripts/telemetry-cleanup "$(CUTOFF)" $(if $(and $(filter 1,$(PROCEED)),$(filter 1,$(words $(PROCEED)))),--proceed)

format: ## Apply safe Rust and frontend formatting.
	@cargo fmt --all
	@cd frontend && npm run lint:fix

clean: ## Remove generated Rust and frontend output only.
	@rm -rf target frontend/dist frontend/coverage
