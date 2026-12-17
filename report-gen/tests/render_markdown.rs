use report_gen::latte::parse_latte_report;
use report_gen::render::render_markdown;
use report_gen::scenario::{Comparison, ScenarioReport};
use std::fs;

const MEM_LIMIT_BYTES: u64 = 1024 * 1024 * 1024;

fn load_scenario(label: &str, json_fixture: &str, disk_usage_fixture: &str) -> ScenarioReport {
    let json = fs::read_to_string(format!("tests/fixtures/{json_fixture}")).unwrap();
    let disk_usage_text =
        fs::read_to_string(format!("tests/fixtures/{disk_usage_fixture}")).unwrap();
    let disk_usage_bytes = report_gen::disk_usage::parse_disk_usage(&disk_usage_text).unwrap();
    let latency = parse_latte_report(&json).unwrap();
    ScenarioReport {
        label: label.to_string(),
        mem_limit_bytes: MEM_LIMIT_BYTES,
        disk_usage_bytes,
        latency,
    }
}

fn sample_comparison() -> Comparison {
    let resident = load_scenario(
        "resident",
        "resident-sample.json",
        "resident-sample.disk-usage.txt",
    );
    let disk_bound = load_scenario(
        "disk-bound",
        "disk-bound-sample.json",
        "disk-bound-sample.disk-usage.txt",
    );
    Comparison::new(resident, disk_bound).unwrap()
}

#[test]
fn reports_all_five_required_percentiles() {
    let md = render_markdown(&sample_comparison());
    for label in ["p50", "p90", "p99", "p99.9", "max"] {
        assert!(
            md.contains(label),
            "missing percentile label {label:?} in:\n{md}"
        );
    }
}

#[test]
fn reports_request_count_and_run_duration_alongside_percentiles() {
    let md = render_markdown(&sample_comparison());
    assert!(md.contains("934626"), "missing resident request count");
    assert!(md.contains("58210"), "missing disk-bound request count");
    assert!(md.to_lowercase().contains("duration"));
}

#[test]
fn states_measured_dataset_to_mem_ratio_as_a_number_per_scenario() {
    let comparison = sample_comparison();
    let md = render_markdown(&comparison);

    let a_ratio = format!("{:.4}", comparison.a.dataset_to_mem_ratio());
    let b_ratio = format!("{:.4}", comparison.b.dataset_to_mem_ratio());
    assert!(
        md.contains(&a_ratio),
        "missing resident ratio {a_ratio} in:\n{md}"
    );
    assert!(
        md.contains(&b_ratio),
        "missing disk-bound ratio {b_ratio} in:\n{md}"
    );
    assert!(md.to_lowercase().contains("ratio"));
}

#[test]
fn states_fixed_variables_identical_between_scenarios() {
    let md = render_markdown(&sample_comparison());
    let lower = md.to_lowercase();
    assert!(lower.contains("mem_limit") || lower.contains("memory limit"));
    assert!(lower.contains("cassandra") && lower.contains("version"));
    assert!(lower.contains("workload"));
    assert!(lower.contains("concurrency") || lower.contains("connection"));
    assert!(md.contains("rows"));
    assert!(md.contains("blob_size"));
}

#[test]
fn has_a_reproduction_section_with_pinned_latte_version_and_workload_path() {
    let md = render_markdown(&sample_comparison());
    assert!(md.to_lowercase().contains("## reproduction"));
    assert!(md.contains("latte"));
    assert!(md.contains("0.29.0"));
    assert!(md.contains("/workloads/latency.rn"));
    assert!(md.contains("rows"));
    assert!(md.contains("blob_size"));
}

#[test]
fn has_a_scope_and_limitations_section_covering_node_network_and_page_cache() {
    let md = render_markdown(&sample_comparison());
    let lower = md.to_lowercase();
    assert!(lower.contains("## scope") || lower.contains("## limitations"));
    assert!(lower.contains("single") && lower.contains("node"));
    assert!(lower.contains("loopback") || lower.contains("local docker"));
    assert!(lower.contains("page cache"));
}

#[test]
fn points_to_raw_json_under_reports_raw() {
    let md = render_markdown(&sample_comparison());
    assert!(md.contains("reports/raw/resident.json"));
    assert!(md.contains("reports/raw/disk-bound.json"));
}

#[test]
fn labels_any_latte_marketing_claim_as_unverified() {
    let md = render_markdown(&sample_comparison());
    let lower = md.to_lowercase();
    assert!(lower.contains("unverified"));
    assert!(lower.contains("latte"));
}
