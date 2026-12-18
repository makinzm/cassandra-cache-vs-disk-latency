//! Parses the plain-text output of `du -sb <path>` into a byte count.

use anyhow::{Context, Result, bail};

/// Parses `du` output into a byte count. `scripts/run_benchmark.sh` uses `du -sb` (exact
/// byte count, no unit suffix), which this also handles as its primary case; `K`/`M`/`G`/`T`
/// suffixes (as `du -sh` would produce) are supported too, for any other caller.
///
/// Only the first whitespace-separated field of the first line is used; the rest
/// (typically the path) is ignored. A bare digit string with no unit suffix is
/// treated as an exact byte count.
pub fn parse_disk_usage(text: &str) -> Result<u64> {
    let first_line = text.lines().next().context("disk usage output is empty")?;
    let field = first_line
        .split_whitespace()
        .next()
        .with_context(|| format!("no size field found in disk usage line: {first_line:?}"))?;

    let (number_part, multiplier) = match field.chars().last() {
        Some(suffix) if suffix.is_ascii_alphabetic() => {
            let multiplier = match suffix.to_ascii_uppercase() {
                'K' => 1024u64,
                'M' => 1024u64.pow(2),
                'G' => 1024u64.pow(3),
                'T' => 1024u64.pow(4),
                other => bail!("unsupported disk usage unit suffix {other:?} in {field:?}"),
            };
            (&field[..field.len() - suffix.len_utf8()], multiplier)
        }
        _ => (field, 1u64),
    };

    let value: f64 = number_part
        .parse()
        .with_context(|| format!("invalid disk usage size {field:?}"))?;
    if value < 0.0 {
        bail!("disk usage size must not be negative, got {field:?}");
    }

    Ok((value * multiplier as f64).round() as u64)
}
