#!/usr/bin/env python3
"""Computes latency, CPU, and disk-I/O statistics from the raw files
`run_benchmark.sh` writes under `reports/raw/`: the latte JSON report, the
cgroup before/after snapshots, and the per-container `docker-stats` samples.

Usage: analyze_cgroup_stats.py <scenario-prefix> <rep-count>

Example: analyze_cgroup_stats.py resident-rep 10
reads reports/raw/resident-rep1.json .. reports/raw/resident-rep10.json
(and the matching .cgroup-before.txt/.cgroup-after.txt/.docker-stats.txt).
"""

import json
import re
import statistics
import sys
from pathlib import Path

RAW = Path(__file__).resolve().parent.parent / "reports" / "raw"
TARGET_PCT = {50.0: "p50", 90.0: "p90", 99.0: "p99", 99.9: "p99.9", 100.0: "max"}


def load_latte(scenario):
    data = json.loads((RAW / f"{scenario}.json").read_text())
    labels = data["percentiles"]
    values = data["result"]["cycle_latency"]["percentiles"]
    pct = {
        TARGET_PCT[label]: val["value"]
        for label, val in zip(labels, values)
        if label in TARGET_PCT
    }
    return {
        "request_count": data["result"]["request_count"],
        "mean_ms": data["result"]["cycle_latency"]["mean"]["value"],
        **{f"{k}_ms": v for k, v in pct.items()},
    }


def load_cgroup_delta(scenario):
    def parse(path):
        cpu_part, io_part = path.read_text().split("---")
        usage_usec = next(
            int(line.split()[1])
            for line in cpu_part.splitlines()
            if line.startswith("usage_usec")
        )
        rbytes = sum(
            int(m.group(1))
            for line in io_part.splitlines()
            for m in [re.search(r"rbytes=(\d+)", line)]
            if m
        )
        return usage_usec, rbytes

    before_u, before_r = parse(RAW / f"{scenario}.cgroup-before.txt")
    after_u, after_r = parse(RAW / f"{scenario}.cgroup-after.txt")
    return {
        "cassandra_cpu_sec": (after_u - before_u) / 1e6,
        "disk_rbytes": after_r - before_r,
    }


def load_docker_stats(scenario):
    path = RAW / f"{scenario}.docker-stats.txt"
    if not path.exists():
        return {}
    cassandra, latte, other = [], [], []
    for block in path.read_text().split("---"):
        if not block.strip():
            continue
        other_total = 0.0
        for line in block.strip().splitlines():
            parts = line.split("\t")
            if len(parts) < 2:
                continue
            name, cpu_str = parts[0], parts[1]
            try:
                cpu = float(cpu_str.replace("%", ""))
            except ValueError:
                continue
            if "cassandra" in name:
                cassandra.append(cpu)
            elif "latte-run" in name:
                latte.append(cpu)
            else:
                other_total += cpu
        if other_total > 0:
            other.append(other_total)
    out = {}
    if cassandra:
        out["cassandra_cpu_pct_livesample"] = statistics.mean(cassandra)
    if latte:
        out["latte_cpu_pct"] = statistics.mean(latte)
    if other:
        out["other_containers_cpu_pct"] = statistics.mean(other)
    return out


def summarize(label, values):
    n = len(values)
    mean = statistics.mean(values)
    sd = statistics.stdev(values) if n > 1 else 0.0
    return f"{label}: n={n} mean={mean:.4g} sd={sd:.4g} min={min(values):.4g} max={max(values):.4g}"


def main():
    if len(sys.argv) != 3:
        print(__doc__)
        sys.exit(1)
    prefix, n = sys.argv[1], int(sys.argv[2])

    rows = []
    for i in range(1, n + 1):
        name = f"{prefix}{i}" if n > 1 else prefix
        row = {}
        row.update(load_latte(name))
        row.update(load_cgroup_delta(name))
        row.update(load_docker_stats(name))
        rows.append(row)

    metrics = [
        "mean_ms", "p50_ms", "p90_ms", "p99_ms", "p99.9_ms", "max_ms",
        "request_count", "cassandra_cpu_sec", "disk_rbytes",
        "cassandra_cpu_pct_livesample", "latte_cpu_pct", "other_containers_cpu_pct",
    ]
    for metric in metrics:
        vals = [r[metric] for r in rows if metric in r]
        if vals:
            print(summarize(metric, vals))


if __name__ == "__main__":
    main()
