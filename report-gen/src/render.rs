//! Renders a [`crate::scenario::Comparison`] into human-readable report formats.

#[path = "render/html.rs"]
pub mod html;
#[path = "render/markdown.rs"]
pub mod markdown;

pub use html::render_html;
pub use markdown::render_markdown;

/// latte is pinned in `docker/latte.Dockerfile`; keep this in sync with that file.
pub(crate) const LATTE_VERSION: &str = "0.29.0";

/// Cassandra's JVM heap is fixed in `docker-compose.yml`'s `MAX_HEAP_SIZE`; keep this in
/// sync with that file. Not present in latte's own JSON output, so (like `LATTE_VERSION`)
/// it's tracked here rather than measured per run.
pub(crate) const HEAP_SIZE: &str = "768M";

/// Both scenarios run `nodetool compact` after loading and before the measured run starts
/// (see `scripts/run_benchmark.sh`), so neither is contaminated by transient post-bulk-load
/// compaction overhead. Not present in latte's own JSON output.
pub(crate) const COMPACTION_NOTE: &str = "forced to a settled state via `nodetool compact` after loading, before the measured run starts (both scenarios)";

pub(crate) fn mib(bytes: u64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

pub(crate) fn param<'a>(params: &'a [(String, String)], key: &str) -> &'a str {
    params
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
        .unwrap_or("?")
}
