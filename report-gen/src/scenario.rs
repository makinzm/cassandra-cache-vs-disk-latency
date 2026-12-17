//! A single benchmark scenario's measured results, and the comparison between two.

use crate::latte::LatteReport;
use anyhow::{Result, anyhow};

#[derive(Debug, Clone, PartialEq)]
pub struct ScenarioReport {
    pub label: String,
    pub mem_limit_bytes: u64,
    pub disk_usage_bytes: u64,
    pub latency: LatteReport,
}

impl ScenarioReport {
    /// Measured on-disk dataset size as a fraction of the configured container
    /// memory limit. Below 1.0 means the dataset could plausibly fit in memory;
    /// above 1.0 means it structurally cannot.
    pub fn dataset_to_mem_ratio(&self) -> f64 {
        self.disk_usage_bytes as f64 / self.mem_limit_bytes as f64
    }
}

/// The resident-vs-disk-bound delta for one percentile, compared across the two
/// scenarios passed to [`Comparison::new`] (`a` first, `b` second).
#[derive(Debug, Clone, PartialEq)]
pub struct PercentileDelta {
    pub name: &'static str,
    pub a_ms: f64,
    pub b_ms: f64,
    pub diff_ms: f64,
    pub ratio_b_over_a: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Comparison {
    pub a: ScenarioReport,
    pub b: ScenarioReport,
    pub percentile_deltas: Vec<PercentileDelta>,
}

impl Comparison {
    /// Builds a comparison between two scenario reports. Percentiles are matched
    /// by `name` (not by position), so this does not depend on both scenarios'
    /// `percentiles` vectors being in the same order.
    pub fn new(a: ScenarioReport, b: ScenarioReport) -> Result<Self> {
        let mut percentile_deltas = Vec::with_capacity(a.latency.percentiles.len());
        for pa in &a.latency.percentiles {
            let pb = b
                .latency
                .percentiles
                .iter()
                .find(|p| p.name == pa.name)
                .ok_or_else(|| {
                    anyhow!(
                        "scenario `{}` has percentile `{}` but scenario `{}` does not",
                        a.label,
                        pa.name,
                        b.label
                    )
                })?;
            percentile_deltas.push(PercentileDelta {
                name: pa.name,
                a_ms: pa.ms,
                b_ms: pb.ms,
                diff_ms: pb.ms - pa.ms,
                ratio_b_over_a: pb.ms / pa.ms,
            });
        }

        Ok(Comparison {
            a,
            b,
            percentile_deltas,
        })
    }
}
