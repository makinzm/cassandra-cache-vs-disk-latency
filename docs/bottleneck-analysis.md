# Bottleneck Analysis: What Actually Causes the Latency Difference

`docs/DOD.md` item 2 measures the on-disk dataset size vs. the configured container
`mem_limit` and infers from that ratio that `resident` fits in the OS page cache and
`disk-bound` does not. That inference was never directly confirmed: nothing measured
whether `disk-bound`'s reads actually hit the block device, whether the latency gap
could instead be explained by CPU contention, or whether a single run of either check
was even reliable enough to trust. This document closes all three gaps: it measures
disk I/O and CPU directly, repeats the closed-loop measurement 10 times to get a real
variance estimate instead of a point estimate, and measures the `latte` client
container's own CPU usage (not just Cassandra's) so the CPU-headroom conclusion is
based on a number, not a guess.

## Method

### cgroup snapshots (Cassandra's own CPU/disk-I/O accounting)

`scripts/run_benchmark.sh` snapshots the Cassandra container's own cgroup v2 counters
(`/sys/fs/cgroup/cpu.stat` and `/sys/fs/cgroup/io.stat`, read from inside the container
via `docker compose exec`) immediately before and immediately after the measured
`latte run` step, for every scenario. These counters are the kernel's own accounting
for that cgroup, not an inference:

- `cpu.stat`'s `usage_usec` is cumulative CPU time consumed by the container;
  `nr_throttled` and `throttled_usec` are nonzero only if the container actually hit a
  configured CPU quota and was throttled by the kernel.
- `io.stat`'s `rbytes`/`rios` are cumulative bytes/operations actually read from the
  underlying block device by the container, aggregated by major:minor device number.

The snapshots are committed under `reports/raw/<scenario>.cgroup-before.txt` and
`reports/raw/<scenario>.cgroup-after.txt`. The window they bracket is the warmup (10s)
plus measured duration (30s) of the `latte run` step, so slightly wider than the 30s
reported in the latency report, but applied identically to every run.

`docker-compose.yml` has no `cpus:` limit configured for the `cassandra` service (only
`mem_limit: 2g`), confirmed by reading the file directly — so there is no cgroup CPU
quota for the container to be throttled against in the first place. Separately,
`docker info --format '{{.NCPU}}'` reports that the Docker Desktop VM running the
containers is itself allocated only 2 CPUs (independent of the host machine's own core
count), so the container's actual CPU ceiling is 2 cores, not however many cores the
host has. CPU percentages below are expressed against that real 2-core budget unless
stated otherwise.

### Dual-container `docker stats` polling (does the `latte` client itself use CPU?)

Cassandra's own cgroup counters, by construction, cannot tell you whether the `latte`
client container -- which runs on the same 2-vCPU VM -- is itself consuming a chunk of
that shared budget. `run_benchmark.sh` now also starts a background loop, from the
**host**, immediately before the measured `latte run` step: every 2 seconds it runs
`docker stats --no-stream` (no container argument, so it captures every currently
running container, not just Cassandra and `latte`) and appends the output to
`reports/raw/<scenario>.docker-stats.txt`. The loop is killed as soon as the measured
run exits. Each container's CPU% is averaged across all samples taken during that
scenario's run.

This method has a caveat worth stating plainly rather than ignoring: `docker stats` and
the `docker compose exec` cgroup reads are themselves commands issued from the host,
and running them consumes some (presumably small, but not measured here) CPU on the
very 2-vCPU VM whose headroom this analysis is trying to characterize. No attempt was
made to quantify that overhead -- doing so would require instrumenting the
instrumentation, which was judged not worth the diminishing returns for a 2-second
polling interval of a lightweight Docker API call. The numbers below should be read as
"measured, with unquantified but presumably small polling overhead," not as
laboratory-grade precision.

### Repeated closed-loop runs (n=10)

The closed-loop `resident`/`disk-bound` pair (matching PR #2's `blob_size=2048`
configuration) was run 10 times independently end-to-end (fresh container, fresh
volume, full schema/load/compaction/measurement cycle each time -- not 10 measured
windows inside one long-lived container), as `resident-rep1`..`resident-rep10` and
`disk-bound-rep1`..`disk-bound-rep10`. `scripts/analyze_cgroup_stats.py` computes
mean/standard-deviation/min/max across repetitions directly from the committed raw
files; the numbers below are its output, not hand-computed.

The open-loop pass was re-run once (not 10 times -- see Scope below) specifically to
add the dual-container CPU check that didn't exist when PR #6 first measured it; its
latency/disk/CPU numbers here supersede PR #6's for `resident-open-loop` and
`disk-bound-open-loop` (ordinary run-to-run variance between two single closed-loop-
style runs, not a methodology change).

## Result 1: closed-loop latency ratios, n=10

`disk-bound`/`resident` ratio per percentile, computed per matching repetition and then
summarized across the 10 repetitions (mean ± standard deviation, [min, max]):

| Percentile | ratio (mean ± sd) | [min, max] |
|---|---|---|
| mean | 3.89 ± 0.35 | [3.21, 4.42] |
| p50 | 3.79 ± 0.21 | [3.40, 4.04] |
| p90 | 4.08 ± 0.42 | [3.22, 4.51] |
| p99 | 3.34 ± 0.38 | [2.40, 3.65] |
| p99.9 | 2.48 ± 0.20 | [1.96, 2.66] |
| max | 2.46 ± **3.27** | [0.51, 11.60] |

p50/p90/p99/p99.9 are now stable, repeatable numbers: the standard deviation is a small
fraction of the mean for all four. `max` is not: its standard deviation (3.27) is
*larger than its own mean* (2.46) across 10 independent full runs. This is a measured
fact about this benchmark's `max` statistic at this request-count scale, not a
single-run fluke -- `max` should not be used to support any directional claim ("resident
is more consistent," "disk-bound has worse tail latency") without many more repetitions
than 10.

Raw source: `reports/raw/resident-rep<1-10>.json`, `reports/raw/disk-bound-rep<1-10>.json`.

## Result 2: CPU, including the `latte` client's own usage

| Metric | closed-loop `resident` (n=10) | closed-loop `disk-bound` (n=10) | open-loop `resident` (n=1) | open-loop `disk-bound` (n=1) |
|---|---|---|---|---|
| Disk bytes read (mean) | 291 KB (n=10, highly variable -- see below) | 21.10 GB ± 0.97 GB | 77.8 KB | 8.30 GB |
| Cassandra CPU time (mean ± sd) | 61.91s ± 0.89s | 73.10s ± 0.26s | 32.06s | 36.74s |
| Cassandra CPU, % of 2-core budget | 77.4% ± 1.1% | 91.4% ± 0.3% | 40.1% | 45.9% |
| `latte` client CPU, % of one core (live-sampled) | 35.6% ± 2.2% | 9.4% ± 0.6% | 8.2% | 7.4% |
| **Combined (Cassandra + `latte`), % of 2-core budget** | **90.3%** | **87.7%** | **43.5%** | **51.2%** |
| CPU throttling (`nr_throttled`/`throttled_usec`) | 0/0 every run | 0/0 every run | 0/0 | 0/0 |
| Unrelated background containers, % of one core (live-sampled) | 0.53% | 0.69% | 0.70% | 1.16% |

(Closed-loop `resident`'s `disk_rbytes` mean of ~291 KB is misleading on its own: 9 of
10 repetitions read 8–69 KB, one read ~1.69 MB, almost certainly a single stray
background flush -- the standard deviation, 560 KB, is itself larger than the mean,
the same instability pattern as `max` latency above, for the same reason: this is a
near-zero quantity where a single outlier dominates. All 10 repetitions are two to five
orders of magnitude below `disk-bound`'s ~21 GB either way, so the qualitative
conclusion -- `resident` barely touches disk, `disk-bound` does not -- is unaffected.)

**Cassandra's own CPU usage alone was not the full picture.** The `latte` client
container runs on the same 2-vCPU VM, and the previous version of this analysis only
measured Cassandra's side. Counting both: closed-loop **`resident` combined CPU usage
is 90.3% of the 2-core budget, and `disk-bound` is 87.7%** -- both scenarios are close
to saturating the VM's actual CPU capacity, not just `disk-bound`. The split differs by
*why*: `resident`'s client does more work because its throughput is far higher (~98k
req/s vs. `disk-bound`'s ~23k req/s, so more requests to generate and parse per
second), while `disk-bound`'s server does more work per request (I/O overhead). Neither
container hits a configured quota (`nr_throttled`/`throttled_usec` stay 0 throughout),
but "not throttled" and "not CPU-constrained" are different claims, and the combined
number supports only the first one for closed-loop.

**Open-loop is a different story, measured the same way: 43.5%/51.2% combined**, each
roughly half of closed-loop's figures, for both scenarios. Unrelated background
containers on this machine (a monitoring stack and a local Kubernetes control plane
unrelated to this project) contribute under 1.2% in every run and are not a factor.

Raw source: `reports/raw/<scenario>.cgroup-{before,after}.txt`,
`reports/raw/<scenario>.docker-stats.txt` for every `*-rep<N>`, `resident-open-loop`,
and `disk-bound-open-loop` scenario. Reproducible via
`scripts/analyze_cgroup_stats.py resident-rep 10` /
`scripts/analyze_cgroup_stats.py disk-bound-rep 10`.

## Conclusion

The primary bottleneck is real disk I/O, confirmed directly and repeatedly, and CPU
contention is a real but secondary factor specifically in the closed-loop measurement,
not something ruled out as cleanly as the first version of this document claimed:

- `disk-bound` reads on the order of 7–22 GB from the block device per run across every
  mode tested; `resident` reads KB-to-sub-MB amounts in the same kind of window, every
  time. This is measured, repeatedly, not inferred from the disk-usage/mem-limit ratio.
- CPU quota throttling is ruled out across all 22 runs in this analysis (10 closed-loop
  `resident`, 10 closed-loop `disk-bound`, 1 open-loop each): `nr_throttled` and
  `throttled_usec` are exactly 0 every time, and no quota is configured for any of them
  to be throttled against.
- **CPU contention is not ruled out for closed-loop.** Counting the `latte` client's own
  CPU draw, both closed-loop scenarios run the shared 2-vCPU VM at ~88–90% combined
  utilization. That is close enough to the ceiling that some of the closed-loop latency
  gap plausibly includes CPU contention on top of disk I/O, not disk I/O alone. This
  analysis cannot separate the two quantitatively from CPU percentages alone.
- **CPU contention is implausible for open-loop specifically**: combined usage there is
  43.5%/51.2%, roughly half of closed-loop's, consistent with the deliberate 5000 req/s
  rate cap (well under either scenario's closed-loop saturation throughput) rather than
  server-side slowness. The open-loop p50/p90 latency gap (see the main report) is the
  more trustworthy figure for isolating the disk-I/O effect specifically, for this
  reason among others already noted in `docs/DOD.md` item 5.
- p50/p90/p99/p99.9 latency ratios are now stable, repeatable numbers (n=10, small
  relative standard deviation). `max` -- and, separately, `resident`'s disk-read-byte
  count -- are not: both have a standard deviation larger than their own mean across 10
  independent full runs, and should not be used to support any directional claim at
  this sample size.

## Scope and limitations of this analysis

- The closed-loop pass has n=10 independent repetitions; the open-loop pass has n=1.
  10 repetitions is enough to show that p50/p90/p99/p99.9 are stable and that `max` is
  not -- it is not enough to produce a tight confidence interval on any of them, and
  conclusions about open-loop's own run-to-run variance (as opposed to its CPU/disk
  totals) cannot be drawn from a single run.
- The `docker stats`/`docker compose exec` polling used for the dual-container CPU
  check and the cgroup snapshots is itself host-side work competing for the same
  2-vCPU VM; its own CPU cost was not measured (see Method above).
- The snapshot window includes the 10s warmup in addition to the 30s measured duration,
  so these are not scoped to exactly the interval the latency report's numbers come
  from -- though the same widening applies identically across every run.
- `cpu.stat` and `io.stat` are cgroup v2 paths. On a host using cgroup v1, the snapshot
  files would be empty (the script does not fail the run if these files are
  unavailable) rather than causing a build to fail silently with wrong data.
- The 2-vCPU figure is specific to this Docker Desktop VM's configuration on the
  machine this was run on; a different host or Docker configuration could allocate a
  different number of CPUs to the VM, which would change the percentages above (though
  not the underlying `usage_usec`/`rbytes`/`docker stats` deltas themselves).
