use report_gen::latte::parse_latte_report;
use report_gen::render::render_html;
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
fn is_a_self_contained_html_document_with_no_external_resources() {
    let html = render_html(&sample_comparison());
    assert!(html.starts_with("<!doctype html>"));
    assert!(html.contains("<html"));
    assert!(html.contains("</html>"));
    assert!(!html.to_lowercase().contains("http://"));
    assert!(!html.to_lowercase().contains("https://"));
    assert!(!html.to_lowercase().contains("<script"));
    assert!(!html.to_lowercase().contains("cdn"));
}

#[test]
fn has_inline_style_not_a_linked_stylesheet() {
    let html = render_html(&sample_comparison());
    assert!(html.contains("<style>"));
    assert!(!html.contains("<link"));
}

#[test]
fn has_an_inline_svg_chart() {
    let html = render_html(&sample_comparison());
    assert!(html.contains("<svg"));
    assert!(html.contains("</svg>"));
    assert!(html.contains("<rect"));
}

#[test]
fn reports_all_five_required_percentiles() {
    let html = render_html(&sample_comparison());
    for label in ["p50", "p90", "p99", "p99.9", "max"] {
        assert!(html.contains(label), "missing percentile label {label:?}");
    }
}

#[test]
fn states_measured_dataset_to_mem_ratio_as_a_number_per_scenario() {
    let comparison = sample_comparison();
    let html = render_html(&comparison);

    let a_ratio = format!("{:.4}", comparison.a.dataset_to_mem_ratio());
    let b_ratio = format!("{:.4}", comparison.b.dataset_to_mem_ratio());
    assert!(html.contains(&a_ratio));
    assert!(html.contains(&b_ratio));
}

#[test]
fn has_reproduction_and_limitations_sections() {
    let html = render_html(&sample_comparison());
    let lower = html.to_lowercase();
    assert!(lower.contains("reproduction"));
    assert!(lower.contains("limitations"));
    assert!(lower.contains("page cache"));
    assert!(html.contains("0.29.0"));
}

#[test]
fn points_to_raw_json_under_reports_raw() {
    let html = render_html(&sample_comparison());
    assert!(html.contains("reports/raw/resident.json"));
    assert!(html.contains("reports/raw/disk-bound.json"));
}

#[test]
fn labels_any_latte_marketing_claim_as_unverified() {
    let html = render_html(&sample_comparison());
    let lower = html.to_lowercase();
    assert!(lower.contains("unverified"));
    assert!(lower.contains("latte"));
}

#[test]
fn escapes_scenario_labels_to_avoid_html_injection() {
    let mut comparison = sample_comparison();
    comparison.a.label = "<script>alert(1)</script>".to_string();
    let html = render_html(&comparison);
    assert!(!html.contains("<script>alert(1)</script>"));
    assert!(html.contains("&lt;script&gt;"));
}
