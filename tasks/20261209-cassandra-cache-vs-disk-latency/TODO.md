# TODO: Cassandra memory-resident vs disk-bound latency benchmark

Repo: https://github.com/makinzm/cassandra-cache-vs-disk-latency
Branch: `feat/cassandra-memory-vs-disk-benchmark`
Plan file (approved): local Claude Code plan file for this session (not part of this repo).

## Requirements

- Compare Apache Cassandra read latency between a "memory-resident" dataset and a
  "disk-bound" dataset, where the only variable that changes between the two scenarios is
  the total amount of loaded data, against a fixed, small container memory budget.
- Local-only, via Docker Compose.
- Load generator: `latte` (latte-cli v0.29.0, Rust, https://github.com/pkolaczk/latte),
  containerized via a Dockerfile under `docker/`.
- Custom Rust deliverable: `report-gen` crate that parses latte's JSON output and renders
  a Markdown + HTML comparison report. Built test-first (TDD).
- `docs/DOD.md` (project-specific Definition of Done) must exist before the report is
  generated.
- `docs/adr/0001-memory-vs-disk-scenario-construction.md` documents the design decision for
  how the two scenarios are constructed.
- Report must satisfy every item in `docs/DOD.md`.

## Steps

- [x] git init, initial scaffold commit, GitHub repo created (public), `main` pushed as
      default branch, feature branch created and pushed.
- [x] Write `docs/DOD.md`.
- [x] Write `docs/adr/0001-memory-vs-disk-scenario-construction.md`.
- [x] Write `workloads/latency.rn` (latte workload: schema/load/run, `rows`/`blob_size`
      params).
- [x] Write `docker/latte.Dockerfile` and `docker-compose.yml`.
- [x] Delegate `report-gen` crate (TDD) to the `developer` subagent.
- [x] Review `report-gen` diff.
- [x] Write `scripts/run_benchmark.sh`.
- [x] Actually run both scenarios locally; capture real latte JSON under `reports/raw/`.
- [x] Generate `reports/latency-report.md` with `report-gen` from the real JSON.
- [x] Write final `README.md`.
- [x] `cargo test` / `cargo clippy --all-targets -- -D warnings` / `cargo fmt --check` clean.
- [x] `da-reviewer` subagent review loop (round 1: 3 high findings, fixes in progress).
- [x] Run all `dod-*` review agents against the written `.md` artifacts.
- [x] `.github/workflows/ci.yml` (cargo test/clippy/fmt + `docker compose config`).
- [ ] Apply DA round-1 fixes (blob_size held constant, report-gen concurrency/heap
      reporting, reproduction command, percentile matching by name, mem-limit=0
      validation); re-run both scenarios; DA round 2.
- [ ] Push branch, open PR to `main`, watch CI green.
- [ ] Report back to the user.
