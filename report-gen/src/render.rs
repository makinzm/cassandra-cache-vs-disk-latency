//! Renders a [`crate::scenario::Comparison`] into human-readable report formats.

#[path = "render/html.rs"]
pub mod html;
#[path = "render/markdown.rs"]
pub mod markdown;

pub use html::render_html;
pub use markdown::render_markdown;

/// latte is pinned in `docker/latte.Dockerfile`; keep this in sync with that file.
pub(crate) const LATTE_VERSION: &str = "0.29.0";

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
