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
quota for the container to be throttled against in the first place.

## Result

Deltas (after minus before) for the closed-loop `resident` and `disk-bound` runs, both
with `blob_size=2048` (matching the comparison in PR #2):

| Metric | `resident` | `disk-bound` |
|---|---|---|
| Disk bytes actually read (`io.stat` `rbytes` delta) | 81,920 bytes (~80 KiB) | 22,606,209,024 bytes (~21.05 GiB) |
| Disk read operations (`rios` delta) | 6 | 987,615 |
| CPU time consumed (`cpu.stat` `usage_usec` delta) | 61.40s | 74.24s |
| Average CPU utilization over the ~40s window | ~154% of one core | ~186% of one core |
| CPU throttling (`nr_throttled` / `throttled_usec`, both before and after) | 0 / 0 | 0 / 0 |

Raw source for these numbers: `reports/raw/resident.cgroup-{before,after}.txt` and
`reports/raw/disk-bound.cgroup-{before,after}.txt`.

## Conclusion

The bottleneck is real disk I/O, not CPU throttling:

- `disk-bound` read ~21.05 GiB from the block device during its measured window;
  `resident` read essentially nothing (~80 KiB, 6 operations) in the same kind of
  window. This is direct confirmation that `resident`'s reads are served from the OS
  page cache and `disk-bound`'s are not, rather than an inference from the disk-usage/
  mem-limit ratio alone.
- CPU throttling is ruled out: `nr_throttled` and `throttled_usec` are exactly 0 for
  both scenarios, and no CPU quota is configured for either to be throttled against.
- CPU usage is higher for `disk-bound` (74.24s vs. 61.40s of CPU time over the same
  wall-clock window), not lower, which is consistent with real disk I/O adding CPU
  overhead (syscalls, iowait handling, decompression across far more SSTables) on top
  of request-handling cost, rather than the container being CPU-starved.

## Scope and limitations of this analysis

- This instrumentation was run once per scenario, for the closed-loop pass only (not
  the open-loop pass from PR #3). No repeated-run variance measure exists for these
  cgroup deltas, matching the single-run limitation already noted for the latency
  numbers themselves.
- The snapshot window includes the 10s warmup in addition to the 30s measured
  duration, so these are not scoped to exactly the interval the latency report's
  numbers come from -- though the same widening applies identically to both scenarios.
- `cpu.stat` and `io.stat` are cgroup v2 paths. On a host using cgroup v1, the snapshot
  files would be empty (the script does not fail the run if these files are
  unavailable) rather than causing a build to fail silently with wrong data.
