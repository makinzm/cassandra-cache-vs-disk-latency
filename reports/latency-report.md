# Cassandra Latency: Memory-Resident vs Disk-Bound Dataset

Comparison of Apache Cassandra read latency for the `resident` and `disk-bound` scenarios, run under the same fixed container memory budget and differing only in total loaded dataset size.

## Experiment Design

This is a single-variable comparison: the only thing that differs between `resident` and `disk-bound` is the total loaded dataset size, controlled by the `rows` and `blob_size` workload parameters below. Every other variable is identical:

| Variable | Value |
|---|---|
| Container memory limit (`mem_limit`) | 2147483648 bytes (2048.0 MiB), identical for both scenarios |
| Cassandra version | `5.0.9` (both scenarios) |
| Workload script and query shape | `/workloads/latency.rn` (both scenarios) |
| Cassandra JVM heap size (`MAX_HEAP_SIZE`) | `768M` (both scenarios, see `docker-compose.yml`) |
| Client concurrency / connection count | 128 in-flight requests (1 thread(s) x 1 connection(s), `LocalQuorum` consistency), identical for both scenarios |
| Run duration (configured) | 30s measured, 10s warmup (both scenarios) |
| Compaction state | forced to a settled state via `nodetool compact` after loading, before the measured run starts (both scenarios) |

The one variable that differs between the two runs:

| Parameter | `resident` | `disk-bound` |
|---|---|---|
| rows | 150000 | 1500000 |
| blob_size | 2048 | 2048 |

## Dataset Size vs. Memory Limit

The ratio below is a measured number, not an assertion: it is the actual on-disk dataset size (via `du -sb` on the Cassandra data volume, an exact byte count) divided by the configured container `mem_limit`.

| Scenario | mem_limit (bytes) | Measured on-disk dataset size (bytes) | dataset size / mem_limit ratio |
|---|---|---|---|
| `resident` | 2147483648 (2048.0 MiB) | 276635668 (263.8 MiB) | 0.1288 |
| `disk-bound` | 2147483648 (2048.0 MiB) | 3143180679 (2997.6 MiB) | 1.4637 |

## Latency Distribution

Every latency number below is a percentile (p50, p90, p99, p99.9, max), reported alongside the request count and measured run duration for that run. The mean is included for context only and is never reported without these percentiles.

| Scenario | Request count | Run duration (measured, s) | mean (ms) | p50 (ms) | p90 (ms) | p99 (ms) | p99.9 (ms) | max (ms) |
|---|---|---|---|---|---|---|---|---|
| `resident` | 2819721 | 30.002 | 1.312 | 1.234 | 1.762 | 3.566 | 11.780 | 328.204 |
| `disk-bound` | 753461 | 30.007 | 5.000 | 4.608 | 7.148 | 13.410 | 29.999 | 118.620 |

### Delta per Percentile (resident vs disk-bound)

| Percentile | `resident` (ms) | `disk-bound` (ms) | Difference (ms) | Ratio (`disk-bound`/`resident`) |
|---|---|---|---|---|
| p50 | 1.234 | 4.608 | +3.374 | 3.73x |
| p90 | 1.762 | 7.148 | +5.385 | 4.06x |
| p99 | 3.566 | 13.410 | +9.845 | 3.76x |
| p99.9 | 11.780 | 29.999 | +18.219 | 2.55x |
| max | 328.204 | 118.620 | -209.584 | 0.36x |

## Reproduction

These numbers can be regenerated from a clean checkout with latte pinned to version `0.29.0` (see `docker/latte.Dockerfile`):

```bash
git clone <this repository> && cd cassandra-cache-vs-disk-latency
./scripts/run_benchmark.sh resident 150000 2048 30s 10s
./scripts/run_benchmark.sh disk-bound 1500000 2048 30s 10s
report-gen --mem-limit-bytes 2147483648 --out-dir reports \
  resident reports/raw/resident.json reports/raw/resident.disk-usage.txt \
  disk-bound reports/raw/disk-bound.json reports/raw/disk-bound.disk-usage.txt
```

- Workload file: `/workloads/latency.rn` (`workloads/latency.rn` in this repository).
- Parameters: `rows` and `blob_size` as listed in [Experiment Design](#experiment-design).
- Client concurrency: `-c 1 -t 1 -p 128` (connections, threads, in-flight requests), hard-coded identically for both scenarios inside `scripts/run_benchmark.sh`, not passed on this command line.
- Warmup / measured duration: 10s / 30s (both scenarios).

## Scope and Limitations

This report does **not** show:

- Replication or consistency-level effects: a single Cassandra node is used, with `SimpleStrategy` and replication factor 1.
- Real network latency: all traffic between latte and Cassandra goes over loopback / local Docker networking, not a real network.
- A Cassandra-internal setting: the OS page cache that backs the "resident" scenario's speed is a host-wide resource shared with every other process on the machine running the benchmark, not something Cassandra itself manages or guarantees.
- A single isolated request's latency under no contention: both scenarios run with a fixed client concurrency and no `-r` rate limit (a closed-loop, concurrency-bound measurement), so every reported latency number includes time spent waiting for a concurrency slot, not just the time Cassandra itself took to serve the request.

## Raw Data

- `resident`: raw latte JSON report at `reports/raw/resident.json`, disk usage snapshot at `reports/raw/resident.disk-usage.txt`.
- `disk-bound`: raw latte JSON report at `reports/raw/disk-bound.json`, disk usage snapshot at `reports/raw/disk-bound.disk-usage.txt`.

Every number in this report can be traced back to these committed raw files.

## External Tool Claims

This report does not repeat or endorse any performance claims that latte makes about itself in its own documentation (for example, comparisons against other benchmarking tools). If such a claim is ever quoted here, it must be explicitly labeled as latte's own, **unverified by this repository**, claim — never presented as something this repository measured.

