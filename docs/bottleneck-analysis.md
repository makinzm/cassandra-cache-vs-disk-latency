# Bottleneck Analysis: What Actually Causes the Latency Difference

`docs/DOD.md` item 2 measures the on-disk dataset size vs. the configured container
`mem_limit` and infers from that ratio that `resident` fits in the OS page cache and
`disk-bound` does not. That inference was never directly confirmed: nothing measured
whether `disk-bound`'s reads actually hit the block device, or whether the latency gap
could instead be explained by CPU contention (for example, cgroup CPU throttling) rather
than disk I/O. This document closes that gap with direct measurements.

## Method

`scripts/run_benchmark.sh` now snapshots the Cassandra container's own cgroup v2
counters (`/sys/fs/cgroup/cpu.stat` and `/sys/fs/cgroup/io.stat`, read from inside the
container) immediately before and immediately after the measured `latte run` step, for
every scenario. These counters are the kernel's own accounting for that cgroup, not an
inference:

- `cpu.stat`'s `usage_usec` is cumulative CPU time consumed by the container; `nr_throttled`
  and `throttled_usec` are nonzero only if the container actually hit a configured CPU
  quota and was throttled by the kernel.
- `io.stat`'s `rbytes`/`rios` are cumulative bytes/operations actually read from the
  underlying block device by the container, aggregated by major:minor device number.

The snapshots are committed under `reports/raw/<scenario>.cgroup-before.txt` and
`reports/raw/<scenario>.cgroup-after.txt`. The window they bracket is the warmup
(10s) plus measured duration (30s) of the `latte run` step, so slightly wider than the
30s reported in the latency report, but applied identically to both scenarios.

`docker-compose.yml` has no `cpus:` limit configured for the `cassandra` service (only
`mem_limit: 2g`), confirmed by reading the file directly — so there is no cgroup CPU
quota for the container to be throttled against in the first place. Separately,
`docker info --format '{{.NCPU}}'` reports that the Docker Desktop VM running the
containers is itself allocated only 2 CPUs (independent of the host machine's own
core count), so the container's actual CPU ceiling is 2 cores, not however many cores
the host has. CPU percentages below are expressed against that real 2-core budget.

The same instrumentation was run for both the closed-loop pass (concurrency=128, no
rate limit) and the open-loop pass (concurrency=128, `-r 5000` i.e. capped at 5000
req/s, from PR #3), to check whether CPU usage -- and so the available headroom before
hitting the VM's 2-core ceiling -- differs between the two load patterns.

## Result

Deltas (after minus before), `blob_size=2048` for every run (matching PR #2/#3):

| Metric | closed-loop `resident` | closed-loop `disk-bound` | open-loop `resident` | open-loop `disk-bound` |
|---|---|---|---|---|
| Disk bytes actually read (`io.stat` `rbytes` delta) | 81,920 B (~80 KiB) | 22,606,209,024 B (~21.05 GiB) | 76,091,392 B (~72.6 MiB) | 7,994,183,680 B (~7.45 GiB) |
| CPU time consumed (`cpu.stat` `usage_usec` delta) | 61.40s | 74.24s | 32.30s | 36.73s |
| CPU usage as % of the VM's 2-core budget over the ~40s window | 76.8% | 92.8% | 40.4% | 45.9% |
| CPU throttling (`nr_throttled` / `throttled_usec`, before and after) | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |

Raw source: `reports/raw/<scenario>.cgroup-{before,after}.txt` for
`resident`/`disk-bound` (closed-loop) and `resident-open-loop`/`disk-bound-open-loop`
(open-loop).

## Conclusion

The bottleneck is real disk I/O, not CPU throttling or CPU contention:

- `disk-bound` read ~21.05 GiB (closed-loop) / ~7.45 GiB (open-loop) from the block
  device during its measured window; `resident` read essentially nothing by
  comparison (~80 KiB / ~72.6 MiB) in the same kind of window. This is direct
  confirmation that `resident`'s reads are served from the OS page cache and
  `disk-bound`'s are not, rather than an inference from the disk-usage/mem-limit ratio
  alone. (The open-loop `resident` figure, ~72.6 MiB, is non-trivial but still ~105x
  smaller than `disk-bound`'s ~7.45 GiB; some background disk activity unrelated to
  the read path -- e.g. commitlog or compaction bookkeeping -- is expected even for a
  cache-resident workload.)
- CPU quota throttling is ruled out: `nr_throttled` and `throttled_usec` are exactly 0
  in every run, and no CPU quota is configured for any of them to be throttled
  against.
- The VM's actual CPU ceiling is 2 cores, not however many the host has. Closed-loop
  `disk-bound` runs at 92.8% of that 2-core budget -- close to, but not at, the
  ceiling -- so CPU contention is a real candidate worth tracking, not something to
  dismiss outright. The open-loop pass clarifies this: at a deliberately capped
  throughput (5000 req/s, vs. closed-loop's ~98k/~23k req/s), CPU usage drops to
  40.4%/45.9%, roughly half of the closed-loop figures, for both scenarios. CPU
  contention is not a plausible explanation for the open-loop latency gap specifically,
  since neither open-loop run gets anywhere near the 2-core ceiling.

## Scope and limitations of this analysis

- This instrumentation was run once per scenario per mode (closed-loop, open-loop).
  No repeated-run variance measure exists for these cgroup deltas, matching the
  single-run limitation already noted for the latency numbers themselves.
- The snapshot window includes the 10s warmup in addition to the 30s measured
  duration, so these are not scoped to exactly the interval the latency report's
  numbers come from -- though the same widening applies identically across all runs.
- `cpu.stat` and `io.stat` are cgroup v2 paths. On a host using cgroup v1, the snapshot
  files would be empty (the script does not fail the run if these files are
  unavailable) rather than causing a build to fail silently with wrong data.
- The 2-vCPU figure is specific to this Docker Desktop VM's configuration on the
  machine this was run on; a different host or Docker configuration could allocate a
  different number of CPUs to the VM, which would change the percentages above (though
  not the underlying `usage_usec`/`rbytes` deltas themselves).
