# Cassandra Latency: Memory-Resident vs Disk-Bound Dataset

Comparison of Apache Cassandra read latency for the `resident` and `disk-bound` scenarios, run under the same fixed container memory budget and differing only in total loaded dataset size.

## Experiment Design

This is a single-variable comparison: the only thing that differs between `resident` and `disk-bound` is the total loaded dataset size, controlled by the `rows` and `blob_size` workload parameters below. Every other variable is identical:

| Variable | Value |
|---|---|
| Container memory limit (`mem_limit`) | 2147483648 bytes (2048.0 MiB), identical for both scenarios |
| Cassandra version | `5.0.9` (both scenarios) |
| Workload script and query shape | `/workloads/latency.rn` (both scenarios) |
| Client concurrency / connection count | fixed by the shared `docker-compose.yml` service definition used for both runs (see [Reproduction](#reproduction)) |
| Run duration (configured) | 30s measured, 10s warmup (both scenarios) |

The one variable that differs between the two runs:

| Parameter | `resident` | `disk-bound` |
|---|---|---|
| rows | 150000 | 1500000 |
| blob_size | 1024 | 2048 |

## Dataset Size vs. Memory Limit

The ratio below is a measured number, not an assertion: it is the actual on-disk dataset size (via `du -sh` on the Cassandra data volume) divided by the configured container `mem_limit`.

| Scenario | mem_limit (bytes) | Measured on-disk dataset size (bytes) | dataset size / mem_limit ratio |
|---|---|---|---|
| `resident` | 2147483648 (2048.0 MiB) | 140509184 (134.0 MiB) | 0.0654 |
| `disk-bound` | 2147483648 (2048.0 MiB) | 3113851290 (2969.6 MiB) | 1.4500 |

## Latency Distribution

Every latency number below is a percentile (p50, p90, p99, p99.9, max), reported alongside the request count and measured run duration for that run. The mean is included for context only and is never reported without these percentiles.

| Scenario | Request count | Run duration (measured, s) | mean (ms) | p50 (ms) | p90 (ms) | p99 (ms) | p99.9 (ms) | max (ms) |
|---|---|---|---|---|---|---|---|---|
| `resident` | 2705352 | 30.002 | 1.364 | 1.268 | 1.891 | 4.309 | 10.732 | 91.685 |
| `disk-bound` | 710072 | 30.004 | 5.296 | 4.846 | 7.639 | 14.336 | 33.587 | 230.687 |

### Delta per Percentile (resident vs disk-bound)

| Percentile | `resident` (ms) | `disk-bound` (ms) | Difference (ms) | Ratio (`disk-bound`/`resident`) |
|---|---|---|---|---|
| p50 | 1.268 | 4.846 | +3.578 | 3.82x |
| p90 | 1.891 | 7.639 | +5.748 | 4.04x |
| p99 | 4.309 | 14.336 | +10.027 | 3.33x |
| p99.9 | 10.732 | 33.587 | +22.856 | 3.13x |
| max | 91.685 | 230.687 | +139.002 | 2.52x |

## Reproduction

These numbers can be regenerated from a clean checkout with latte pinned to version `0.29.0` (see `docker/latte.Dockerfile`):

```bash
git clone <this repository> && cd diff-db-latency
./scripts/run_benchmark.sh resident 150000 1024 30s 10s
./scripts/run_benchmark.sh disk-bound 1500000 2048 30s 10s
```

- Workload file: `/workloads/latency.rn` (`workloads/latency.rn` in this repository).
- Parameters: `rows` and `blob_size` as listed in [Experiment Design](#experiment-design).
- Warmup / measured duration: 10s / 30s (both scenarios).

## Scope and Limitations

This report does **not** show:

- Replication or consistency-level effects: a single Cassandra node is used, with `SimpleStrategy` and replication factor 1.
- Real network latency: all traffic between latte and Cassandra goes over loopback / local Docker networking, not a real network.
- A Cassandra-internal setting: the OS page cache that backs the "resident" scenario's speed is a host-wide resource shared with every other process on the machine running the benchmark, not something Cassandra itself manages or guarantees.

## Raw Data

- `resident`: raw latte JSON report at `reports/raw/resident.json`, disk usage snapshot at `reports/raw/resident.disk-usage.txt`.
- `disk-bound`: raw latte JSON report at `reports/raw/disk-bound.json`, disk usage snapshot at `reports/raw/disk-bound.disk-usage.txt`.

Every number in this report can be traced back to these committed raw files.

## External Tool Claims

This report does not repeat or endorse any performance claims that latte makes about itself in its own documentation (for example, comparisons against other benchmarking tools). If such a claim is ever quoted here, it must be explicitly labeled as latte's own, **unverified by this repository**, claim — never presented as something this repository measured.

