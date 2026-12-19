//! Self-contained HTML rendering of a [`Comparison`] (inline CSS, inline SVG chart,
//! no external JS/CSS, no CDN links).

use super::{COMPACTION_NOTE, HEAP_SIZE, param};
use crate::scenario::Comparison;
use std::fmt::Write as _;

pub fn render_html(comparison: &Comparison) -> String {
    let mut out = String::new();

    writeln!(out, "<!doctype html>").unwrap();
    writeln!(out, "<html lang=\"en\">").unwrap();
    writeln!(out, "<head>").unwrap();
    writeln!(out, "<meta charset=\"utf-8\">").unwrap();
    writeln!(
        out,
        "<title>Cassandra Latency: {} vs {}</title>",
        escape(&comparison.a.label),
        escape(&comparison.b.label)
    )
    .unwrap();
    writeln!(out, "<style>{}</style>", STYLE).unwrap();
    writeln!(out, "</head>").unwrap();
    writeln!(out, "<body>").unwrap();

    writeln!(
        out,
        "<h1>Cassandra Latency: Memory-Resident vs Disk-Bound Dataset</h1>"
    )
    .unwrap();
    writeln!(
        out,
        "<p>Comparison of Apache Cassandra read latency for the <code>{a}</code> and <code>{b}</code> \
scenarios, run under the same fixed container memory budget and differing only in total loaded \
dataset size.</p>",
        a = escape(&comparison.a.label),
        b = escape(&comparison.b.label),
    )
    .unwrap();

    render_experiment_design(&mut out, comparison);
    render_dataset_vs_memory(&mut out, comparison);
    render_latency_distribution(&mut out, comparison);
    render_percentile_chart(&mut out, comparison);
    render_reproduction(&mut out, comparison);
    render_scope_and_limitations(&mut out, comparison);
    render_raw_data(&mut out, comparison);
    render_external_claims(&mut out);

    writeln!(out, "</body>").unwrap();
    writeln!(out, "</html>").unwrap();

    out
}

const STYLE: &str = r#"
  :root { color-scheme: light dark; }
  body { font-family: system-ui, -apple-system, sans-serif; max-width: 900px; margin: 2rem auto; padding: 0 1rem; line-height: 1.5; }
  table { border-collapse: collapse; width: 100%; margin: 1rem 0; }
  th, td { border: 1px solid #8884; padding: 0.4rem 0.6rem; text-align: left; }
  th { background: #8882; }
  code { font-family: ui-monospace, monospace; }
  h2 { border-bottom: 1px solid #8884; padding-bottom: 0.25rem; margin-top: 2rem; }
  .chart-legend { display: flex; gap: 1.5rem; margin-bottom: 0.5rem; }
  .chart-legend span { display: inline-flex; align-items: center; gap: 0.4rem; }
  .swatch { width: 0.9rem; height: 0.9rem; display: inline-block; border-radius: 2px; }
"#;

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn render_experiment_design(out: &mut String, comparison: &Comparison) {
    let a = &comparison.a;
    let b = &comparison.b;

    writeln!(out, "<h2 id=\"experiment-design\">Experiment Design</h2>").unwrap();
    writeln!(
        out,
        "<p>This is a single-variable comparison: the only thing that differs between \
<code>{a_label}</code> and <code>{b_label}</code> is the total loaded dataset size, controlled by \
the <code>rows</code> and <code>blob_size</code> workload parameters below. Every other variable is \
identical:</p>",
        a_label = escape(&a.label),
        b_label = escape(&b.label),
    )
    .unwrap();

    writeln!(out, "<table>").unwrap();
    writeln!(out, "<tr><th>Variable</th><th>Value</th></tr>").unwrap();
    writeln!(
        out,
        "<tr><td>Container memory limit (<code>mem_limit</code>)</td><td>{} bytes ({:.1} MiB), identical for both scenarios</td></tr>",
        a.mem_limit_bytes,
        super::mib(a.mem_limit_bytes)
    )
    .unwrap();
    if a.latency.config.cass_version == b.latency.config.cass_version {
        writeln!(
            out,
            "<tr><td>Cassandra version</td><td><code>{}</code> (both scenarios)</td></tr>",
            escape(&a.latency.config.cass_version)
        )
        .unwrap();
    } else {
        writeln!(
            out,
            "<tr><td>Cassandra version</td><td><strong>mismatch</strong>: {a_label}=<code>{a_ver}</code>, {b_label}=<code>{b_ver}</code></td></tr>",
            a_label = escape(&a.label),
            a_ver = escape(&a.latency.config.cass_version),
            b_label = escape(&b.label),
            b_ver = escape(&b.latency.config.cass_version),
        )
        .unwrap();
    }
    writeln!(
        out,
        "<tr><td>Workload script and query shape</td><td><code>{}</code> (both scenarios)</td></tr>",
        escape(&a.latency.config.workload)
    )
    .unwrap();
    writeln!(
        out,
        "<tr><td>Cassandra JVM heap size (<code>MAX_HEAP_SIZE</code>)</td><td><code>{HEAP_SIZE}</code> (both scenarios, see <code>docker-compose.yml</code>)</td></tr>"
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
            "<tr><td>Client concurrency / connection count</td><td>{concurrency} in-flight requests ({threads} thread(s) x {connections} connection(s), <code>{consistency}</code> consistency), identical for both scenarios</td></tr>",
            concurrency = ac.concurrency,
            threads = ac.threads,
            connections = ac.connections,
            consistency = escape(&ac.consistency),
        )
        .unwrap();
    } else {
        writeln!(
            out,
            "<tr><td>Client concurrency / connection count</td><td><strong>mismatch</strong>: {a_label}={a_concurrency} in-flight ({a_threads}t x {a_connections}c), {b_label}={b_concurrency} in-flight ({b_threads}t x {b_connections}c)</td></tr>",
            a_label = escape(&a.label),
            a_concurrency = ac.concurrency,
            a_threads = ac.threads,
            a_connections = ac.connections,
            b_label = escape(&b.label),
            b_concurrency = bc.concurrency,
            b_threads = bc.threads,
            b_connections = bc.connections,
        )
        .unwrap();
    }
    writeln!(
        out,
        "<tr><td>Run duration (configured)</td><td>{}s measured, {}s warmup (both scenarios)</td></tr>",
        a.latency.config.run_duration_s, a.latency.config.warmup_duration_s
    )
    .unwrap();
    writeln!(
        out,
        "<tr><td>Compaction state</td><td>{COMPACTION_NOTE}</td></tr>"
    )
    .unwrap();
    writeln!(out, "</table>").unwrap();

    writeln!(
        out,
        "<p>The one variable that differs between the two runs:</p>"
    )
    .unwrap();
    writeln!(out, "<table>").unwrap();
    writeln!(
        out,
        "<tr><th>Parameter</th><th>{}</th><th>{}</th></tr>",
        escape(&a.label),
        escape(&b.label)
    )
    .unwrap();
    writeln!(
        out,
        "<tr><td>rows</td><td>{}</td><td>{}</td></tr>",
        escape(param(&a.latency.config.params, "rows")),
        escape(param(&b.latency.config.params, "rows")),
    )
    .unwrap();
    writeln!(
        out,
        "<tr><td>blob_size</td><td>{}</td><td>{}</td></tr>",
        escape(param(&a.latency.config.params, "blob_size")),
        escape(param(&b.latency.config.params, "blob_size")),
    )
    .unwrap();
    writeln!(out, "</table>").unwrap();
}

fn render_dataset_vs_memory(out: &mut String, comparison: &Comparison) {
    writeln!(out, "<h2>Dataset Size vs. Memory Limit</h2>").unwrap();
    writeln!(
        out,
        "<p>The ratio below is a measured number, not an assertion: it is the actual on-disk dataset \
size (via <code>du -sb</code> on the Cassandra data volume, an exact byte count) divided by the \
configured container <code>mem_limit</code>.</p>"
    )
    .unwrap();
    writeln!(out, "<table>").unwrap();
    writeln!(
        out,
        "<tr><th>Scenario</th><th>mem_limit (bytes)</th><th>Measured on-disk dataset size (bytes)</th><th>dataset size / mem_limit ratio</th></tr>"
    )
    .unwrap();
    for scenario in [&comparison.a, &comparison.b] {
        writeln!(
            out,
            "<tr><td><code>{label}</code></td><td>{mem} ({mem_mib:.1} MiB)</td><td>{disk} ({disk_mib:.1} MiB)</td><td>{ratio:.4}</td></tr>",
            label = escape(&scenario.label),
            mem = scenario.mem_limit_bytes,
            mem_mib = super::mib(scenario.mem_limit_bytes),
            disk = scenario.disk_usage_bytes,
            disk_mib = super::mib(scenario.disk_usage_bytes),
            ratio = scenario.dataset_to_mem_ratio(),
        )
        .unwrap();
    }
    writeln!(out, "</table>").unwrap();
}

fn render_latency_distribution(out: &mut String, comparison: &Comparison) {
    let a = &comparison.a;
    let b = &comparison.b;

    writeln!(out, "<h2>Latency Distribution</h2>").unwrap();
    writeln!(
        out,
        "<p>Every latency number below is a percentile (p50, p90, p99, p99.9, max), reported alongside \
the request count and measured run duration for that run. The mean is included for context only and \
is never reported without these percentiles.</p>"
    )
    .unwrap();
    writeln!(out, "<table>").unwrap();
    writeln!(
        out,
        "<tr><th>Scenario</th><th>Request count</th><th>Run duration (measured, s)</th><th>mean (ms)</th><th>p50 (ms)</th><th>p90 (ms)</th><th>p99 (ms)</th><th>p99.9 (ms)</th><th>max (ms)</th></tr>"
    )
    .unwrap();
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
            "<tr><td><code>{label}</code></td><td>{count}</td><td>{duration:.3}</td><td>{mean:.3}</td><td>{p50:.3}</td><td>{p90:.3}</td><td>{p99:.3}</td><td>{p999:.3}</td><td>{max:.3}</td></tr>",
            label = escape(&scenario.label),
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
    writeln!(out, "</table>").unwrap();

    writeln!(
        out,
        "<h3>Delta per Percentile ({} vs {})</h3>",
        escape(&a.label),
        escape(&b.label)
    )
    .unwrap();
    writeln!(out, "<table>").unwrap();
    writeln!(
        out,
        "<tr><th>Percentile</th><th>{a_label} (ms)</th><th>{b_label} (ms)</th><th>Difference (ms)</th><th>Ratio ({b_label}/{a_label})</th></tr>",
        a_label = escape(&a.label),
        b_label = escape(&b.label),
    )
    .unwrap();
    for delta in &comparison.percentile_deltas {
        writeln!(
            out,
            "<tr><td>{name}</td><td>{a_ms:.3}</td><td>{b_ms:.3}</td><td>{diff:+.3}</td><td>{ratio:.2}x</td></tr>",
            name = delta.name,
            a_ms = delta.a_ms,
            b_ms = delta.b_ms,
            diff = delta.diff_ms,
            ratio = delta.ratio_b_over_a,
        )
        .unwrap();
    }
    writeln!(out, "</table>").unwrap();
}

/// A simple inline-SVG grouped bar chart comparing the two scenarios' percentile
/// latencies on a log10 scale (resident latencies are often 1-2 orders of
/// magnitude smaller than disk-bound ones, so a linear scale would make them
/// invisible).
fn render_percentile_chart(out: &mut String, comparison: &Comparison) {
    let a = &comparison.a;
    let b = &comparison.b;

    writeln!(out, "<h2>Percentile Comparison Chart</h2>").unwrap();
    writeln!(
        out,
        "<p>Bars use a log<sub>10</sub> scale on the vertical axis (latency in ms) so that both scenarios \
remain visible on the same chart; exact values are in the table above.</p>"
    )
    .unwrap();

    const WIDTH: f64 = 640.0;
    const HEIGHT: f64 = 320.0;
    const MARGIN_LEFT: f64 = 50.0;
    const MARGIN_BOTTOM: f64 = 40.0;
    const MARGIN_TOP: f64 = 20.0;
    const PLOT_HEIGHT: f64 = HEIGHT - MARGIN_TOP - MARGIN_BOTTOM;

    let max_ms = comparison
        .percentile_deltas
        .iter()
        .flat_map(|d| [d.a_ms, d.b_ms])
        .fold(1.0_f64, f64::max);
    let log_max = max_ms.max(1.0).log10().max(1.0);

    let group_count = comparison.percentile_deltas.len().max(1) as f64;
    let plot_width = WIDTH - MARGIN_LEFT - 10.0;
    let group_width = plot_width / group_count;
    let bar_width = group_width / 2.0 * 0.7;

    let bar_height = |ms: f64| -> f64 {
        let v = ms.max(0.01).log10().max(0.0);
        (v / log_max) * PLOT_HEIGHT
    };

    writeln!(
        out,
        "<svg viewBox=\"0 0 {WIDTH} {HEIGHT}\" width=\"{WIDTH}\" height=\"{HEIGHT}\" role=\"img\" aria-label=\"Percentile latency comparison, log scale\">"
    )
    .unwrap();

    writeln!(
        out,
        "<line x1=\"{x0}\" y1=\"{y0}\" x2=\"{x1}\" y2=\"{y0}\" stroke=\"currentColor\" opacity=\"0.5\" />",
        x0 = MARGIN_LEFT,
        y0 = HEIGHT - MARGIN_BOTTOM,
        x1 = WIDTH - 10.0,
    )
    .unwrap();

    for (i, delta) in comparison.percentile_deltas.iter().enumerate() {
        let group_x = MARGIN_LEFT + group_width * i as f64;
        let a_h = bar_height(delta.a_ms);
        let b_h = bar_height(delta.b_ms);
        let baseline = HEIGHT - MARGIN_BOTTOM;

        writeln!(
            out,
            "<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{w:.1}\" height=\"{h:.1}\" fill=\"#4a7fd6\"><title>{label} {name}: {ms:.3} ms</title></rect>",
            x = group_x + group_width * 0.15,
            y = baseline - a_h,
            w = bar_width,
            h = a_h,
            label = escape(&a.label),
            name = delta.name,
            ms = delta.a_ms,
        )
        .unwrap();
        writeln!(
            out,
            "<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{w:.1}\" height=\"{h:.1}\" fill=\"#d6734a\"><title>{label} {name}: {ms:.3} ms</title></rect>",
            x = group_x + group_width * 0.15 + bar_width + 4.0,
            y = baseline - b_h,
            w = bar_width,
            h = b_h,
            label = escape(&b.label),
            name = delta.name,
            ms = delta.b_ms,
        )
        .unwrap();
        writeln!(
            out,
            "<text x=\"{x:.1}\" y=\"{y:.1}\" font-size=\"12\" text-anchor=\"middle\">{name}</text>",
            x = group_x + group_width / 2.0,
            y = baseline + 16.0,
            name = delta.name,
        )
        .unwrap();
    }

    writeln!(out, "</svg>").unwrap();

    writeln!(out, "<div class=\"chart-legend\">").unwrap();
    writeln!(
        out,
        "<span><span class=\"swatch\" style=\"background:#4a7fd6\"></span>{}</span>",
        escape(&a.label)
    )
    .unwrap();
    writeln!(
        out,
        "<span><span class=\"swatch\" style=\"background:#d6734a\"></span>{}</span>",
        escape(&b.label)
    )
    .unwrap();
    writeln!(out, "</div>").unwrap();
}

fn render_reproduction(out: &mut String, comparison: &Comparison) {
    let a = &comparison.a;
    let b = &comparison.b;

    writeln!(out, "<h2 id=\"reproduction\">Reproduction</h2>").unwrap();
    writeln!(
        out,
        "<p>These numbers can be regenerated from a clean checkout with latte pinned to version \
<code>{}</code> (see <code>docker/latte.Dockerfile</code>):</p>",
        super::LATTE_VERSION
    )
    .unwrap();
    writeln!(
        out,
        "<pre><code>git clone &lt;this repository&gt; &amp;&amp; cd cassandra-cache-vs-disk-latency\n"
    )
    .unwrap();
    for scenario in [a, b] {
        writeln!(
            out,
            "./scripts/run_benchmark.sh {label} {rows} {blob_size} {duration}s {warmup}s",
            label = escape(&scenario.label),
            rows = escape(param(&scenario.latency.config.params, "rows")),
            blob_size = escape(param(&scenario.latency.config.params, "blob_size")),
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
        a_label = escape(&a.label),
    )
    .unwrap();
    writeln!(
        out,
        "  {b_label} reports/raw/{b_label}.json reports/raw/{b_label}.disk-usage.txt",
        b_label = escape(&b.label),
    )
    .unwrap();
    writeln!(out, "</code></pre>").unwrap();
    writeln!(
        out,
        "<ul><li>Workload file: <code>{}</code> (<code>workloads/latency.rn</code> in this repository).</li>",
        escape(&a.latency.config.workload)
    )
    .unwrap();
    writeln!(
        out,
        "<li>Parameters: <code>rows</code> and <code>blob_size</code> as listed in <a href=\"#experiment-design\">Experiment Design</a>.</li>"
    )
    .unwrap();
    writeln!(
        out,
        "<li>Client concurrency: <code>-c {connections} -t {threads} -p {concurrency}</code> (connections, threads, in-flight requests), hard-coded identically for both scenarios inside <code>scripts/run_benchmark.sh</code>, not passed on this command line.</li>",
        connections = a.latency.config.connections,
        threads = a.latency.config.threads,
        concurrency = a.latency.config.concurrency,
    )
    .unwrap();
    writeln!(
        out,
        "<li>Warmup / measured duration: {}s / {}s (both scenarios).</li></ul>",
        a.latency.config.warmup_duration_s, a.latency.config.run_duration_s
    )
    .unwrap();
}

fn render_scope_and_limitations(out: &mut String, comparison: &Comparison) {
    let a = &comparison.a;
    let b = &comparison.b;

    writeln!(out, "<h2>Scope and Limitations</h2>").unwrap();
    writeln!(out, "<p>This report does <strong>not</strong> show:</p>").unwrap();
    writeln!(out, "<ul>").unwrap();
    writeln!(
        out,
        "<li>Replication or consistency-level effects: a single Cassandra node is used, with <code>SimpleStrategy</code> and replication factor 1.</li>"
    )
    .unwrap();
    writeln!(
        out,
        "<li>Real network latency: all traffic between latte and Cassandra goes over loopback / local Docker networking, not a real network.</li>"
    )
    .unwrap();
    writeln!(
        out,
        "<li>A Cassandra-internal setting: the OS page cache that backs the \"resident\" scenario's speed is a host-wide resource shared with every other process on the machine running the benchmark, not something Cassandra itself manages or guarantees.</li>"
    )
    .unwrap();
    match (a.latency.config.rate, b.latency.config.rate) {
        (None, None) => {
            writeln!(
                out,
                "<li>A single isolated request's latency under no contention: both scenarios run with a fixed client concurrency and no <code>-r</code> rate limit (a closed-loop, concurrency-bound measurement), so every reported latency number includes time spent waiting for a concurrency slot, not just the time Cassandra itself took to serve the request.</li>"
            )
            .unwrap();
        }
        (Some(ra), Some(rb)) if ra == rb => {
            writeln!(
                out,
                "<li>A closed-loop measurement: both scenarios instead run open-loop with <code>-r {ra}</code> (requests arrive on a fixed {ra} req/s schedule regardless of server response time, both scenarios), so reported latency is not entangled with the <code>throughput x mean_latency ~= concurrency</code> queueing identity that a closed-loop (no <code>-r</code>) run would show.</li>"
            )
            .unwrap();
        }
        (ra, rb) => {
            writeln!(
                out,
                "<li>A single consistent measurement mode: <strong>mismatch</strong>: {a_label} rate = {a_rate}, {b_label} rate = {b_rate} (no value means closed-loop, a number means open-loop at that req/s) -- the two scenarios are not directly comparable until this is fixed.</li>",
                a_label = escape(&a.label),
                a_rate = ra.map_or("none (closed-loop)".to_string(), |r| format!("{r} req/s (open-loop)")),
                b_label = escape(&b.label),
                b_rate = rb.map_or("none (closed-loop)".to_string(), |r| format!("{r} req/s (open-loop)")),
            )
            .unwrap();
        }
    }
    writeln!(out, "</ul>").unwrap();
}

fn render_raw_data(out: &mut String, comparison: &Comparison) {
    writeln!(out, "<h2>Raw Data</h2>").unwrap();
    writeln!(out, "<ul>").unwrap();
    for scenario in [&comparison.a, &comparison.b] {
        writeln!(
            out,
            "<li><code>{label}</code>: raw latte JSON report at <code>reports/raw/{label}.json</code>, disk usage snapshot at <code>reports/raw/{label}.disk-usage.txt</code>.</li>",
            label = escape(&scenario.label),
        )
        .unwrap();
    }
    writeln!(out, "</ul>").unwrap();
    writeln!(
        out,
        "<p>Every number in this report can be traced back to these committed raw files.</p>"
    )
    .unwrap();
}

fn render_external_claims(out: &mut String) {
    writeln!(out, "<h2>External Tool Claims</h2>").unwrap();
    writeln!(
        out,
        "<p>This report does not repeat or endorse any performance claims that latte makes about \
itself in its own documentation (for example, comparisons against other benchmarking tools). If such \
a claim is ever quoted here, it must be explicitly labeled as latte's own, <strong>unverified by this \
repository</strong>, claim — never presented as something this repository measured.</p>"
    )
    .unwrap();
}
