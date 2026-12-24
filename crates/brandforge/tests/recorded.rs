//! The parity vectors record lengths and hashes of output that names the version that wrote it. Outputs are compared
//! with that one version put back, so a release does not have to record the vectors again.

/// The version the vectors in `tests/data/parity` were recorded with.
const RECORDED: &str = "0.3.0";

/// `data` with this build's version replaced by [`RECORDED`] where an output names it (the brand book footer and the
/// JSON manifests). Binary data comes back unchanged.
pub(crate) fn as_recorded(data: &[u8]) -> Vec<u8> {
    let Ok(text) = std::str::from_utf8(data) else {
        return data.to_vec();
    };
    let now = env!("CARGO_PKG_VERSION");
    text.replace(
        &format!("v{now}</footer>"),
        &format!("v{RECORDED}</footer>"),
    )
    .replace(
        &format!("\"version\": \"{now}\""),
        &format!("\"version\": \"{RECORDED}\""),
    )
    .into_bytes()
}
