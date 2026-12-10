# cassandra-cache-vs-disk-latency

A local benchmark that measures Apache Cassandra read latency under two conditions that
differ in exactly one way: the total size of the loaded dataset relative to a fixed,
identical container memory budget.

- **resident**: the dataset is small enough to sit comfortably within the container's
  memory budget.
- **disk-bound**: the dataset is much larger than that budget, so most reads cannot be
  served from cache.

See [`reports/latency-report.md`](reports/latency-report.md) for the current results, and
[`docs/DOD.md`](docs/DOD.md) / [`docs/adr/0001-memory-vs-disk-scenario-construction.md`](docs/adr/0001-memory-vs-disk-scenario-construction.md)
for what the report is required to contain and why the two scenarios are constructed this
way.

## How it works

- Apache Cassandra runs as a single Docker Compose service (`docker-compose.yml`) with a
  fixed container memory limit, identical across both scenario runs. Only the amount of
  data loaded before each run differs.
- [`latte`](https://github.com/pkolaczk/latte) (a Rust-native CQL load/latency tool) drives
  the workload defined in [`workloads/latency.rn`](workloads/latency.rn), itself running in
  a Docker container built from [`docker/latte.Dockerfile`](docker/latte.Dockerfile).
- [`report-gen`](report-gen/) is a small Rust crate (built test-first) that parses latte's
  raw JSON output plus a disk-usage snapshot for each scenario, and renders the Markdown
  and HTML comparison report.

## Running it locally

Requires Docker (Docker Compose v2+).

```bash
./scripts/run_benchmark.sh resident 150000 1024 30s 10s
./scripts/run_benchmark.sh disk-bound 1500000 2048 30s 10s
cargo run --manifest-path report-gen/Cargo.toml --release -- \
  --mem-limit-bytes 2147483648 --out-dir reports \
  resident reports/raw/resident.json reports/raw/resident.disk-usage.txt \
  disk-bound reports/raw/disk-bound.json reports/raw/disk-bound.disk-usage.txt
```

Each `run_benchmark.sh` invocation starts Cassandra with a fresh volume, creates the
schema, loads the given number of rows, waits for compaction to settle, runs the measured
workload, and tears everything down. `--mem-limit-bytes` must match the `mem_limit` set in
`docker-compose.yml`.

## CI scope

CI (`.github/workflows/ci.yml`) runs `report-gen`'s test suite, clippy, and fmt checks, and
validates `docker-compose.yml`. It does not run the actual Cassandra benchmark — that is
intentionally a local-only workflow (per the project's own scope), not something suited to
a hosted CI runner.
