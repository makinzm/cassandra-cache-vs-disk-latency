use report_gen::latte::parse_latte_report;
use report_gen::scenario::{Comparison, ScenarioReport};
use std::fs;

fn load_scenario(
    label: &str,
    json_fixture: &str,
    disk_usage_bytes: u64,
    mem_limit_bytes: u64,
) -> ScenarioReport {
    let json = fs::read_to_string(format!("tests/fixtures/{json_fixture}")).unwrap();
    let latency = parse_latte_report(&json).unwrap();
    ScenarioReport {
        label: label.to_string(),
        mem_limit_bytes,
        disk_usage_bytes,
        latency,
    }
}

const MEM_LIMIT_BYTES: u64 = 1024 * 1024 * 1024; // 1 GiB, matches both fixtures' shared budget.

#[test]
fn dataset_to_mem_ratio_is_disk_usage_over_mem_limit() {
    let resident = load_scenario(
        "resident",
        "resident-sample.json",
        212 * 1024 * 1024,
        MEM_LIMIT_BYTES,
    );
    let expected = (212 * 1024 * 1024) as f64 / MEM_LIMIT_BYTES as f64;
    assert!((resident.dataset_to_mem_ratio() - expected).abs() < 1e-9);
}

#[test]
fn comparison_pairs_percentiles_by_matching_name() {
    let resident = load_scenario(
        "resident",
        "resident-sample.json",
        212 * 1024 * 1024,
        MEM_LIMIT_BYTES,
    );
    let disk_bound = load_scenario(
        "disk-bound",
        "disk-bound-sample.json",
        (3.2 * 1024.0 * 1024.0 * 1024.0) as u64,
        MEM_LIMIT_BYTES,
    );

    let comparison = Comparison::new(resident, disk_bound);
    let names: Vec<&str> = comparison
        .percentile_deltas
        .iter()
        .map(|d| d.name)
        .collect();
    assert_eq!(names, vec!["p50", "p90", "p99", "p99.9", "max"]);
}

#[test]
fn comparison_computes_ratio_and_absolute_difference_per_percentile() {
    let resident = load_scenario(
        "resident",
        "resident-sample.json",
        212 * 1024 * 1024,
        MEM_LIMIT_BYTES,
    );
    let disk_bound = load_scenario(
        "disk-bound",
        "disk-bound-sample.json",
        (3.2 * 1024.0 * 1024.0 * 1024.0) as u64,
        MEM_LIMIT_BYTES,
    );

    let comparison = Comparison::new(resident, disk_bound);
    let p50 = comparison
        .percentile_deltas
        .iter()
        .find(|d| d.name == "p50")
        .unwrap();

    // resident p50 = 1.137663 ms, disk-bound p50 = 12.3 ms (from the fixtures).
    assert!((p50.a_ms - 1.137663).abs() < 1e-9);
    assert!((p50.b_ms - 12.3).abs() < 1e-9);
    assert!((p50.diff_ms - (12.3 - 1.137663)).abs() < 1e-9);
    assert!((p50.ratio_b_over_a - (12.3 / 1.137663)).abs() < 1e-6);
}

#[test]
fn comparison_retains_both_scenario_reports() {
    let resident = load_scenario(
        "resident",
        "resident-sample.json",
        212 * 1024 * 1024,
        MEM_LIMIT_BYTES,
    );
    let disk_bound = load_scenario(
        "disk-bound",
        "disk-bound-sample.json",
        (3.2 * 1024.0 * 1024.0 * 1024.0) as u64,
        MEM_LIMIT_BYTES,
    );

    let comparison = Comparison::new(resident, disk_bound);
    assert_eq!(comparison.a.label, "resident");
    assert_eq!(comparison.b.label, "disk-bound");
}
