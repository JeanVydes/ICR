//! Safe artifact paths within a distribution.

/// Whether `path` is a relative, `/`-separated path that cannot escape its
/// directory.
#[must_use]
pub fn is_safe_relative_path(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        // A control character has no place in a path: a NUL cannot be a file
        // name, and a newline or tab makes a path ambiguous in any listing.
        && !path.chars().any(char::is_control)
        && !path.contains('\\')
        && path
            .split('/')
            .all(|segment| !segment.is_empty() && segment != "." && segment != "..")
}
