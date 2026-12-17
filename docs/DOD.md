# Definition of Done: Cassandra memory-resident vs disk-bound latency report

This Definition of Done applies to the final deliverable of this repository: the latency
comparison report at `reports/latency-report.md`. It exists so the report is not just a
pair of numbers, but something a reader can actually trust and reproduce. A report is not
considered done until every item below is satisfied.

1. **Single-variable comparison.** The two benchmark scenarios (`resident`, `disk-bound`)
   differ only in total loaded dataset size. Every other variable is identical between them
   and is listed explicitly in the report:
   - Container memory limit (`mem_limit`) and Cassandra JVM heap size.
   - Cassandra version and configuration.
   - The workload script and query shape, including `blob_size` (the payload size per
     row) -- only `rows` (total row count) varies between scenarios, never `blob_size`,
     since changing both at once would confound "more data" with "a different query".
   - Client concurrency/connection count/thread count and run duration.
   - Compaction state: both scenarios force a major compaction to settle after loading and
     before the measured run starts, so neither measurement is contaminated by transient
     post-bulk-load compaction overhead.

2. **Dataset-size-vs-memory ratio is a measured number, not an assertion.** For each
   scenario, the report states the configured container `mem_limit`, the actually measured
   on-disk dataset size (via `du` on the Cassandra data volume, or `nodetool`), and the
   ratio between them, so a reader can independently judge whether "resident" really fits
   and "disk-bound" really does not.

3. **Full latency distributions, not averages.** Every reported latency number is a
   percentile (at minimum p50, p90, p99, p99.9, and max), alongside the request count and
   total run duration for that measurement. A bare mean/average is never reported on its
   own.

4. **Reproducible from a clean checkout.** The report includes a reproduction section with
   the exact commands, the pinned `latte` version, the workload file path, and every
   parameter (`rows`, `blob_size`, concurrency, duration) needed for a third party to
   regenerate the same numbers from `git clone` onward.

5. **Explicit scope and limitations.** The report states plainly what it does *not* show:
   single Cassandra node only (no replication or consistency-level effects), latency is
   measured over loopback/local Docker networking (not a real network), the OS page cache
   that backs the "resident" scenario is a host-wide resource shared with every other
   process on the machine running the benchmark (not a Cassandra-internal setting), and
   both runs use a fixed client concurrency with no `-r` rate limit (a closed-loop,
   concurrency-bound measurement), so the reported latency includes time spent waiting for
   a concurrency slot and is not a measurement of a single isolated request's latency under
   no contention.

6. **Raw data is committed and auditable.** The raw JSON report that `latte` produces for
   each scenario is committed under `reports/raw/`, so every number that appears in the
   narrative report can be traced back to the exact data it was computed from.

7. **External claims are attributed, not adopted.** If anything about `latte` itself (for
   example performance comparisons it makes against other benchmarking tools in its own
   documentation) is mentioned in this report, it is explicitly labeled as latte's own,
   unverified-by-us claim, never presented as something this repository measured.
