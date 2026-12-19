//! Parses the raw JSON report produced by `latte run -o <file>.json`.
//!
//! Only the fields this report needs are modeled; everything else in the real
//! schema (connection settings, cpu_time_s, the histogram blob, ...) is ignored
//! rather than rejected, since latte may add fields in future versions.

use anyhow::{Context, Result, anyhow};
use serde::Deserialize;

/// The five percentiles this report compares, in display order.
const TARGET_PERCENTILES: [(&str, f64); 5] = [
    ("p50", 50.0),
    ("p90", 90.0),
    ("p99", 99.0),
    ("p99.9", 99.9),
    ("max", 100.0),
];

#[derive(Debug, Clone, PartialEq)]
pub struct PercentilePoint {
    pub name: &'static str,
    pub ms: f64,
}

/// Fixed experimental configuration pulled from a single run's `conf` block.
#[derive(Debug, Clone, PartialEq)]
pub struct RunConfig {
    pub cass_version: String,
    pub workload: String,
    pub run_duration_s: f64,
    pub warmup_duration_s: f64,
    pub tags: Vec<String>,
    pub params: Vec<(String, String)>,
    pub threads: u64,
    pub concurrency: u64,
    pub connections: u64,
    pub consistency: String,
    /// `None` means closed-loop (no `-r` rate limit): latte issues requests as fast as
    /// it can while keeping `concurrency` in flight. `Some(rate)` means open-loop:
    /// requests arrive on a fixed `rate`-req/s schedule regardless of server response
    /// time. Absent from older raw JSON (before this benchmark used `-r`), which is
    /// treated the same as an explicit `null` -- closed-loop.
    pub rate: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LatteReport {
    pub elapsed_time_s: f64,
    pub request_count: u64,
    pub error_count: u64,
    pub mean_ms: f64,
    pub percentiles: Vec<PercentilePoint>,
    pub config: RunConfig,
}

#[derive(Debug, Deserialize)]
struct RawReport {
    conf: RawConf,
    percentiles: Vec<f64>,
    result: RawResult,
}

#[derive(Debug, Deserialize)]
struct RawConf {
    run_duration: serde_json::Value,
    warmup_duration: serde_json::Value,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    params: Vec<(String, String)>,
    workload: String,
    cass_version: String,
    threads: u64,
    concurrency: u64,
    connection: RawConnection,
    #[serde(default)]
    rate: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct RawConnection {
    count: u64,
    consistency: String,
}

#[derive(Debug, Deserialize)]
struct RawResult {
    elapsed_time_s: f64,
    request_count: u64,
    #[serde(default)]
    error_count: u64,
    cycle_latency: RawCycleLatency,
}

#[derive(Debug, Deserialize)]
struct RawCycleLatency {
    mean: RawStat,
    percentiles: Vec<RawStat>,
}

#[derive(Debug, Deserialize)]
struct RawStat {
    value: f64,
}

/// Parses a latte `{"Time": {"secs": .., "nanos": ..}}` duration into seconds.
///
/// latte can in principle express a duration as a fixed call count instead of
/// wall-clock time, but this report only ever drives latte with `-d`/`-w` given
/// as time strings, so only the `Time` variant is supported here.
fn duration_seconds(value: &serde_json::Value, field_name: &str) -> Result<f64> {
    let time = value.get("Time").ok_or_else(|| {
        anyhow!(
            "unsupported duration format for {field_name}: expected a \"Time\" variant, got {value}"
        )
    })?;
    let secs = time
        .get("secs")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| anyhow!("missing \"secs\" in {field_name}"))?;
    let nanos = time.get("nanos").and_then(|v| v.as_u64()).unwrap_or(0);
    Ok(secs as f64 + nanos as f64 / 1_000_000_000.0)
}

/// Parses a latte `run -o <file>.json` report, extracting only the latency
/// metrics and run configuration this comparison report needs.
pub fn parse_latte_report(json_str: &str) -> Result<LatteReport> {
    let raw: RawReport =
        serde_json::from_str(json_str).context("failed to parse latte JSON report")?;

    if raw.percentiles.len() != raw.result.cycle_latency.percentiles.len() {
        return Err(anyhow!(
            "percentile labels ({}) and percentile values ({}) have mismatched lengths",
            raw.percentiles.len(),
            raw.result.cycle_latency.percentiles.len()
        ));
    }

    let mut percentiles = Vec::with_capacity(TARGET_PERCENTILES.len());
    for (name, target) in TARGET_PERCENTILES {
        let idx = raw
            .percentiles
            .iter()
            .position(|label| (label - target).abs() < 1e-9)
            .ok_or_else(|| {
                anyhow!("percentile label {target} not found in latte report's percentile list")
            })?;
        let stat = &raw.result.cycle_latency.percentiles[idx];
        percentiles.push(PercentilePoint {
            name,
            ms: stat.value,
        });
    }

    let config = RunConfig {
        cass_version: raw.conf.cass_version,
        workload: raw.conf.workload,
        run_duration_s: duration_seconds(&raw.conf.run_duration, "conf.run_duration")?,
        warmup_duration_s: duration_seconds(&raw.conf.warmup_duration, "conf.warmup_duration")?,
        tags: raw.conf.tags,
        params: raw.conf.params,
        threads: raw.conf.threads,
        concurrency: raw.conf.concurrency,
        connections: raw.conf.connection.count,
        consistency: raw.conf.connection.consistency,
        rate: raw.conf.rate,
    };

    Ok(LatteReport {
        elapsed_time_s: raw.result.elapsed_time_s,
        request_count: raw.result.request_count,
        error_count: raw.result.error_count,
        mean_ms: raw.result.cycle_latency.mean.value,
        percentiles,
        config,
    })
}
