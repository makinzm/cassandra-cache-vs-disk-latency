use report_gen::cli::parse_args;

fn args(strs: &[&str]) -> Vec<String> {
    strs.iter().map(|s| s.to_string()).collect()
}

#[test]
fn parses_full_valid_invocation() {
    let cli = parse_args(args(&[
        "--mem-limit-bytes",
        "1073741824",
        "--out-dir",
        "reports",
        "resident",
        "resident.json",
        "resident.disk-usage.txt",
        "disk-bound",
        "disk-bound.json",
        "disk-bound.disk-usage.txt",
    ]))
    .unwrap();

    assert_eq!(cli.mem_limit_bytes, 1073741824);
    assert_eq!(cli.out_dir, std::path::PathBuf::from("reports"));
    assert_eq!(cli.scenario_a.label, "resident");
    assert_eq!(
        cli.scenario_a.latte_json_path,
        std::path::PathBuf::from("resident.json")
    );
    assert_eq!(
        cli.scenario_a.disk_usage_path,
        std::path::PathBuf::from("resident.disk-usage.txt")
    );
    assert_eq!(cli.scenario_b.label, "disk-bound");
    assert_eq!(
        cli.scenario_b.latte_json_path,
        std::path::PathBuf::from("disk-bound.json")
    );
    assert_eq!(
        cli.scenario_b.disk_usage_path,
        std::path::PathBuf::from("disk-bound.disk-usage.txt")
    );
}

#[test]
fn flags_can_appear_in_either_order() {
    let cli = parse_args(args(&[
        "--out-dir",
        "reports",
        "--mem-limit-bytes",
        "2048",
        "a",
        "a.json",
        "a.du.txt",
        "b",
        "b.json",
        "b.du.txt",
    ]))
    .unwrap();
    assert_eq!(cli.mem_limit_bytes, 2048);
    assert_eq!(cli.out_dir, std::path::PathBuf::from("reports"));
}

#[test]
fn rejects_missing_mem_limit_flag() {
    let err = parse_args(args(&[
        "--out-dir",
        "reports",
        "a",
        "a.json",
        "a.du.txt",
        "b",
        "b.json",
        "b.du.txt",
    ]))
    .unwrap_err();
    assert!(err.to_string().to_lowercase().contains("mem-limit-bytes"));
}

#[test]
fn rejects_missing_out_dir_flag() {
    let err = parse_args(args(&[
        "--mem-limit-bytes",
        "1024",
        "a",
        "a.json",
        "a.du.txt",
        "b",
        "b.json",
        "b.du.txt",
    ]))
    .unwrap_err();
    assert!(err.to_string().to_lowercase().contains("out-dir"));
}

#[test]
fn rejects_non_numeric_mem_limit() {
    let err = parse_args(args(&[
        "--mem-limit-bytes",
        "not-a-number",
        "--out-dir",
        "reports",
        "a",
        "a.json",
        "a.du.txt",
        "b",
        "b.json",
        "b.du.txt",
    ]))
    .unwrap_err();
    assert!(err.to_string().to_lowercase().contains("mem-limit-bytes"));
}

#[test]
fn rejects_zero_mem_limit() {
    let err = parse_args(args(&[
        "--mem-limit-bytes",
        "0",
        "--out-dir",
        "reports",
        "a",
        "a.json",
        "a.du.txt",
        "b",
        "b.json",
        "b.du.txt",
    ]))
    .unwrap_err();
    assert!(err.to_string().to_lowercase().contains("mem-limit-bytes"));
}

#[test]
fn rejects_wrong_number_of_positional_args() {
    let too_few = parse_args(args(&[
        "--mem-limit-bytes",
        "1024",
        "--out-dir",
        "reports",
        "a",
        "a.json",
    ]));
    assert!(too_few.is_err());

    let too_many = parse_args(args(&[
        "--mem-limit-bytes",
        "1024",
        "--out-dir",
        "reports",
        "a",
        "a.json",
        "a.du.txt",
        "b",
        "b.json",
        "b.du.txt",
        "extra",
    ]));
    assert!(too_many.is_err());
}

#[test]
fn rejects_unknown_flag() {
    let err = parse_args(args(&[
        "--mem-limit-bytes",
        "1024",
        "--out-dir",
        "reports",
        "--bogus-flag",
        "x",
        "a",
        "a.json",
        "a.du.txt",
        "b",
        "b.json",
        "b.du.txt",
    ]));
    assert!(err.is_err());
}
