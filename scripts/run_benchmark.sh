#!/usr/bin/env bash
# Runs one benchmark scenario end-to-end against a fresh, isolated Cassandra container:
# tear down any previous environment -> fresh volume -> schema -> load -> measure on-disk
# size -> run the latency-measured workload -> tear down.
#
# Usage: run_benchmark.sh <scenario-name> <rows> <blob_size> [duration] [warmup]
set -euo pipefail

SCENARIO="${1:?usage: $0 <scenario-name> <rows> <blob_size> [duration] [warmup]}"
ROWS="${2:?usage: $0 <scenario-name> <rows> <blob_size> [duration] [warmup]}"
BLOB_SIZE="${3:?usage: $0 <scenario-name> <rows> <blob_size> [duration] [warmup]}"
DURATION="${4:-30s}"
WARMUP="${5:-10s}"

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
docker compose exec -T cassandra du -sh /var/lib/cassandra/data \
  | tee "reports/raw/${SCENARIO}.disk-usage.txt"

echo "== [$SCENARIO] running measured workload (warmup=$WARMUP duration=$DURATION) =="
docker compose run --rm latte run /workloads/latency.rn cassandra \
  -P rows="$ROWS" -P blob_size="$BLOB_SIZE" \
  -w "$WARMUP" -d "$DURATION" \
  --tag "scenario=$SCENARIO" \
  -o "/reports/${SCENARIO}.json"

echo "== [$SCENARIO] tearing down =="
docker compose down -v

echo "== [$SCENARIO] done: reports/raw/${SCENARIO}.json =="
