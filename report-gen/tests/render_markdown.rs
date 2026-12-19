use report_gen::latte::{LatteReport, PercentilePoint, RunConfig, parse_latte_report};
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
fn states_real_concurrency_instead_of_a_docker_compose_claim() {
    let md = render_markdown(&sample_comparison());
    assert!(
        !md.contains("fixed by the shared `docker-compose.yml` service definition"),
        "report still hand-waves concurrency instead of stating the real measured value:\n{md}"
    );
    // Both sample fixtures carry threads=1, concurrency=128, connection.count=1, consistency=LocalOne.
    assert!(
        md.contains("128"),
        "missing real concurrency value in:\n{md}"
    );
    assert!(
        md.contains("LocalOne"),
        "missing consistency level in:\n{md}"
    );
}

#[test]
fn states_jvm_heap_size_and_compaction_state_as_fixed_variables() {
    let md = render_markdown(&sample_comparison());
    let lower = md.to_lowercase();
    assert!(
        lower.contains("heap"),
        "missing JVM heap size as a fixed variable in:\n{md}"
    );
    assert!(
        lower.contains("compaction"),
        "missing compaction-state note in:\n{md}"
    );
}

#[test]
fn reproduction_section_includes_concurrency_flags_and_report_gen_invocation() {
    let md = render_markdown(&sample_comparison());
    assert!(
        md.contains("-c ") && md.contains("-t ") && md.contains("-p "),
        "reproduction command omits concurrency flags:\n{md}"
    );
    assert!(
        md.contains("report-gen") || md.contains("cargo run"),
        "reproduction section never shows the report-gen invocation itself:\n{md}"
    );
    assert!(
        !md.contains("cd diff-db-latency"),
        "reproduction command cds into the wrong directory name (should match the actual repo name a `git clone` produces):\n{md}"
    );
}

fn scenario_with_concurrency(label: &str, concurrency: u64) -> ScenarioReport {
    ScenarioReport {
        label: label.to_string(),
        mem_limit_bytes: MEM_LIMIT_BYTES,
        disk_usage_bytes: 1,
        latency: LatteReport {
            elapsed_time_s: 1.0,
            request_count: 1,
            error_count: 0,
            mean_ms: 1.0,
            percentiles: vec![PercentilePoint {
                name: "p50",
                ms: 1.0,
            }],
            config: RunConfig {
                cass_version: "5.0.9".to_string(),
                workload: "/workloads/latency.rn".to_string(),
                run_duration_s: 1.0,
                warmup_duration_s: 1.0,
                tags: vec![],
                params: vec![
                    ("rows".to_string(), "1".to_string()),
                    ("blob_size".to_string(), "1".to_string()),
                ],
                threads: 1,
                concurrency,
                connections: 1,
                consistency: "LocalOne".to_string(),
                rate: None,
            },
        },
    }
}

fn scenario_with_rate(label: &str, rate: Option<f64>) -> ScenarioReport {
    let mut scenario = scenario_with_concurrency(label, 128);
    scenario.latency.config.rate = rate;
    scenario
}

#[test]
fn closed_loop_scenarios_still_get_the_closed_loop_caveat() {
    let a = scenario_with_rate("a", None);
    let b = scenario_with_rate("b", None);
    let comparison = Comparison::new(a, b).unwrap();
    let md = render_markdown(&comparison);
    let lower = md.to_lowercase();
    assert!(lower.contains("closed-loop") || lower.contains("closed loop"));
    assert!(
        !lower.contains("open-loop") && !lower.contains("open loop"),
        "closed-loop scenarios should not be mislabeled open-loop:\n{md}"
    );
}

#[test]
fn open_loop_scenarios_are_labeled_open_loop_with_the_real_rate_not_falsely_closed_loop() {
    let a = scenario_with_rate("a", Some(5000.0));
    let b = scenario_with_rate("b", Some(5000.0));
    let comparison = Comparison::new(a, b).unwrap();
    let md = render_markdown(&comparison);
    let lower = md.to_lowercase();
    assert!(
        lower.contains("open-loop") || lower.contains("open loop"),
        "report ran with -r 5000 but doesn't say open-loop:\n{md}"
    );
    assert!(md.contains("5000"), "missing the real rate value in:\n{md}");
    assert!(
        !lower.contains("no `-r` rate limit") && !lower.contains("no -r rate limit"),
        "report ran with -r 5000 but still falsely claims no rate limit was set:\n{md}"
    );
}

#[test]
fn flags_mismatched_rate_between_scenarios() {
    let a = scenario_with_rate("a", None);
    let b = scenario_with_rate("b", Some(5000.0));
    let comparison = Comparison::new(a, b).unwrap();
    let md = render_markdown(&comparison);
    assert!(
        md.to_lowercase().contains("mismatch"),
        "one scenario closed-loop and the other open-loop should be flagged, not silently reported as consistent:\n{md}"
    );
}

#[test]
fn flags_mismatched_concurrency_between_scenarios() {
    let a = scenario_with_concurrency("a", 64);
    let b = scenario_with_concurrency("b", 128);
    let comparison = Comparison::new(a, b).unwrap();
    let md = render_markdown(&comparison);
    assert!(
        md.to_lowercase().contains("mismatch"),
        "differing concurrency between scenarios should be flagged, not silently reported as fixed:\n{md}"
    );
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
fn scope_and_limitations_states_the_closed_loop_concurrency_bound_nature_of_the_measurement() {
    let md = render_markdown(&sample_comparison());
    let lower = md.to_lowercase();
    assert!(
        lower.contains("closed-loop") || lower.contains("closed loop"),
        "DoD item 5 requires stating this is a closed-loop measurement:\n{md}"
    );
    assert!(
        lower.contains("rate limit"),
        "DoD item 5 requires stating no -r rate limit was used:\n{md}"
    );
    assert!(
        lower.contains("queue") || lower.contains("waiting for a concurrency slot"),
        "DoD item 5 requires noting the latency includes time waiting for a concurrency slot:\n{md}"
    );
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
