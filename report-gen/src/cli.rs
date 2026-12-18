//! Manual argv parsing for the `report-gen` CLI contract:
//!
//! ```text
//! report-gen --mem-limit-bytes <N> --out-dir <dir> \
//!   <label1> <json1> <disk-usage1> \
//!   <label2> <json2> <disk-usage2>
//! ```

use anyhow::{Context, Result, anyhow, bail};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq)]
pub struct ScenarioArgs {
    pub label: String,
    pub latte_json_path: PathBuf,
    pub disk_usage_path: PathBuf,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Cli {
    pub mem_limit_bytes: u64,
    pub out_dir: PathBuf,
    pub scenario_a: ScenarioArgs,
    pub scenario_b: ScenarioArgs,
}

/// Parses CLI arguments (excluding argv[0], the program name).
pub fn parse_args<I: IntoIterator<Item = String>>(args: I) -> Result<Cli> {
    let mut mem_limit_bytes: Option<u64> = None;
    let mut out_dir: Option<PathBuf> = None;
    let mut positional: Vec<String> = Vec::new();

    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--mem-limit-bytes" => {
                let value = iter
                    .next()
                    .ok_or_else(|| anyhow!("--mem-limit-bytes requires a value"))?;
                mem_limit_bytes = Some(value.parse().with_context(|| {
                    format!("--mem-limit-bytes value {value:?} is not a valid u64")
                })?);
            }
            "--out-dir" => {
                let value = iter
                    .next()
                    .ok_or_else(|| anyhow!("--out-dir requires a value"))?;
                out_dir = Some(PathBuf::from(value));
            }
            flag if flag.starts_with("--") => {
                bail!("unknown flag {flag:?}");
            }
            positional_arg => positional.push(positional_arg.to_string()),
        }
    }

    let mem_limit_bytes =
        mem_limit_bytes.ok_or_else(|| anyhow!("missing required --mem-limit-bytes flag"))?;
    if mem_limit_bytes == 0 {
        bail!("--mem-limit-bytes must be greater than 0 (dataset-to-mem ratio would be infinite)");
    }
    let out_dir = out_dir.ok_or_else(|| anyhow!("missing required --out-dir flag"))?;

    if positional.len() != 6 {
        bail!(
            "expected exactly 2 scenario triples (label, latte-json, disk-usage-txt) = 6 positional arguments, got {}",
            positional.len()
        );
    }

    let scenario_a = ScenarioArgs {
        label: positional[0].clone(),
        latte_json_path: PathBuf::from(&positional[1]),
        disk_usage_path: PathBuf::from(&positional[2]),
    };
    let scenario_b = ScenarioArgs {
        label: positional[3].clone(),
        latte_json_path: PathBuf::from(&positional[4]),
        disk_usage_path: PathBuf::from(&positional[5]),
    };

    Ok(Cli {
        mem_limit_bytes,
        out_dir,
        scenario_a,
        scenario_b,
    })
}
