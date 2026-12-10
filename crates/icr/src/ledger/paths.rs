//! Safe artifact paths within a distribution.

/// Whether `path` is a relative, `/`-separated path that cannot escape its
/// directory.
#[must_use]
pub fn is_safe_relative_path(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.contains('\\')
        && path
            .split('/')
            .all(|segment| !segment.is_empty() && segment != "." && segment != "..")
}
