use std::fs;
use std::process::Command;

fn unique_out_dir(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "report-gen-e2e-{name}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ))
}

fn run_report_gen(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_report-gen"))
        .args(args)
        .output()
        .expect("failed to execute report-gen binary")
}

#[test]
fn full_pipeline_produces_markdown_and_html_satisfying_the_dod() {
    let out_dir = unique_out_dir("full-pipeline");
    let out_dir_str = out_dir.to_str().unwrap();

    let output = run_report_gen(&[
        "--mem-limit-bytes",
        "1073741824",
        "--out-dir",
        out_dir_str,
        "resident",
        "tests/fixtures/resident-sample.json",
        "tests/fixtures/resident-sample.disk-usage.txt",
        "disk-bound",
        "tests/fixtures/disk-bound-sample.json",
        "tests/fixtures/disk-bound-sample.disk-usage.txt",
    ]);

    assert!(
        output.status.success(),
        "report-gen exited non-zero: stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let md_path = out_dir.join("latency-report.md");
    let html_path = out_dir.join("latency-report.html");
    assert!(md_path.exists(), "markdown report was not written");
    assert!(html_path.exists(), "html report was not written");

    let md = fs::read_to_string(&md_path).unwrap();
    assert!(md.contains("p99.9"));
    assert!(md.contains("resident"));
    assert!(md.contains("disk-bound"));
    assert!(md.contains("934626"));
    assert!(md.contains("reports/raw/resident.json"));

    let html = fs::read_to_string(&html_path).unwrap();
    assert!(html.starts_with("<!doctype html>"));
    assert!(html.contains("<svg"));
    assert!(html.contains("p99.9"));

    let _ = fs::remove_dir_all(&out_dir);
}

#[test]
fn creates_out_dir_if_missing() {
    let out_dir = unique_out_dir("missing-dir");
    assert!(!out_dir.exists());

    let output = run_report_gen(&[
        "--mem-limit-bytes",
        "1073741824",
        "--out-dir",
        out_dir.to_str().unwrap(),
        "resident",
        "tests/fixtures/resident-sample.json",
        "tests/fixtures/resident-sample.disk-usage.txt",
        "disk-bound",
        "tests/fixtures/disk-bound-sample.json",
        "tests/fixtures/disk-bound-sample.disk-usage.txt",
    ]);

    assert!(output.status.success());
    assert!(out_dir.join("latency-report.md").exists());

    let _ = fs::remove_dir_all(&out_dir);
}

#[test]
fn exits_non_zero_with_clear_error_on_missing_json_file() {
    let out_dir = unique_out_dir("missing-json");

    let output = run_report_gen(&[
        "--mem-limit-bytes",
        "1073741824",
        "--out-dir",
        out_dir.to_str().unwrap(),
        "resident",
        "tests/fixtures/does-not-exist.json",
        "tests/fixtures/resident-sample.disk-usage.txt",
        "disk-bound",
        "tests/fixtures/disk-bound-sample.json",
        "tests/fixtures/disk-bound-sample.disk-usage.txt",
    ]);

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !stderr.is_empty(),
        "expected a non-empty error message on stderr"
    );

    let _ = fs::remove_dir_all(&out_dir);
}

#[test]
fn exits_non_zero_on_malformed_cli_args() {
    let output = run_report_gen(&["--mem-limit-bytes", "not-a-number", "--out-dir", "whatever"]);
    assert!(!output.status.success());
    assert!(!output.stderr.is_empty());
}
