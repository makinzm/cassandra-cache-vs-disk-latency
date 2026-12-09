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
