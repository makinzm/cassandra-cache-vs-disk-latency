use report_gen::disk_usage::parse_disk_usage;

#[test]
fn parses_megabytes() {
    assert_eq!(
        parse_disk_usage("212M\t/var/lib/cassandra/data\n").unwrap(),
        212 * 1024 * 1024
    );
}

#[test]
fn parses_gigabytes_with_decimal_point() {
    let bytes = parse_disk_usage("3.2G\t/var/lib/cassandra/data\n").unwrap();
    assert_eq!(bytes, (3.2f64 * 1024.0 * 1024.0 * 1024.0).round() as u64);
}

#[test]
fn parses_kilobytes() {
    assert_eq!(parse_disk_usage("512K\t/some/path\n").unwrap(), 512 * 1024);
}

#[test]
fn parses_terabytes() {
    assert_eq!(
        parse_disk_usage("1T\t/some/path\n").unwrap(),
        1024u64.pow(4)
    );
}

#[test]
fn parses_bare_byte_count_with_no_suffix() {
    assert_eq!(parse_disk_usage("4096\t/some/path\n").unwrap(), 4096);
}

#[test]
fn ignores_trailing_lines_and_extra_whitespace() {
    assert_eq!(
        parse_disk_usage("212M\t/var/lib/cassandra/data\nextra line\n").unwrap(),
        212 * 1024 * 1024
    );
}

#[test]
fn lowercase_unit_suffix_is_accepted() {
    assert_eq!(
        parse_disk_usage("212m\t/var/lib/cassandra/data\n").unwrap(),
        212 * 1024 * 1024
    );
}

#[test]
fn rejects_empty_input() {
    assert!(parse_disk_usage("").is_err());
}

#[test]
fn rejects_unsupported_unit_suffix() {
    assert!(parse_disk_usage("212X\t/some/path\n").is_err());
}

#[test]
fn rejects_non_numeric_size() {
    assert!(parse_disk_usage("abc\t/some/path\n").is_err());
}
