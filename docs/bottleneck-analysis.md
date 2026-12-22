# Bottleneck Analysis: What Actually Causes the Latency Difference

`docs/DOD.md` item 2 measures the on-disk dataset size vs. the configured container
`mem_limit` and infers from that ratio that `resident` fits in the OS page cache and
`disk-bound` does not. That inference was never directly confirmed: nothing measured
whether `disk-bound`'s reads actually hit the block device, whether the latency gap
could instead be explained by CPU contention, or whether a single run of either check
was even reliable enough to trust. This document closes all three gaps: it measures
disk I/O and CPU directly, repeats both the closed-loop and open-loop measurement 10
times each to get a real variance estimate instead of a point estimate, and measures
the `latte` client container's own CPU usage independently of Cassandra's -- via the
client container's own cgroup counter, not an estimate shared with Cassandra's -- so
the CPU-headroom conclusion is based on a number, not a guess.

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
quota for the container to be throttled against in the first place.

### ADR: CPU percentages are expressed against the VM's real 2-core budget

- **Status**: Accepted, implemented in `docs/bottleneck-analysis.md`'s CPU tables.
- **Context**: `docker info --format '{{.NCPU}}'` reports that the Docker Desktop VM
  running the containers is itself allocated only 2 CPUs, independent of the host
  machine's own core count. A CPU-percentage figure is meaningless without stating what
  100% refers to.
- **Decision Criteria**: the denominator must be the ceiling the containers can actually
  consume against on this machine, not a number unrelated to the containers' real
  resource envelope.
- **Options Considered**:
  - A. Host machine's core count. Fails the criterion: the containers cannot use cores
    the VM was never allocated, so percentages against it would understate real
    utilization.
  - B. The Docker Desktop VM's allocated core count (2, per `docker info`). Matches the
    criterion directly.
- **Decision**: B. CPU percentages below are expressed against that real 2-core budget
  unless stated otherwise.
- **Consequences**: readers comparing these percentages to a different machine's CPU
  figures must first check that machine's own VM/container core allocation, not assume
  the host's core count.

### ADR: Measure `latte`'s CPU independently of Cassandra's, not via a shared sampling call

- **Status**: Accepted, implemented in `scripts/run_benchmark.sh`.
- **Context**: Cassandra's own cgroup counters, by construction, cannot tell you
  whether the `latte` client container -- which runs on the same 2-vCPU VM -- is itself
  consuming a chunk of that shared budget.
- **Decision Criteria** (fixed before considering options below):
  1. Each container's CPU usage must be attributable to that container alone, not
     blended with another container's usage into one number.
  2. The source must be kernel-level accounting (a cgroup counter), not a derived or
     estimated figure.
  3. The method must work for `latte run`, a short-lived (`--rm`) container that does
     not exist before the measured run starts, so it cannot be snapshotted before/after
     the way Cassandra's long-lived container can.
- **Options Considered**:
  - A. One shared `docker stats` sampling loop covering both containers. Fails
    Criterion 1: it reports both containers' usage from a single sampling mechanism,
    making it harder to trust either number in isolation if the two ever diverge in
    sampling behavior.
  - B. Two independent measurement paths -- Cassandra via its own before/after cgroup
    `cpu.stat` snapshot (as described above), and `latte` via repeated 1-second reads of
    its *own* `/sys/fs/cgroup/cpu.stat`, found via `docker ps -q --filter
    "name=latte-run"` and read with `docker exec` against that specific container.
    Satisfies all three criteria.
- **Decision**: B. `run_benchmark.sh` implements this: Cassandra's CPU-seconds come from
  its own before/after snapshot; `latte`'s come from (last sample's `usage_usec` −
  first sample's `usage_usec`) / 1e6 over its own repeated samples, written to
  `reports/raw/<scenario>.latte-cgroup-samples.txt`. Separately, a host-side `docker
  stats --no-stream` loop (no container argument, so it captures every running
  container) still polls every 1 second into
  `reports/raw/<scenario>.docker-stats.txt`, but only for the unrelated-container
  visibility check (is anything else on this machine eating the shared VM's CPU), not
  for `latte`'s own number.
- **Consequences**: `latte`'s CPU-seconds undercounts by at most one ~1-second sampling
  interval at each end of the run -- a small, known, one-directional bias, not a
  two-sided measurement error, and not an estimate derived from the same measurement as
  Cassandra's.

This method has a caveat worth stating plainly rather than ignoring: `docker stats`,
`docker ps`, and the `docker compose exec`/`docker exec` cgroup reads are themselves
commands issued from the host, and running them consumes some (presumably small, but
not measured here) CPU on the very 2-vCPU VM whose headroom this analysis is trying to
characterize. No attempt was made to quantify that overhead -- doing so would require
instrumenting the instrumentation, which was judged not worth the diminishing returns
for a 1-second polling interval of a lightweight Docker API/exec call. The numbers below
should be read as "measured, with unquantified but presumably small polling overhead,"
not as laboratory-grade precision.

### Repeated runs, both modes (n=10 each)

Both the closed-loop and the open-loop `resident`/`disk-bound` pairs (matching PR #2's
`blob_size=2048` configuration; open-loop at a fixed `rate=5000` req/s, as in PR #3)
were each run 10 times independently end-to-end (fresh container, fresh volume, full
schema/load/compaction/measurement cycle every time -- not 10 measured windows inside
one long-lived container): `resident-rep1`..`resident-rep10` /
`disk-bound-rep1`..`disk-bound-rep10` for closed-loop, and
`resident-open-loop-rep1`..`resident-open-loop-rep10` /
`disk-bound-open-loop-rep1`..`disk-bound-open-loop-rep10` for open-loop.
`scripts/analyze_cgroup_stats.py` computes mean/standard-deviation/min/max across
repetitions directly from the committed raw files; the numbers below are its output
(plus a per-repetition-pair ratio computation, see Result 1), not hand-computed. Both
closed-loop and open-loop have a matched n=10/n=10 comparison, with `latte`'s CPU
measured independently of Cassandra's as described above.

One run of this 40-run batch was interrupted partway through by the Docker Desktop VM
becoming unresponsive (confirmed via a hung `rdctl shell`/SSH session, requiring a hard
VM restart to recover); the affected open-loop repetitions were re-run afterward using
the same script and configuration once Docker was back up, so all 40 runs (10 reps × 2
scenarios × 2 modes) in the numbers below come from a consistent method -- none were
silently dropped or backfilled with different settings.

## Result 1: latency ratios, n=10 for both closed-loop and open-loop

`disk-bound`/`resident` ratio per percentile, computed per matching repetition pair (rep
`i`'s disk-bound value ÷ rep `i`'s resident value, for `i` = 1..10) and then summarized
across the 10 pairs (mean ± standard deviation, [min, max]):

| Percentile | closed-loop ratio (mean ± sd) | [min, max] | open-loop ratio (mean ± sd) | [min, max] |
|---|---|---|---|---|
| mean | 3.65 ± 0.35 | [3.13, 4.33] | 2.51 ± 0.37 | [1.95, 3.25] |
| p50 | 3.61 ± 0.25 | [3.16, 4.03] | 2.34 ± 0.18 | [2.00, 2.57] |
| p90 | 3.78 ± 0.45 | [3.13, 4.47] | 2.80 ± 0.53 | [2.08, 4.08] |
| p99 | 3.42 ± 0.53 | [2.69, 4.31] | 3.53 ± 1.29 | [1.71, 5.43] |
| p99.9 | 2.91 ± 0.89 | [2.15, 4.75] | 3.01 ± 1.52 | [0.64, 5.68] |
| max | 2.72 ± 1.40 | [0.58, 4.97] | 2.94 ± 1.69 | [0.52, 6.67] |

p50/p90 are stable, repeatable numbers in both modes: the standard deviation is a small
fraction of the mean. From p99 downward the standard deviation grows fast relative to
the mean, and open-loop's tail is noisier than closed-loop's at every percentile from
p90 down -- expected, since each open-loop repetition only has ~150,000 requests (fixed
by the 5000 req/s rate × 30s) versus closed-loop's ~700,000–2,600,000, so there are far
fewer samples to populate the extreme tail. `max` is the least trustworthy statistic in
both modes: its standard deviation is comparable to or larger than its own mean in both
(1.40 vs. mean 2.72 for closed-loop; 1.69 vs. mean 2.94 for open-loop). This is a
measured fact about this benchmark's tail statistics at this request-count scale, not a
single-run fluke -- `max`, and to a lesser extent `p99.9`, should not be used to support
any directional claim ("resident is more consistent," "disk-bound has worse tail
latency") without many more repetitions than 10, especially for open-loop.

Raw source: `reports/raw/resident-rep<1-10>.json`, `reports/raw/disk-bound-rep<1-10>.json`,
`reports/raw/resident-open-loop-rep<1-10>.json`, `reports/raw/disk-bound-open-loop-rep<1-10>.json`.

## Result 2: CPU and disk I/O, `latte` measured independently of Cassandra, n=10 for both modes

| Metric | closed-loop `resident` (n=10) | closed-loop `disk-bound` (n=10) | open-loop `resident` (n=10) | open-loop `disk-bound` (n=10) |
|---|---|---|---|---|
| Disk bytes read (mean ± sd) | 872 KB ± 1.75 MB (highly variable -- see below) | 19.10 GB ± 1.94 GB | 49.2 KB ± 42.5 KB | 7.33 GB ± 0.24 GB |
| Cassandra CPU time (mean ± sd) | 62.04s ± 1.02s | 71.98s ± 0.27s | 31.81s ± 0.78s | 37.98s ± 0.54s |
| Cassandra CPU, % of 2-core budget | 72.9% ± 0.9% | 84.1% ± 0.2% | 39.5% ± 1.8% | 48.4% ± 2.4% |
| `latte` client CPU, % of 2-core budget (own cgroup, independent sampling) | 17.5% ± 1.1% | 5.3% ± 0.2% | 3.8% ± 0.2% | 3.6% ± 0.2% |
| **Combined (Cassandra + `latte`), % of 2-core budget** | **90.4%** | **89.3%** | **43.4%** | **52.0%** |
| CPU throttling (`nr_throttled`/`throttled_usec`) | 0/0, all 10 runs | 0/0, all 10 runs | 0/0, all 10 runs | 0/0, all 10 runs |
| Unrelated background containers, % of one core (live-sampled) | 0.70% | 0.91% | 0.29% | 0.34% |

(Closed-loop `resident`'s `disk_rbytes` mean of ~872 KB is misleading on its own: most
repetitions read a few KB to a few hundred KB, one repetition read ~5.57 MB, almost
certainly a single stray background flush -- the standard deviation, ~1.75 MB, is
itself about twice the mean, the same instability pattern as `max` latency above, for
the same reason: this is a near-zero quantity where a single outlier dominates. All 10
repetitions are four to five orders of magnitude below `disk-bound`'s ~19 GB either
way, so the qualitative conclusion -- `resident` barely touches disk, `disk-bound` does
not -- is unaffected, in both closed-loop and open-loop.)

**Cassandra's own CPU usage alone is not the full picture.** The `latte` client
container runs on the same 2-vCPU VM. Counting both, with `latte`'s share read
independently from its own `cpu.stat`: closed-loop **`resident` combined CPU usage is
90.4% of the 2-core budget, and `disk-bound` is 89.3%** -- both scenarios are close to
saturating the VM's actual CPU capacity, not just `disk-bound`. The split differs by
*why*, and this is a mechanism, not a guess: in closed-loop, concurrency is fixed at
128 in-flight requests with no rate cap, so by design each scenario runs at whatever
throughput the system can sustain end-to-end. `resident`'s client does more work
because its sustainable throughput is far higher (tens of thousands of req/s, since the
server responds quickly), so the client has more requests to generate and parse per
second; `disk-bound`'s server does more work per request (I/O syscalls, decompression
across far more SSTables), so the server's share is larger even though its throughput
is lower. Neither container hits a configured quota (`nr_throttled`/`throttled_usec`
stay 0 throughout, across all 40 runs), but "not throttled" and "not CPU-constrained"
are different claims, and the combined number supports only the first one for
closed-loop.

**Open-loop is a different story, measured across 10 repetitions each: 43.4%
/ 52.0% combined**, roughly half of closed-loop's figures, for both scenarios. This
difference is not a separate finding to explain -- it is the direct, by-construction
consequence of the open-loop rate cap: arrival is fixed at 5000 req/s, deliberately well
below either scenario's closed-loop saturation throughput, so neither the client nor
the server is ever driven to generate or serve requests as fast as they could. Utilization
(a fixed arrival rate against a higher service capacity) is lower by design, not by an
unexplained accident, which is exactly why open-loop's latency figures are closer to a
clean per-request measurement than closed-loop's (see `docs/DOD.md` item 5 and the main
report). Unrelated background containers on this machine (a monitoring stack and a
local Kubernetes control plane unrelated to this project) contribute under 1% in every
run and are not a factor in either mode.

Raw source: `reports/raw/<scenario>.cgroup-{before,after}.txt`,
`reports/raw/<scenario>.docker-stats.txt`, `reports/raw/<scenario>.latte-cgroup-samples.txt`
for every `*-rep<1-10>` and `*-open-loop-rep<1-10>` scenario. Reproducible via
`scripts/analyze_cgroup_stats.py resident-rep 10` / `disk-bound-rep 10` /
`resident-open-loop-rep 10` / `disk-bound-open-loop-rep 10`.

## Conclusion

The primary bottleneck is real disk I/O, confirmed directly and repeatedly in both
closed-loop and open-loop. CPU contention is a real but secondary factor specifically
in the closed-loop measurement, and is not ruled out there:

- `disk-bound` reads on the order of 7–19 GB from the block device per run across every
  mode tested; `resident` reads KB-to-sub-MB amounts in the same kind of window, every
  time, in all 40 runs. This is measured, repeatedly, not inferred from the
  disk-usage/mem-limit ratio.
- CPU quota throttling is ruled out across all 40 runs in this analysis (10 closed-loop
  `resident`, 10 closed-loop `disk-bound`, 10 open-loop `resident`, 10 open-loop
  `disk-bound`): `nr_throttled` and `throttled_usec` are exactly 0 every time, and no
  quota is configured for any of them to be throttled against.
- **CPU contention is not ruled out for closed-loop.** Counting the `latte` client's own
  CPU draw -- measured independently via its own cgroup counter, not estimated from the
  same sampling call used for Cassandra -- both closed-loop scenarios run the shared
  2-vCPU VM at ~89–90% combined utilization. That is close enough to the ceiling that
  some of the closed-loop latency gap plausibly includes CPU contention on top of disk
  I/O, not disk I/O alone. This analysis cannot separate the two quantitatively from CPU
  percentages alone.
- **CPU contention is implausible for open-loop specifically**: combined usage there is
  43.4%/52.0% (n=10 each, not a single run), roughly half of closed-loop's, and this is
  the expected, by-construction consequence of fixing arrival at 5000 req/s well under
  either scenario's closed-loop saturation throughput, not an unexplained observation.
  The open-loop p50/p90 latency gap (see the main report) is the more trustworthy figure
  for isolating the disk-I/O effect specifically, for this reason among others already
  noted in `docs/DOD.md` item 5.
- p50/p90 latency ratios are stable, repeatable numbers in both modes (n=10 each, small
  relative standard deviation). From p99 down to `max`, standard deviation grows large
  relative to the mean in both modes, and more so for open-loop than closed-loop at the
  same percentile (fewer requests per repetition at a fixed 5000 req/s rate) -- these
  tail figures, and separately `resident`'s disk-read-byte count, should not be used to
  support any directional claim at this sample size.

## Scope and limitations of this analysis

- Both the closed-loop and open-loop passes have n=10 independent repetitions each.
  10 repetitions is enough to show that p50/p90 are stable and that p99/p99.9/max are
  not, in both modes -- it is not enough to produce a tight confidence interval on any
  of them.
- `latte`'s own CPU figure is measured from repeated 1-second samples of its cgroup
  `cpu.stat` during the run, not a true before/after snapshot (the container is
  short-lived and does not exist before the run starts), so it undercounts by at most
  one ~1-second sampling interval at each end of the run -- a small, known, one-directional
  bias, not a two-sided measurement error.
- The `docker stats`/`docker ps`/`docker exec`/`docker compose exec` polling used for
  the CPU checks and the cgroup snapshots is itself host-side work competing for the
  same 2-vCPU VM; its own CPU cost was not measured (see Method above).
- During this analysis's measurement run, the Docker Desktop VM became unresponsive
  partway through the open-loop phase (its SSH/shell access stopped responding) and
  required a hard restart to recover; the runs affected by that interruption were
  re-run afterward with the same script and configuration once Docker was healthy
  again, so this does not affect the validity of the n=10 figures above, but it is a
  reminder that this kind of long unattended batch run on a resource-constrained local
  VM is not itself perfectly reliable.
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
