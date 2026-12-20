# Cassandra Latency: Memory-Resident vs Disk-Bound Dataset

Comparison of Apache Cassandra read latency for the `resident-open-loop` and `disk-bound-open-loop` scenarios, run under the same fixed container memory budget and differing only in total loaded dataset size.

## Experiment Design

This is a single-variable comparison: the only thing that differs between `resident-open-loop` and `disk-bound-open-loop` is the total loaded dataset size, controlled by the `rows` and `blob_size` workload parameters below. Every other variable is identical:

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

| Parameter | `resident-open-loop` | `disk-bound-open-loop` |
|---|---|---|
| rows | 150000 | 1500000 |
| blob_size | 2048 | 2048 |

## Dataset Size vs. Memory Limit

The ratio below is a measured number, not an assertion: it is the actual on-disk dataset size (via `du -sb` on the Cassandra data volume, an exact byte count) divided by the configured container `mem_limit`.

| Scenario | mem_limit (bytes) | Measured on-disk dataset size (bytes) | dataset size / mem_limit ratio |
|---|---|---|---|
| `resident-open-loop` | 2147483648 (2048.0 MiB) | 276377961 (263.6 MiB) | 0.1287 |
| `disk-bound-open-loop` | 2147483648 (2048.0 MiB) | 3093831809 (2950.5 MiB) | 1.4407 |

## Latency Distribution

Every latency number below is a percentile (p50, p90, p99, p99.9, max), reported alongside the request count and measured run duration for that run. The mean is included for context only and is never reported without these percentiles.

| Scenario | Request count | Run duration (measured, s) | mean (ms) | p50 (ms) | p90 (ms) | p99 (ms) | p99.9 (ms) | max (ms) |
|---|---|---|---|---|---|---|---|---|
| `resident-open-loop` | 149418 | 30.000 | 0.201 | 0.150 | 0.225 | 1.034 | 6.492 | 75.956 |
| `disk-bound-open-loop` | 149704 | 30.001 | 0.377 | 0.293 | 0.464 | 1.504 | 13.091 | 76.481 |

### Delta per Percentile (resident-open-loop vs disk-bound-open-loop)

| Percentile | `resident-open-loop` (ms) | `disk-bound-open-loop` (ms) | Difference (ms) | Ratio (`disk-bound-open-loop`/`resident-open-loop`) |
|---|---|---|---|---|
| p50 | 0.150 | 0.293 | +0.143 | 1.96x |
| p90 | 0.225 | 0.464 | +0.239 | 2.06x |
| p99 | 1.034 | 1.504 | +0.470 | 1.45x |
| p99.9 | 6.492 | 13.091 | +6.599 | 2.02x |
| max | 75.956 | 76.481 | +0.524 | 1.01x |

## Reproduction

These numbers can be regenerated from a clean checkout with latte pinned to version `0.29.0` (see `docker/latte.Dockerfile`):

```bash
git clone <this repository> && cd cassandra-cache-vs-disk-latency
./scripts/run_benchmark.sh resident-open-loop 150000 2048 30s 10s
./scripts/run_benchmark.sh disk-bound-open-loop 1500000 2048 30s 10s
report-gen --mem-limit-bytes 2147483648 --out-dir reports \
  resident-open-loop reports/raw/resident-open-loop.json reports/raw/resident-open-loop.disk-usage.txt \
  disk-bound-open-loop reports/raw/disk-bound-open-loop.json reports/raw/disk-bound-open-loop.disk-usage.txt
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
- A closed-loop measurement: both scenarios instead run open-loop with `-r 5000` (requests arrive on a fixed 5000 req/s schedule regardless of server response time, both scenarios), so reported latency is not entangled with the `throughput x mean_latency ~= concurrency` queueing identity that a closed-loop (no `-r`) run would show.

## Raw Data

- `resident-open-loop`: raw latte JSON report at `reports/raw/resident-open-loop.json`, disk usage snapshot at `reports/raw/resident-open-loop.disk-usage.txt`.
- `disk-bound-open-loop`: raw latte JSON report at `reports/raw/disk-bound-open-loop.json`, disk usage snapshot at `reports/raw/disk-bound-open-loop.disk-usage.txt`.

Every number in this report can be traced back to these committed raw files.

## External Tool Claims

This report does not repeat or endorse any performance claims that latte makes about itself in its own documentation (for example, comparisons against other benchmarking tools). If such a claim is ever quoted here, it must be explicitly labeled as latte's own, **unverified by this repository**, claim — never presented as something this repository measured.

