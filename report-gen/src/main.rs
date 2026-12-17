use anyhow::{Context, Result};
use report_gen::cli::{Cli, ScenarioArgs, parse_args};
use report_gen::disk_usage::parse_disk_usage;
use report_gen::latte::parse_latte_report;
use report_gen::render::{render_html, render_markdown};
use report_gen::scenario::{Comparison, ScenarioReport};
use std::fs;
use std::process::ExitCode;

fn load_scenario(mem_limit_bytes: u64, args: &ScenarioArgs) -> Result<ScenarioReport> {
    let json = fs::read_to_string(&args.latte_json_path).with_context(|| {
        format!(
            "failed to read latte JSON report for scenario {:?} at {}",
            args.label,
            args.latte_json_path.display()
        )
    })?;
    let disk_usage_text = fs::read_to_string(&args.disk_usage_path).with_context(|| {
        format!(
            "failed to read disk usage snapshot for scenario {:?} at {}",
            args.label,
            args.disk_usage_path.display()
        )
    })?;

    let latency = parse_latte_report(&json).with_context(|| {
        format!(
            "failed to parse latte JSON report for scenario {:?}",
            args.label
        )
    })?;
    let disk_usage_bytes = parse_disk_usage(&disk_usage_text).with_context(|| {
        format!(
            "failed to parse disk usage snapshot for scenario {:?}",
            args.label
        )
    })?;

    Ok(ScenarioReport {
        label: args.label.clone(),
        mem_limit_bytes,
        disk_usage_bytes,
        latency,
    })
}

fn run(cli: Cli) -> Result<()> {
    let scenario_a = load_scenario(cli.mem_limit_bytes, &cli.scenario_a)?;
    let scenario_b = load_scenario(cli.mem_limit_bytes, &cli.scenario_b)?;
    let comparison = Comparison::new(scenario_a, scenario_b)?;

    let markdown = render_markdown(&comparison);
    let html = render_html(&comparison);

    fs::create_dir_all(&cli.out_dir).with_context(|| {
        format!(
            "failed to create output directory {}",
            cli.out_dir.display()
        )
    })?;

    let md_path = cli.out_dir.join("latency-report.md");
    let html_path = cli.out_dir.join("latency-report.html");
    fs::write(&md_path, markdown)
        .with_context(|| format!("failed to write {}", md_path.display()))?;
    fs::write(&html_path, html)
        .with_context(|| format!("failed to write {}", html_path.display()))?;

    Ok(())
}

fn main() -> ExitCode {
    let args = std::env::args().skip(1);
    let cli = match parse_args(args) {
        Ok(cli) => cli,
        Err(err) => {
            eprintln!("error: {err:#}");
            return ExitCode::FAILURE;
        }
    };

    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err:#}");
            ExitCode::FAILURE
        }
    }
}
