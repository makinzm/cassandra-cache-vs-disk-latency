## 🔍 DAレビュー - Round 1

**レビュー対象**: `main...feat/cassandra-memory-vs-disk-benchmark` (4b819c2..8b30fa3)
**レビュー日時**: 2026-12-10

Verification run by reviewer: `cargo test` (49 tests, all pass), `cargo clippy --all-targets -- -D warnings` (clean), `cargo fmt --check` (clean).

### 指摘事項

#### [重要度: 高] The two scenarios differ in `blob_size`, not only in dataset size — the single-variable claim is false
- **該当箇所**: `README.md:88-89`, `reports/latency-report.md:366-371`, `scripts/run_benchmark.sh` invocations (resident `150000 1024`, disk-bound `1500000 2048`)
- **問題**: Disk-bound uses 2048-byte rows; resident uses 1024-byte rows. Every disk-bound read therefore returns twice the payload (more serialization, a larger response frame, more bytes read per partition).
- **理由**: DoD item 1 requires "the workload script and query shape" to be identical, and the report says the scenarios differ "only in total loaded dataset size". A per-request payload change is a second variable that affects latency directly, so the 3-4x delta cannot be attributed only to memory vs. disk. The report even lists `blob_size` under "The one variable that differs", which contradicts itself.
- **提案**: Fix `blob_size` (e.g. 1024 for both) and vary only `rows` (e.g. 150k vs ~3M rows to reach a similar ~3 GiB). Re-run both scenarios and regenerate the report. Also make report-gen fail, or print a loud "mismatch" row, when any parameter other than `rows` differs.

#### [重要度: 高] Closed-loop saturation: the reported "latency" mostly measures queueing at concurrency 128, not read latency
- **該当箇所**: `scripts/run_benchmark.sh:503-507` (no `-r` rate and no `-c`), `reports/raw/*.json` `conf` (`rate: null`, `concurrency: 128`, `threads: 1`, `connection.count: 1`)
- **問題**: Both runs push as fast as possible with 128 requests in flight. Little's Law fits the data almost exactly: 128 / 1.364 ms ≈ 94k req/s (measured 90k), and 128 / 5.296 ms ≈ 24k req/s (measured 23.7k). So the latency numbers are mainly `concurrency / throughput` and come from queue wait, not from service time.
- **理由**: The question is how latency changes when reads come from disk. At saturation, p50 inflates in proportion to whatever bottleneck exists, and the two scenarios run at very different offered loads (90k vs 24k req/s). That is a second uncontrolled variable. It also hides the tail behaviour that an open-loop test would show.
- **提案**: Run both scenarios at the same fixed rate (`-r`) set well below disk-bound capacity (e.g. 5k req/s), with lower concurrency. Pass `-c`/`--threads`/`--connections` explicitly in `run_benchmark.sh` so they are part of the reproduction contract. Optionally add a saturation run as a separate, clearly labelled throughput result.

#### [重要度: 高] The report does not meet DoD items 1 and 4: concurrency is misstated, and heap size and compaction state are missing
- **該当箇所**: `report-gen/src/render/markdown.rs` `render_experiment_design` (the hard-coded "Client concurrency / connection count | fixed by the shared `docker-compose.yml` service definition" row), and the matching code in `render/html.rs`
- **問題**: (a) `docker-compose.yml` does not define concurrency at all. The real values (concurrency 128, threads 1, connections 1, consistency LocalQuorum, rate unlimited) are in the raw JSON `conf` but are not parsed or shown. The current row is a factual error in the report. (b) DoD 1 requires the JVM heap size (`MAX_HEAP_SIZE 768M` / `HEAP_NEWSIZE 192M`) and the compaction state, and neither appears. (c) DoD 4 requires concurrency in the reproduction parameters, and the reproduction section omits it. It also omits the `cargo run ... report-gen` command needed to regenerate the report itself.
- **理由**: The DoD in this repo explicitly lists these items. The report claims to satisfy it, but the tests only check that some row with that label exists (`states_fixed_variables_identical_between_scenarios`), so the gap passed CI.
- **提案**: Parse `conf.concurrency`, `conf.threads`, `conf.connection.count`, `conf.rate`, and `conf.connection.consistency` in `latte.rs`, render them per scenario, and flag any mismatch. Add heap and compaction rows (passed via CLI flags, or read from `docker-compose.yml`). Add the report-gen command to the reproduction section. Add tests that check the actual values, not just the row labels.

#### [重要度: 中] The report and ADR contradict each other about the page cache, and nothing shows the disk-bound run actually read from disk
- **該当箇所**: `docs/DOD.md:211-215`, `docs/adr/0001...md:331-334`, report "Scope and Limitations" third bullet
- **問題**: The documents say the page cache is "a host-wide resource shared with every other process … not a Cassandra-internal setting". But Option A only works because cgroup v2 charges a container's page cache to its `mem_limit`. If the page cache really were host-wide and uncapped, a 2.9 GiB dataset would fit in the Docker VM's page cache and the "disk-bound" label would be wrong. In addition, the ratio uses the full 2 GiB as the denominator. About 768 MiB of heap plus off-heap/metaspace/direct buffers comes out of that 2 GiB, so the real cache budget is closer to 1 GiB or less, and a ratio of 1.45 understates the gap. No cache-miss evidence is recorded either (no `memory.stat` file/active_file, no `nodetool info` chunk-cache hit rate, no `iostat`/`docker stats` block I/O).
- **理由**: DoD 2 ("verifiable after the fact") is only partly met: readers see a size ratio, not proof that reads missed the cache.
- **提案**: Rewrite the limitation to say that the page cache is charged to the container cgroup (bounded by `mem_limit`), and that the host/VM memory and other containers can still interfere. Capture `docker stats --no-stream` / `cat /sys/fs/cgroup/memory.stat` (file bytes) and block-I/O read counters before and after each measured run, commit them under `reports/raw/`, and show them in the report.

#### [重要度: 中] Report states "(both scenarios)" without checking
- **該当箇所**: `render/markdown.rs` workload and run-duration rows; same in `render/html.rs`
- **問題**: Only `cass_version` is compared between a and b. Workload path, run/warmup duration, and every other `conf` field are taken from scenario `a` and labelled "(both scenarios)" unconditionally. `mem_limit` is one CLI value applied to both, so it is identical by construction, not measured (README: "must match the `mem_limit` set in docker-compose.yml"). Nothing enforces that.
- **理由**: For a report whose main claim is "single variable", a silent mismatch is the worst kind of failure.
- **提案**: Compare every fixed field between a and b and render a **mismatch** row (or exit non-zero) like the existing version check does. Add tests with deliberately mismatched fixtures. Consider reading `mem_limit` via `docker inspect` in `run_benchmark.sh` and writing it to a raw file instead of relying on a manually kept CLI flag.

#### [重要度: 中] Single run per scenario, with no variance
- **該当箇所**: `scripts/run_benchmark.sh`, report latency tables
- **問題**: Each scenario was measured once, for 30 s. `max` and `p99.9` from a single 30 s window are very noisy (the 91 ms resident max is probably a GC pause or a host hiccup). Run order is always resident first, then disk-bound.
- **理由**: Without repetition, the reader cannot tell signal from run-to-run noise. This matters most for the tail ratios (3.13x, 2.52x).
- **提案**: Run each scenario at least 3 times, alternating the order, and report the median plus min/max (or the spread) per percentile. Alternatively, state "single run, n=1" explicitly in the limitations.

#### [重要度: 中] Process: TODO.md and timeline.md were not maintained
- **該当箇所**: `tasks/20261209-cassandra-cache-vs-disk-latency/TODO.md:545-561`, `timeline.md`
- **問題**: Every step after the first is still `[ ]`, although DOD/ADR/workload/compose/report-gen/script/results/README/CI are all committed. `timeline.md` stops at the bootstrap push. It records no TDD RED-phase failure logs (required by process principle 4), none of the OOM-kill or compaction-cliff incidents and their fixes, and no test/clippy/fmt output (required by the "before DA review" checklist).
- **理由**: The repo's process requires the timeline to show test-first development and the lint results before DA review. From the artifacts alone, I can't confirm that test-first development took place.
- **提案**: Update TODO checkboxes. Add timeline entries for the report-gen RED/GREEN cycles (with failing-test output), the OOM investigation (1g→2g), the compaction-cliff discovery, and the test/clippy/fmt results.

#### [重要度: 低] False precision in disk size
- **該当箇所**: `scripts/run_benchmark.sh:499` (`du -sh`), report "Dataset Size vs. Memory Limit"
- **問題**: `2.9G` (2 significant digits) is shown as `3113851290 bytes`, which looks exact.
- **提案**: Use `du -sb` (or `du -sk`) so the raw file holds an exact byte count. `parse_disk_usage` already accepts a bare byte count.

#### [重要度: 低] Wrong directory in the reproduction command
- **該当箇所**: `render/markdown.rs` `render_reproduction` (`cd diff-db-latency`), plus the HTML counterpart
- **問題**: The repository is `cassandra-cache-vs-disk-latency`, so `git clone … && cd diff-db-latency` fails for a third party. `<this repository>` is also a placeholder, not a URL.
- **提案**: Use the real clone URL and directory name, or drop the clone line and say "from the repository root".

#### [重要度: 低] Test name does not match behaviour
- **該当箇所**: `tests/scenario_comparison.rs` `comparison_pairs_percentiles_by_matching_name`, `src/scenario.rs` `Comparison::new`
- **問題**: Pairing uses `zip` by index, not by name. Ratio is `inf`/`NaN` if a percentile is 0 ms. There is no guard on `--mem-limit-bytes 0` either, which makes the ratio `inf`.
- **提案**: Pair by `name` (or assert the names are equal) and reject `mem_limit_bytes == 0` in `parse_args`.

#### [重要度: 低] Local absolute path in a public repo
- **該当箇所**: `tasks/.../TODO.md:523` (`/Users/hope/.claude/plans/...`)
- **問題**: This exposes the local username and home layout in a public repo, and the link resolves for nobody else.
- **提案**: Drop the path or replace it with a summary of the plan.

#### [重要度: 低] Unvalidated script inputs
- **該当箇所**: `scripts/run_benchmark.sh:462-466`
- **問題**: `SCENARIO` is used directly in output paths (`reports/raw/${SCENARIO}.json`, `/reports/${SCENARIO}.json`). A value like `../x` writes outside `reports/raw`. `ROWS`/`BLOB_SIZE` are not checked to be numeric. Impact is low because the tool is local-only.
- **提案**: Validate `SCENARIO` against `^[a-z0-9-]+$` and the numeric args against `^[0-9]+$`.

### 良い点
- report-gen is cleanly structured (parse → model → render). Errors carry context, percentiles are looked up by label rather than by index, and unknown latte fields are tolerated.
- HTML output escapes labels and config strings and is self-contained. There is a test for HTML injection.
- The ADR is in proper ADR form, with criteria fixed before the options and a primary-source citation for the row-cache default.
- The fresh volume per scenario and the forced `nodetool compact` are sound measures against cross-contamination and the mid-run compaction cliff.
- Raw latte JSON and the disk snapshots are committed, so the issues above could be found from the data itself.
- CI scope is honest and documented. test/clippy/fmt are clean locally.

### 総評
The tooling is solid. The experiment itself does not yet support the report's headline claim. Two confounds go directly against the "single variable" premise: `blob_size` doubles between scenarios, and both runs are closed-loop saturation tests at very different throughputs. On top of that, the report misstates concurrency and omits DoD-required fields. Fix the workload parameters (fixed `blob_size`, fixed rate and concurrency), add cache/I-O evidence, make report-gen enforce and display parity of all fixed parameters, then re-run and regenerate.

### 判定
- [ ] ✅ LGTM（問題なし、マージ可能）
- [x] 🔧 要修正（指摘対応後、再レビュー）
- [ ] 🚨 要相談（人間の判断が必要）
