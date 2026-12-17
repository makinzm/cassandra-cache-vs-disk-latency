# Timeline

- 2026-12-09: Plan approved (see plan file link in TODO.md). Clarified two open questions
  with the user up front: load tool = latte (over hand-rolled Rust or cassandra-stress),
  repo visibility = public.
- 2026-12-09: Confirmed locally available tooling (docker, docker compose v5, gh
  authenticated as `makinzm`, cargo/rustc). Confirmed `latte-cli` v0.29.0 (released
  2025-08-18) and `pkolaczk/latte` repo details via `gh api` (not from memory). Inspected
  latte's own example workloads (`write-blob.rn`, `read.rn`) via `gh api` to get the exact
  Rune scripting shape right before writing our own workload.
- 2026-12-09: `git init`, initial scaffold commit on an unborn `main`, immediately branched
  to `feat/cassandra-memory-vs-disk-benchmark` before any commit landed on `main` (the
  repo's `pre-commit`/`pre-push` mainguard hooks block direct commits/pushes to `main`).
  Created the GitHub repo (`gh repo create --public --source=. --remote=origin`), then used
  the documented `mainguard.force=true` escape hatch for exactly one bootstrap push of the
  empty-scaffold commit to `main` (nothing to PR against yet in a brand-new empty repo);
  all subsequent work happens on the feature branch through a normal PR.
- 2026-12-09/10: Ran a tiny smoke test (`./scripts/run_benchmark.sh smoke-test 2000 256 10s
  2s`) against a real local Cassandra container to capture latte's actual JSON report
  schema before writing `report-gen`'s parser against it, rather than guessing field names
  from latte's source. Hit two real bugs during this: (1) `latte` tried to write its run log
  into the read-only `/workloads` mount -- fixed by pointing the container's `WORKDIR` at
  the writable `/reports` mount instead; (2) Rancher Desktop's docker daemon had stopped
  mid-session -- restarted it with `rdctl start` and waited for `docker info` to succeed.
- 2026-12-10: Delegated `report-gen` to the `developer` subagent (full TDD: tests written
  and confirmed to fail before each implementation module, except `render/html.rs` and
  `render/markdown.rs` which were implemented together since `render.rs` declares both as
  submodules -- `render_markdown.rs`'s tests still went through a clean RED->GREEN cycle
  first). Final check output it reported: 49 tests passing, `cargo clippy --all-targets -D
  warnings` clean, `cargo fmt --check` clean. Independently re-ran all three checks myself
  afterward (trust but verify) with the same clean result.
- 2026-12-10: First full two-scenario run (resident: 150000 rows x 1024B; disk-bound:
  1500000 rows x 2048B) surfaced two real bugs, both fixed and both re-run until clean
  before moving on:
  1. The disk-bound run showed a sudden latency cliff partway through the measured window
     (p50 climbing from ~6ms to ~14ms over ~12s as background post-load compaction competed
     for disk I/O, then dropping to near-zero once compaction finished) -- not one
     consistent steady state. Fixed by forcing `nodetool compact` to settle before the
     measured run, for both scenarios.
  2. The subsequent disk-bound re-run was OOM-killed (`docker ps` showed `Exited (137)`)
     during that forced major compaction of the ~2.9GB dataset -- 1GiB/512M heap left too
     little headroom. Fixed by raising the container budget to 2GiB/768M heap, identically
     for both scenarios, and re-running both from scratch.
  Both scenarios then ran cleanly (no cliff, no errors, request count matching row count)
  and `reports/latency-report.md`/`.html` were generated from the real results.
- 2026-12-10: DA review round 1 (full branch diff) came back "needs fixes", not LGTM: 3
  high-severity findings (a) `blob_size` differed between scenarios (1024 vs 2048),
  confounding "more data" with "a different query"; (b) both runs are closed-loop,
  concurrency-bound measurements (`rate=null`, fixed concurrency) and the report didn't say
  so; (c) `report-gen` asserted client concurrency was "fixed by docker-compose.yml" when
  it is actually latte CLI flags never parsed from the JSON, and JVM heap/compaction state
  were missing from the report entirely. Plus several medium/low findings (page-cache
  wording, single-run n=1, `du -sh` false precision, a hardcoded wrong repo name in the
  reproduction command, positional rather than name-based percentile pairing, no
  `--mem-limit-bytes 0` guard, an absolute path in this file's own TODO.md). Full write-up:
  `da-review.md` in this directory. Fixes in progress: `scripts/run_benchmark.sh` now holds
  `blob_size` fixed and passes explicit `-c`/`-t`/`-p` flags; `docs/DOD.md`/the ADR now
  document the closed-loop caveat and the `blob_size`-held-constant rule explicitly; the
  `report-gen` fixes (real concurrency/heap reporting, reproduction command, name-based
  percentile matching, mem-limit validation) are delegated back to the `developer`
  subagent, same TDD discipline as before.
