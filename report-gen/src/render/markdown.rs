//! Markdown rendering of a [`Comparison`].

use super::{COMPACTION_NOTE, HEAP_SIZE, LATTE_VERSION, mib, param};
use crate::scenario::Comparison;
use std::fmt::Write as _;

pub fn render_markdown(comparison: &Comparison) -> String {
    let mut out = String::new();

    writeln!(
        out,
        "# Cassandra Latency: Memory-Resident vs Disk-Bound Dataset"
    )
    .unwrap();
    writeln!(out).unwrap();
    writeln!(
        out,
        "Comparison of Apache Cassandra read latency for the `{a}` and `{b}` scenarios, run under the \
same fixed container memory budget and differing only in total loaded dataset size.",
        a = comparison.a.label,
        b = comparison.b.label,
    )
    .unwrap();
    writeln!(out).unwrap();

    render_experiment_design(&mut out, comparison);
    render_dataset_vs_memory(&mut out, comparison);
    render_latency_distribution(&mut out, comparison);
    render_reproduction(&mut out, comparison);
    render_scope_and_limitations(&mut out, comparison);
    render_raw_data(&mut out, comparison);
    render_external_claims(&mut out);

    out
}

fn render_experiment_design(out: &mut String, comparison: &Comparison) {
    let a = &comparison.a;
    let b = &comparison.b;

    writeln!(out, "## Experiment Design").unwrap();
    writeln!(out).unwrap();
    writeln!(
        out,
        "This is a single-variable comparison: the only thing that differs between `{a_label}` and \
`{b_label}` is the total loaded dataset size, controlled by the `rows` and `blob_size` workload \
parameters below. Every other variable is identical:",
        a_label = a.label,
        b_label = b.label,
    )
    .unwrap();
    writeln!(out).unwrap();
    writeln!(out, "| Variable | Value |").unwrap();
    writeln!(out, "|---|---|").unwrap();
    writeln!(
        out,
        "| Container memory limit (`mem_limit`) | {} bytes ({:.1} MiB), identical for both scenarios |",
        a.mem_limit_bytes,
        mib(a.mem_limit_bytes)
    )
    .unwrap();
    if a.latency.config.cass_version == b.latency.config.cass_version {
        writeln!(
            out,
            "| Cassandra version | `{}` (both scenarios) |",
            a.latency.config.cass_version
        )
        .unwrap();
    } else {
        writeln!(
            out,
            "| Cassandra version | **mismatch**: `{a_label}` = `{a_ver}`, `{b_label}` = `{b_ver}` |",
            a_label = a.label,
            a_ver = a.latency.config.cass_version,
            b_label = b.label,
            b_ver = b.latency.config.cass_version,
        )
        .unwrap();
    }
    writeln!(
        out,
        "| Workload script and query shape | `{}` (both scenarios) |",
        a.latency.config.workload
    )
    .unwrap();
    writeln!(
        out,
        "| Cassandra JVM heap size (`MAX_HEAP_SIZE`) | `{HEAP_SIZE}` (both scenarios, see `docker-compose.yml`) |"
    )
    .unwrap();
    let ac = &a.latency.config;
    let bc = &b.latency.config;
    if ac.concurrency == bc.concurrency
        && ac.threads == bc.threads
        && ac.connections == bc.connections
    {
        writeln!(
            out,
            "| Client concurrency / connection count | {concurrency} in-flight requests ({threads} thread(s) x {connections} connection(s), `{consistency}` consistency), identical for both scenarios |",
            concurrency = ac.concurrency,
            threads = ac.threads,
            connections = ac.connections,
            consistency = ac.consistency,
        )
        .unwrap();
    } else {
        writeln!(
            out,
            "| Client concurrency / connection count | **mismatch**: `{a_label}` = {a_concurrency} in-flight ({a_threads}t x {a_connections}c), `{b_label}` = {b_concurrency} in-flight ({b_threads}t x {b_connections}c) |",
            a_label = a.label,
            a_concurrency = ac.concurrency,
            a_threads = ac.threads,
            a_connections = ac.connections,
            b_label = b.label,
            b_concurrency = bc.concurrency,
            b_threads = bc.threads,
            b_connections = bc.connections,
        )
        .unwrap();
    }
    writeln!(
        out,
        "| Run duration (configured) | {}s measured, {}s warmup (both scenarios) |",
        a.latency.config.run_duration_s, a.latency.config.warmup_duration_s
    )
    .unwrap();
    writeln!(out, "| Compaction state | {COMPACTION_NOTE} |").unwrap();
    writeln!(out).unwrap();

    writeln!(out, "The one variable that differs between the two runs:").unwrap();
    writeln!(out).unwrap();
    writeln!(out, "| Parameter | `{}` | `{}` |", a.label, b.label).unwrap();
    writeln!(out, "|---|---|---|").unwrap();
    writeln!(
        out,
        "| rows | {} | {} |",
        param(&a.latency.config.params, "rows"),
        param(&b.latency.config.params, "rows"),
    )
    .unwrap();
    writeln!(
        out,
        "| blob_size | {} | {} |",
        param(&a.latency.config.params, "blob_size"),
        param(&b.latency.config.params, "blob_size"),
    )
    .unwrap();
    writeln!(out).unwrap();
}

fn render_dataset_vs_memory(out: &mut String, comparison: &Comparison) {
    let a = &comparison.a;
    let b = &comparison.b;

    writeln!(out, "## Dataset Size vs. Memory Limit").unwrap();
    writeln!(out).unwrap();
    writeln!(
        out,
        "The ratio below is a measured number, not an assertion: it is the actual on-disk dataset \
size (via `du -sb` on the Cassandra data volume, an exact byte count) divided by the configured container `mem_limit`."
    )
    .unwrap();
    writeln!(out).unwrap();
    writeln!(
        out,
        "| Scenario | mem_limit (bytes) | Measured on-disk dataset size (bytes) | dataset size / mem_limit ratio |"
    )
    .unwrap();
    writeln!(out, "|---|---|---|---|").unwrap();
    for scenario in [a, b] {
        writeln!(
            out,
            "| `{label}` | {mem} ({mem_mib:.1} MiB) | {disk} ({disk_mib:.1} MiB) | {ratio:.4} |",
            label = scenario.label,
            mem = scenario.mem_limit_bytes,
            mem_mib = mib(scenario.mem_limit_bytes),
            disk = scenario.disk_usage_bytes,
            disk_mib = mib(scenario.disk_usage_bytes),
            ratio = scenario.dataset_to_mem_ratio(),
        )
        .unwrap();
    }
    writeln!(out).unwrap();
}

fn render_latency_distribution(out: &mut String, comparison: &Comparison) {
    let a = &comparison.a;
    let b = &comparison.b;

    writeln!(out, "## Latency Distribution").unwrap();
    writeln!(out).unwrap();
    writeln!(
        out,
        "Every latency number below is a percentile (p50, p90, p99, p99.9, max), reported alongside \
the request count and measured run duration for that run. The mean is included for context only and \
is never reported without these percentiles."
    )
    .unwrap();
    writeln!(out).unwrap();
    writeln!(
        out,
        "| Scenario | Request count | Run duration (measured, s) | mean (ms) | p50 (ms) | p90 (ms) | p99 (ms) | p99.9 (ms) | max (ms) |"
    )
    .unwrap();
    writeln!(out, "|---|---|---|---|---|---|---|---|---|").unwrap();
    for scenario in [a, b] {
        let get = |name: &str| {
            scenario
                .latency
                .percentiles
                .iter()
                .find(|p| p.name == name)
                .map(|p| p.ms)
                .unwrap_or(f64::NAN)
        };
        writeln!(
            out,
            "| `{label}` | {count} | {duration:.3} | {mean:.3} | {p50:.3} | {p90:.3} | {p99:.3} | {p999:.3} | {max:.3} |",
            label = scenario.label,
            count = scenario.latency.request_count,
            duration = scenario.latency.elapsed_time_s,
            mean = scenario.latency.mean_ms,
            p50 = get("p50"),
            p90 = get("p90"),
            p99 = get("p99"),
            p999 = get("p99.9"),
            max = get("max"),
        )
        .unwrap();
    }
    writeln!(out).unwrap();

    writeln!(out, "### Delta per Percentile ({} vs {})", a.label, b.label).unwrap();
    writeln!(out).unwrap();
    writeln!(
        out,
        "| Percentile | `{a_label}` (ms) | `{b_label}` (ms) | Difference (ms) | Ratio (`{b_label}`/`{a_label}`) |",
        a_label = a.label,
        b_label = b.label,
    )
    .unwrap();
    writeln!(out, "|---|---|---|---|---|").unwrap();
    for delta in &comparison.percentile_deltas {
        writeln!(
            out,
            "| {name} | {a_ms:.3} | {b_ms:.3} | {diff:+.3} | {ratio:.2}x |",
            name = delta.name,
            a_ms = delta.a_ms,
            b_ms = delta.b_ms,
            diff = delta.diff_ms,
            ratio = delta.ratio_b_over_a,
        )
        .unwrap();
    }
    writeln!(out).unwrap();
}

fn render_reproduction(out: &mut String, comparison: &Comparison) {
    let a = &comparison.a;
    let b = &comparison.b;

    writeln!(out, "## Reproduction").unwrap();
    writeln!(out).unwrap();
    writeln!(
        out,
        "These numbers can be regenerated from a clean checkout with latte pinned to version \
`{LATTE_VERSION}` (see `docker/latte.Dockerfile`):"
    )
    .unwrap();
    writeln!(out).unwrap();
    writeln!(out, "```bash").unwrap();
    writeln!(
        out,
        "git clone <this repository> && cd cassandra-cache-vs-disk-latency"
    )
    .unwrap();
    for scenario in [a, b] {
        writeln!(
            out,
            "./scripts/run_benchmark.sh {label} {rows} {blob_size} {duration}s {warmup}s",
            label = scenario.label,
            rows = param(&scenario.latency.config.params, "rows"),
            blob_size = param(&scenario.latency.config.params, "blob_size"),
            duration = scenario.latency.config.run_duration_s,
            warmup = scenario.latency.config.warmup_duration_s,
        )
        .unwrap();
    }
    writeln!(
        out,
        "report-gen --mem-limit-bytes {mem_limit} --out-dir reports \\",
        mem_limit = a.mem_limit_bytes,
    )
    .unwrap();
    writeln!(
        out,
        "  {a_label} reports/raw/{a_label}.json reports/raw/{a_label}.disk-usage.txt \\",
        a_label = a.label,
    )
    .unwrap();
    writeln!(
        out,
        "  {b_label} reports/raw/{b_label}.json reports/raw/{b_label}.disk-usage.txt",
        b_label = b.label,
    )
    .unwrap();
    writeln!(out, "```").unwrap();
    writeln!(out).unwrap();
    writeln!(
        out,
        "- Workload file: `{}` (`workloads/latency.rn` in this repository).",
        a.latency.config.workload
    )
    .unwrap();
    writeln!(
        out,
        "- Parameters: `rows` and `blob_size` as listed in [Experiment Design](#experiment-design)."
    )
    .unwrap();
    writeln!(
        out,
        "- Client concurrency: `-c {connections} -t {threads} -p {concurrency}` (connections, threads, in-flight requests), hard-coded identically for both scenarios inside `scripts/run_benchmark.sh`, not passed on this command line.",
        connections = a.latency.config.connections,
        threads = a.latency.config.threads,
        concurrency = a.latency.config.concurrency,
    )
    .unwrap();
    writeln!(
        out,
        "- Warmup / measured duration: {}s / {}s (both scenarios).",
        a.latency.config.warmup_duration_s, a.latency.config.run_duration_s
    )
    .unwrap();
    writeln!(out).unwrap();
}

fn render_scope_and_limitations(out: &mut String, comparison: &Comparison) {
    let a = &comparison.a;
    let b = &comparison.b;

    writeln!(out, "## Scope and Limitations").unwrap();
    writeln!(out).unwrap();
    writeln!(out, "This report does **not** show:").unwrap();
    writeln!(out).unwrap();
    writeln!(
        out,
        "- Replication or consistency-level effects: a single Cassandra node is used, with `SimpleStrategy` and replication factor 1."
    )
    .unwrap();
    writeln!(
        out,
        "- Real network latency: all traffic between latte and Cassandra goes over loopback / local Docker networking, not a real network."
    )
    .unwrap();
    writeln!(
        out,
        "- A Cassandra-internal setting: the OS page cache that backs the \"resident\" scenario's speed is a host-wide resource shared with every other process on the machine running the benchmark, not something Cassandra itself manages or guarantees."
    )
    .unwrap();
    match (a.latency.config.rate, b.latency.config.rate) {
        (None, None) => {
            writeln!(
                out,
                "- A single isolated request's latency under no contention: both scenarios run with a fixed client concurrency and no `-r` rate limit (a closed-loop, concurrency-bound measurement), so every reported latency number includes time spent waiting for a concurrency slot, not just the time Cassandra itself took to serve the request."
            )
            .unwrap();
        }
        (Some(ra), Some(rb)) if ra == rb => {
            writeln!(
                out,
                "- A closed-loop measurement: both scenarios instead run open-loop with `-r {ra}` (requests arrive on a fixed {ra} req/s schedule regardless of server response time, both scenarios), so reported latency is not entangled with the `throughput x mean_latency ~= concurrency` queueing identity that a closed-loop (no `-r`) run would show."
            )
            .unwrap();
        }
        (ra, rb) => {
            writeln!(
                out,
                "- A single consistent measurement mode: **mismatch**: `{a_label}` rate = {a_rate}, `{b_label}` rate = {b_rate} (`None` means closed-loop, a number means open-loop at that req/s) -- the two scenarios are not directly comparable until this is fixed.",
                a_label = a.label,
                a_rate = ra.map_or("None (closed-loop)".to_string(), |r| format!("Some({r}) req/s (open-loop)")),
                b_label = b.label,
                b_rate = rb.map_or("None (closed-loop)".to_string(), |r| format!("Some({r}) req/s (open-loop)")),
            )
            .unwrap();
        }
    }
    writeln!(out).unwrap();
}

fn render_raw_data(out: &mut String, comparison: &Comparison) {
    let a = &comparison.a;
    let b = &comparison.b;

    writeln!(out, "## Raw Data").unwrap();
    writeln!(out).unwrap();
    for scenario in [a, b] {
        writeln!(
            out,
            "- `{label}`: raw latte JSON report at `reports/raw/{label}.json`, disk usage snapshot at `reports/raw/{label}.disk-usage.txt`.",
            label = scenario.label,
        )
        .unwrap();
    }
    writeln!(out).unwrap();
    writeln!(
        out,
        "Every number in this report can be traced back to these committed raw files."
    )
    .unwrap();
    writeln!(out).unwrap();
}

fn render_external_claims(out: &mut String) {
    writeln!(out, "## External Tool Claims").unwrap();
    writeln!(out).unwrap();
    writeln!(
        out,
        "This report does not repeat or endorse any performance claims that latte makes about itself \
in its own documentation (for example, comparisons against other benchmarking tools). If such a claim \
is ever quoted here, it must be explicitly labeled as latte's own, **unverified by this repository**, \
claim — never presented as something this repository measured."
    )
    .unwrap();
    writeln!(out).unwrap();
}
