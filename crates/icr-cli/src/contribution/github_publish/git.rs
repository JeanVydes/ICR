use std::{
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

use super::{super::CliError, argument};

pub(super) fn reserve_worktree_path() -> Result<(PathBuf, PathBuf), CliError> {
    static NEXT_PATH: AtomicU64 = AtomicU64::new(0);
    let directory = std::env::temp_dir();
    for _ in 0..128 {
        let index = NEXT_PATH.fetch_add(1, Ordering::Relaxed);
        let stem = format!("icr-candidate-{}-{index}", std::process::id());
        let worktree = directory.join(&stem);
        let reservation = directory.join(format!("{stem}.lock"));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&reservation)
        {
            Ok(file) => {
                drop(file);
                if !worktree.exists() {
                    return Ok((worktree, reservation));
                }
                let _ = std::fs::remove_file(reservation);
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(_) => return Err(argument("could not reserve candidate worktree path")),
        }
    }
    Err(argument("could not find a unique candidate worktree path"))
}

pub(super) fn remote_ref(
    repository: &Path,
    remote: &str,
    reference: &str,
) -> Result<Option<String>, CliError> {
    let output = git(
        repository,
        [
            "ls-remote".to_owned(),
            "--heads".to_owned(),
            remote.to_owned(),
            reference.to_owned(),
        ],
    )?;
    let value = String::from_utf8_lossy(&output.stdout);
    Ok(value
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().next())
        .map(str::to_owned))
}

pub(super) fn git<const N: usize>(
    repository: &Path,
    args: [String; N],
) -> Result<Output, CliError> {
    let output = Command::new("git")
        .arg("-C")
        .arg(repository)
        .args(args)
        .output()
        .map_err(|_| argument("could not start Git"))?;
    ensure_success(&output, "Git candidate publication step failed")?;
    Ok(output)
}

pub(super) fn git_text<const N: usize>(
    repository: &Path,
    args: [String; N],
) -> Result<String, CliError> {
    let output = git(repository, args)?;
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

pub(super) fn ensure_success(output: &Output, message: &'static str) -> Result<(), CliError> {
    if output.status.success() {
        Ok(())
    } else {
        Err(argument(message))
    }
}

pub(super) fn validate_relative_path(path: &Path) -> Result<(), CliError> {
    if path.as_os_str().is_empty()
        || path.is_absolute()
        || path
            .components()
            .any(|component| !matches!(component, std::path::Component::Normal(_)))
    {
        return Err(argument("Registry path must be a safe relative path"));
    }
    Ok(())
}
