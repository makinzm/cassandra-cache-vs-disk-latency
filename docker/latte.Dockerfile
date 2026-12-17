# Builds the `latte` CQL load/latency testing CLI (https://github.com/pkolaczk/latte)
# from source, pinned to a specific release, so the benchmark environment is reproducible
# without requiring a local Rust toolchain.
FROM rust:1.91.1-slim-bookworm AS builder

RUN apt-get update \
    && apt-get install -y --no-install-recommends build-essential pkg-config libssl-dev \
    && rm -rf /var/lib/apt/lists/*

RUN cargo install latte-cli --version 0.29.0 --locked

FROM debian:bookworm-slim

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*

COPY --from=builder /usr/local/cargo/bin/latte /usr/local/bin/latte

# latte writes a run log file into its current working directory, so it must be a
# writable mount (the `/workloads` directory is intentionally read-only).
WORKDIR /reports
ENTRYPOINT ["latte"]
