#!/usr/bin/env bash
# Runs one benchmark scenario end-to-end against a fresh, isolated Cassandra container:
# tear down any previous environment -> fresh volume -> schema -> load -> measure on-disk
# size -> run the latency-measured workload -> tear down.
#
# Usage: run_benchmark.sh <scenario-name> <rows> <blob_size> [duration] [warmup] [rate]
#
# `blob_size` must be the same for both scenario invocations you run, so that total
# dataset size is the only thing that differs between scenarios (vary `rows` instead).
#
# `rate`, if given, is a requests/sec cap passed to latte as `-r <rate>`: this switches
# the measured run from closed-loop (fixed concurrency, no arrival-rate cap -- see
# docs/DOD.md item 5) to open-loop (requests arrive on a fixed schedule regardless of
# how fast the server responds, so latency isn't entangled with the closed-loop
# `throughput x mean_latency ~= concurrency` identity). Omit it to keep the existing
# closed-loop behavior.
set -euo pipefail

SCENARIO="${1:?usage: $0 <scenario-name> <rows> <blob_size> [duration] [warmup] [rate]}"
ROWS="${2:?usage: $0 <scenario-name> <rows> <blob_size> [duration] [warmup] [rate]}"
BLOB_SIZE="${3:?usage: $0 <scenario-name> <rows> <blob_size> [duration] [warmup] [rate]}"
DURATION="${4:-30s}"
WARMUP="${5:-10s}"
RATE="${6:-}"

if ! [[ "$ROWS" =~ ^[0-9]+$ ]]; then
    echo "error: rows must be a positive integer, got: $ROWS" >&2
    exit 1
fi
if ! [[ "$BLOB_SIZE" =~ ^[0-9]+$ ]]; then
    echo "error: blob_size must be a positive integer, got: $BLOB_SIZE" >&2
    exit 1
fi
if [[ -n "$RATE" ]] && ! [[ "$RATE" =~ ^[0-9]+$ ]]; then
    echo "error: rate must be a positive integer (requests/sec), got: $RATE" >&2
    exit 1
fi

# Client concurrency: fixed and identical for every scenario invocation (passed
# explicitly rather than left as latte's undocumented defaults, so it's an
# auditable part of what's held constant between scenarios, per docs/DOD.md
# item 1). This is a closed-loop/concurrency-bound measurement (no `-r` rate
# limit is set, so latte issues requests as fast as it can while keeping this
# many in flight) -- see docs/DOD.md item 5 for what that does and doesn't tell
# you about per-request latency in isolation.
CONNECTIONS=1
THREADS=1
CONCURRENCY=128

cd "$(dirname "$0")/.."
mkdir -p reports/raw

echo "== [$SCENARIO] tearing down any previous environment and volume =="
docker compose down -v

echo "== [$SCENARIO] starting Cassandra with a fresh volume =="
docker compose up -d cassandra

echo "== [$SCENARIO] building the latte image =="
docker compose build latte

echo "== [$SCENARIO] creating schema =="
docker compose run --rm latte schema /workloads/latency.rn cassandra \
  -P rows="$ROWS" -P blob_size="$BLOB_SIZE"

echo "== [$SCENARIO] loading $ROWS rows x ${BLOB_SIZE} bytes =="
docker compose run --rm latte load /workloads/latency.rn cassandra \
  -P rows="$ROWS" -P blob_size="$BLOB_SIZE"

# A bulk load creates many small SSTables; Cassandra keeps compacting them in
# the background afterward. If the measured run starts before that settles,
# it captures a transient "compaction is competing for disk I/O" state for a
# while and then a sudden jump to post-compaction steady-state performance
# partway through the run, rather than one consistent steady state. Force
# and wait for a major compaction here so both scenarios are measured from
# the same kind of settled state.
echo "== [$SCENARIO] waiting for compaction to settle before measuring =="
docker compose exec -T cassandra nodetool compact bench payload

echo "== [$SCENARIO] measuring actual on-disk dataset size =="
docker compose exec -T cassandra du -sb /var/lib/cassandra/data \
  | tee "reports/raw/${SCENARIO}.disk-usage.txt"

RATE_ARGS=()
RATE_DESC="no rate limit (closed-loop)"
if [[ -n "$RATE" ]]; then
    RATE_ARGS=(-r "$RATE")
    RATE_DESC="rate=${RATE} req/s (open-loop)"
fi

echo "== [$SCENARIO] running measured workload (warmup=$WARMUP duration=$DURATION, concurrency=$CONCURRENCY, $RATE_DESC) =="

# Snapshot the Cassandra container's own cgroup CPU/block-I/O counters immediately
# before and after the measured run, so the latency difference between scenarios can
# be attributed to an actual bottleneck (real disk reads vs CPU time vs CPU throttling)
# instead of only inferred from the disk-usage/mem-limit ratio. cgroup v2 only; if the
# host uses cgroup v1 (no /sys/fs/cgroup/cpu.stat or io.stat in the container), this
# degrades to an empty/missing snapshot file rather than failing the whole run.
docker compose exec -T cassandra sh -c \
  'cat /sys/fs/cgroup/cpu.stat 2>/dev/null; echo ---; cat /sys/fs/cgroup/io.stat 2>/dev/null' \
  > "reports/raw/${SCENARIO}.cgroup-before.txt" || true

# The `latte` client container and the `cassandra` container share the same host/VM's
# CPUs -- Cassandra's own cgroup counters (above) can't tell you whether the client
# itself is competing for that same CPU budget. Two independent things are polled every
# 1s during the measured run, from the host:
#  1. `docker stats` for every running container, so unrelated background containers'
#     CPU usage is visible too (not derived from the same source as either Cassandra's
#     or latte's own numbers).
#  2. `latte`'s own cgroup v2 cpu.stat, read the same precise way as Cassandra's (not
#     via docker stats' estimated percentage), by finding its ephemeral container ID
#     each tick and `docker exec`-ing it directly. This is NOT a true before/after
#     snapshot like Cassandra's -- the container is short-lived and `--rm`-removed on
#     exit, so there's no way to exec into it exactly before it starts or after it
#     exits from outside. latte's CPU-seconds is instead computed as (last sample's
#     usage_usec - first sample's usage_usec), which undercounts by up to ~1s of
#     sampling granularity at each end.
: > "reports/raw/${SCENARIO}.docker-stats.txt"
: > "reports/raw/${SCENARIO}.latte-cgroup-samples.txt"
(
  while true; do
    { docker stats --no-stream --format '{{.Name}}	{{.CPUPerc}}	{{.MemUsage}}' 2>/dev/null || true; \
      echo "---"; } >> "reports/raw/${SCENARIO}.docker-stats.txt"
    LATTE_CID="$(docker ps -q --filter "name=latte-run" 2>/dev/null | head -1)"
    if [[ -n "$LATTE_CID" ]]; then
      { date +%s.%N; docker exec "$LATTE_CID" sh -c 'cat /sys/fs/cgroup/cpu.stat 2>/dev/null' 2>/dev/null || true; \
        echo "---"; } >> "reports/raw/${SCENARIO}.latte-cgroup-samples.txt"
    fi
    sleep 1
  done
) &
STATS_PID=$!

docker compose run --rm latte run /workloads/latency.rn cassandra \
  -P rows="$ROWS" -P blob_size="$BLOB_SIZE" \
  -c "$CONNECTIONS" -t "$THREADS" -p "$CONCURRENCY" \
  -w "$WARMUP" -d "$DURATION" \
  "${RATE_ARGS[@]}" \
  --tag "scenario=$SCENARIO" \
  -o "/reports/${SCENARIO}.json"

kill "$STATS_PID" 2>/dev/null || true
wait "$STATS_PID" 2>/dev/null || true

docker compose exec -T cassandra sh -c \
  'cat /sys/fs/cgroup/cpu.stat 2>/dev/null; echo ---; cat /sys/fs/cgroup/io.stat 2>/dev/null' \
  > "reports/raw/${SCENARIO}.cgroup-after.txt" || true

echo "== [$SCENARIO] tearing down =="
docker compose down -v

echo "== [$SCENARIO] done: reports/raw/${SCENARIO}.json =="
