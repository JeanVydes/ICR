//! Enforces the pinned secure SQLite minimum for the system-linked backend.

use std::process::Command;

fn main() {
    let output = Command::new("pkg-config")
        .args(["--modversion", "sqlite3"])
        .output();
    let Ok(output) = output else {
        eprintln!("pkg-config is required to locate system SQLite");
        std::process::exit(1);
    };
    if !output.status.success() {
        eprintln!("system SQLite development files are required");
        std::process::exit(1);
    }
    let version = String::from_utf8_lossy(&output.stdout);
    let mut parts = version
        .trim()
        .split('.')
        .filter_map(|part| part.parse::<u32>().ok());
    let major = parts.next().unwrap_or_default();
    let minor = parts.next().unwrap_or_default();
    let patch = parts.next().unwrap_or_default();
    if (major, minor, patch) < (3, 55, 0) {
        eprintln!("SQLite >= 3.55.0 is required by the ICR SQLite security policy");
        std::process::exit(1);
    }
    println!("cargo:rerun-if-env-changed=PKG_CONFIG_PATH");
}
