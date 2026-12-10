# ADR 0001: How the "memory-resident" vs "disk-bound" scenarios are constructed

## Status

Accepted

## Context

This repository measures Apache Cassandra read latency under two conditions: one where the
queried dataset is small enough to be served mostly from memory, and one where it is large
enough that most reads must come from disk. A single-node Cassandra instance runs under
Docker Compose, and `latte` drives the read workload. A decision is needed on the mechanism
that produces the memory-resident condition in one run and the disk-bound condition in the
other, while keeping the comparison attributable to that one difference.

## Decision Criteria

- **Isolates the variable under test.** The mechanism should change only "how much of the
  data fits in available memory", not something else (CPU, network, Cassandra's internal
  cache subsystem) that would confound the comparison.
- **Verifiable after the fact.** A reader of the resulting report should be able to check,
  from numbers in the report, that the "resident" scenario really fit in memory and the
  "disk-bound" one really did not — not just trust a label.
- **Reproducible and simple to operate locally.** The mechanism must work with plain Docker
  Compose on a laptop, without needing a multi-node cluster or kernel-level tuning.
- **Representative of real operating conditions.** The mechanism should resemble how a real
  Cassandra deployment actually ends up memory-bound or disk-bound in production (growing
  data volume against fixed hardware), rather than an artificial setting that would not
  occur in practice.

## Options Considered

### Option A: Fixed container memory limit, vary total dataset size

Keep one `docker-compose.yml` Cassandra service with a fixed, deliberately small container
memory limit (`mem_limit`) and a fixed JVM heap size, identical across both runs. Change
only the number of rows loaded before each run (total dataset size = `rows x blob_size`,
with `blob_size` held identical across both runs so only `rows` — and therefore only total
size — differs): a small row count well under the memory limit for the "resident" run, and
a much larger row count for the "disk-bound" run.

- Isolates the variable under test: yes — memory budget, CPU limits, Cassandra config, and
  workload shape (including `blob_size`, the per-row payload size) are all held constant;
  only `rows`, and therefore total data volume, changes.
- Verifiable after the fact: yes — the report can state the configured `mem_limit` and the
  measured on-disk dataset size side by side.
- Reproducible/simple locally: yes — just two `docker compose run` invocations with a
  different `rows` parameter (same `blob_size`) against the same compose file.
- Representative of real conditions: yes — this is exactly how a Cassandra cluster's read
  path degrades in practice as data grows faster than RAM.

### Option B: Fixed dataset size, tune Cassandra's internal row/key cache settings

Keep the dataset size constant and instead change Cassandra's `row_cache_size` /
`key_cache_size` (and similar) settings between runs to simulate "more" or "less" effective
cache.

- Isolates the variable under test: no — this tests Cassandra's internal cache subsystem
  specifically, not the memory-vs-disk question as originally framed ("by the amount of
  data"). Per Cassandra's own default configuration file, `row_cache_size` defaults to
  `0MiB` ("Default value is 0, to disable row caching") and the comment next to it warns
  operators not to size it so large that it starves "OS block level cache" of headroom —
  i.e. Cassandra's own defaults are built around leaving most memory to the OS page cache
  rather than its own row cache
  (https://github.com/apache/cassandra/blob/trunk/conf/cassandra.yaml). Changing row/key
  cache settings would therefore measure something Cassandra itself treats as a secondary,
  off-by-default knob, not the primary memory-vs-disk effect this benchmark is after.
- Verifiable after the fact: partially — cache hit/miss counters exist via `nodetool
  cfstats`, but the connection to "does the whole dataset fit in memory" is indirect.
- Reproducible/simple locally: yes.
- Representative of real conditions: only for operators who tune these specific settings,
  which is not the common case this benchmark is meant to speak to.

### Option C: Drop OS page cache between every query

Keep the dataset size constant (and small) but force a cold cache before every single
read (e.g. by dropping caches on the host or using `O_DIRECT`-style access), making every
query artificially disk-bound, then compare against an unmodified run.

- Isolates the variable under test: no — this creates an artificial condition that does not
  correspond to any real operating state (real workloads do not drop their cache before
  every single query); it also cannot represent the "resident" condition at all, since it
  only ever produces a cold-cache measurement.
- Verifiable after the fact: no meaningful way to confirm "cache would have helped" without
  also running the uncontrolled baseline, defeating the purpose.
- Reproducible/simple locally: no — requires host-level cache manipulation hooks around
  every query, which Docker Compose + a load generator cannot do directly.
- Representative of real conditions: no.

## Decision

Option A: a fixed container memory limit with the total loaded dataset size as the only
variable between the "resident" and "disk-bound" scenarios.

## Consequences

- The compose file and Cassandra configuration are shared and simple: one service
  definition, no per-scenario service duplication. Only the `rows` parameter passed to the
  `latte` workload changes between scenario runs; `blob_size` and the client concurrency
  flags (`-c`/`-t`/`-p`) stay fixed and identical for both.
- The report must measure and state the actual on-disk dataset size for each scenario (not
  just assert it), since the whole argument rests on that number being clearly below or
  above the configured memory limit. This is captured as DoD item 2 in `docs/DOD.md`.
- Because the OS page cache — not a Cassandra-internal setting — is what actually makes the
  "resident" scenario fast, the report must say so explicitly and note that this cache is a
  host-wide resource (DoD item 5), so the result is not mistaken for a Cassandra
  configuration recommendation.
- Between scenario runs, the Cassandra data volume is deleted and recreated from scratch so
  no cached state leaks from one scenario into the other.
- A bulk load leaves many small SSTables that Cassandra keeps compacting in the background
  afterward; a measured run started too soon after loading can land partly during that
  background compaction and partly after it settles, mixing two different operating
  conditions into one measurement window instead of reflecting a single steady state.
  `scripts/run_benchmark.sh` forces and waits for a major compaction (`nodetool compact`)
  after loading and before the warm-up/measured run, for both scenarios, so the comparison
  reflects settled steady-state read performance.
- Both runs use a fixed client concurrency with no `-r` rate limit, so latte issues
  requests as fast as it can while keeping that many in flight (closed-loop). The reported
  latency therefore includes time spent waiting for a concurrency slot, not just a single
  request's own service time in isolation. That is still a fair relative comparison, since
  both scenarios use the identical concurrency, but it means the report must not describe
  these numbers as "unloaded" or "uncontended" per-request latency (DoD item 5).
