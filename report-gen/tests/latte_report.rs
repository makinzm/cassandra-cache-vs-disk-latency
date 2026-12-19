use report_gen::latte::parse_latte_report;
use std::fs;

fn fixture(name: &str) -> String {
    fs::read_to_string(format!("tests/fixtures/{name}")).expect("fixture should exist")
}

#[test]
fn parses_resident_sample_latency_fields() {
    let report = parse_latte_report(&fixture("resident-sample.json")).unwrap();

    assert_eq!(report.request_count, 934626);
    assert_eq!(report.error_count, 0);
    assert!((report.elapsed_time_s - 10.001391672).abs() < 1e-9);
    assert!((report.mean_ms - 1.2972645428481553).abs() < 1e-9);
}

#[test]
fn parses_resident_sample_percentiles_by_label_not_index() {
    let report = parse_latte_report(&fixture("resident-sample.json")).unwrap();

    let names: Vec<&str> = report.percentiles.iter().map(|p| p.name).collect();
    assert_eq!(names, vec!["p50", "p90", "p99", "p99.9", "max"]);

    let get = |name: &str| {
        report
            .percentiles
            .iter()
            .find(|p| p.name == name)
            .unwrap()
            .ms
    };
    assert!((get("p50") - 1.137663).abs() < 1e-9);
    assert!((get("p90") - 2.099199).abs() < 1e-9);
    assert!((get("p99") - 4.751359).abs() < 1e-9);
    assert!((get("p99.9") - 10.149887).abs() < 1e-9);
    assert!((get("max") - 41.811967).abs() < 1e-9);
}

#[test]
fn parses_resident_sample_run_config() {
    let report = parse_latte_report(&fixture("resident-sample.json")).unwrap();

    assert_eq!(report.config.cass_version, "5.0.9");
    assert_eq!(report.config.workload, "/workloads/latency.rn");
    assert!((report.config.run_duration_s - 10.0).abs() < 1e-9);
    assert!((report.config.warmup_duration_s - 2.0).abs() < 1e-9);
    assert_eq!(report.config.tags, vec!["scenario=resident".to_string()]);
    assert_eq!(
        report.config.params,
        vec![
            ("rows".to_string(), "2000".to_string()),
            ("blob_size".to_string(), "256".to_string())
        ]
    );
}

#[test]
fn parses_resident_sample_client_load_settings() {
    let report = parse_latte_report(&fixture("resident-sample.json")).unwrap();

    assert_eq!(report.config.threads, 1);
    assert_eq!(report.config.concurrency, 128);
    assert_eq!(report.config.connections, 1);
    assert_eq!(report.config.consistency, "LocalOne");
}

#[test]
fn parses_disk_bound_sample() {
    let report = parse_latte_report(&fixture("disk-bound-sample.json")).unwrap();

    assert_eq!(report.request_count, 58210);
    assert_eq!(report.config.cass_version, "5.0.9");
    let get = |name: &str| {
        report
            .percentiles
            .iter()
            .find(|p| p.name == name)
            .unwrap()
            .ms
    };
    assert!((get("p50") - 12.3).abs() < 1e-9);
    assert!((get("max") - 201.7).abs() < 1e-9);
}

#[test]
fn rate_defaults_to_none_when_absent_ie_closed_loop() {
    let report = parse_latte_report(&fixture("resident-sample.json")).unwrap();
    assert_eq!(report.config.rate, None);
}

#[test]
fn parses_an_explicit_rate_limit_ie_open_loop() {
    let json = fixture("resident-sample.json");
    let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
    value["conf"]["rate"] = serde_json::json!(5000.0);

    let report = parse_latte_report(&value.to_string()).unwrap();
    assert_eq!(report.config.rate, Some(5000.0));
}

#[test]
fn parses_a_null_rate_as_none_ie_closed_loop() {
    let json = fixture("resident-sample.json");
    let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
    value["conf"]["rate"] = serde_json::Value::Null;

    let report = parse_latte_report(&value.to_string()).unwrap();
    assert_eq!(report.config.rate, None);
}

#[test]
fn rejects_invalid_json() {
    assert!(parse_latte_report("not json").is_err());
}

#[test]
fn rejects_json_missing_required_fields() {
    assert!(parse_latte_report("{}").is_err());
}

#[test]
fn ignores_unknown_extra_fields_for_forward_compatibility() {
    let json = fixture("resident-sample.json");
    let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
    value["result"]["some_future_field"] = serde_json::json!("unused");
    value["conf"]["some_future_conf_field"] = serde_json::json!(42);

    let report = parse_latte_report(&value.to_string()).unwrap();
    assert_eq!(report.request_count, 934626);
}
