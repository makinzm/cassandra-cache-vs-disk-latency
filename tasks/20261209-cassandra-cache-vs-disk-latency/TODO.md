# TODO: Cassandra memory-resident vs disk-bound latency benchmark

Repo: https://github.com/makinzm/cassandra-cache-vs-disk-latency
Branch: `feat/cassandra-memory-vs-disk-benchmark`
Plan file (approved): `/Users/hope/.claude/plans/merry-toasting-hamming-of-4f6450ce-c03c-4321-b816-da8b589012d9.md`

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
- [ ] Write `docs/DOD.md`.
- [ ] Write `docs/adr/0001-memory-vs-disk-scenario-construction.md`.
- [ ] Write `workloads/latency.rn` (latte workload: schema/load/run, `rows`/`blob_size`
      params).
- [ ] Write `docker/latte.Dockerfile` and `docker-compose.yml`.
- [ ] Delegate `report-gen` crate (TDD) to the `developer` subagent.
- [ ] Review `report-gen` diff.
- [ ] Write `scripts/run_benchmark.sh`.
- [ ] Actually run both scenarios locally; capture real latte JSON under `reports/raw/`.
- [ ] Generate `reports/latency-report.md` with `report-gen` from the real JSON.
- [ ] Write final `README.md`.
- [ ] `cargo test` / `cargo clippy --tests -- -D warnings` / `cargo fmt --check` clean.
- [ ] `da-reviewer` subagent review loop (max 3 rounds).
- [ ] Run all `dod-*` review agents against the written `.md` artifacts.
- [ ] `.github/workflows/ci.yml` (cargo test/clippy/fmt + `docker compose config`).
- [ ] Push branch, open PR to `main`, watch CI green.
- [ ] Report back to the user.
