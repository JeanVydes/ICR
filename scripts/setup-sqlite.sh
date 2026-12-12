#!/usr/bin/env bash
#
# Build the pinned SQLite release used by local verification and CI.
#
# Usage:
#   eval "$(scripts/setup-sqlite.sh)"
#
# In GitHub Actions the script also writes the three linker variables to
# GITHUB_ENV, so subsequent steps use the same verified library.

set -euo pipefail

version="3.55.0"
archive_name="sqlite-autoconf-3550000.tar.gz"
archive_url="https://www.sqlite.org/2026/${archive_name}"
archive_sha256="1d9c4569215c99f8e8e1c4a8aa405a89105de45bb1ce010a6bfba9dfa74049e8"
prefix="${ICR_SQLITE_PREFIX:-${TMPDIR:-/tmp}/icr-sqlite-3.55.0}"
parent="$(dirname "$prefix")"
mkdir -p "$parent"

configured_version() {
  if [[ -f "$prefix/lib/pkgconfig/sqlite3.pc" && -f "$prefix/lib/libsqlite3.a" ]]; then
    PKG_CONFIG_PATH="$prefix/lib/pkgconfig" pkg-config --modversion sqlite3 2>/dev/null || true
  fi
}

configured="$(configured_version)"
if [[ "$configured" != "$version" ]]; then
  lock="$prefix.lock"
  acquired=false
  for _ in {1..180}; do
    if mkdir "$lock" 2>/dev/null; then
      acquired=true
      break
    fi
    configured="$(configured_version)"
    if [[ "$configured" == "$version" ]]; then
      break
    fi
    sleep 1
  done
  if [[ "$configured" != "$version" && "$acquired" != true ]]; then
    echo "timed out waiting for SQLite setup lock at $lock" >&2
    exit 1
  fi
fi

if [[ -z "$(configured_version)" ]]; then
  build_root="$(mktemp -d "${TMPDIR:-/tmp}/icr-sqlite-build.XXXXXX")"
  trap 'rm -rf "$build_root"; if [[ "${acquired:-false}" == true ]]; then rmdir "$lock" 2>/dev/null || true; fi' EXIT
  curl --fail --location --silent --show-error "$archive_url" \
    --output "$build_root/$archive_name"

  if command -v sha256sum >/dev/null 2>&1; then
    printf '%s  %s\n' "$archive_sha256" "$build_root/$archive_name" | sha256sum --check --status
  else
    actual_sha256="$(shasum -a 256 "$build_root/$archive_name" | awk '{print $1}')"
    [[ "$actual_sha256" == "$archive_sha256" ]]
  fi

  tar -xzf "$build_root/$archive_name" -C "$build_root"
  source_dir="$build_root/sqlite-autoconf-3550000"
  (
    cd "$source_dir"
    ./configure --prefix="$prefix" >&2
    make -j2 >&2
    make install >&2
  )
  rm -rf "$build_root"
  if [[ "${acquired:-false}" == true ]]; then
    rmdir "$lock"
  fi
  trap - EXIT
fi

if [[ "$(configured_version)" != "$version" ]]; then
  echo "SQLite setup did not produce the pinned $version installation" >&2
  exit 1
fi

pkg_config_path="$prefix/lib/pkgconfig${PKG_CONFIG_PATH:+:$PKG_CONFIG_PATH}"
library_path="$prefix/lib${LIBRARY_PATH:+:$LIBRARY_PATH}"
ld_library_path="$prefix/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
dyld_library_path="$prefix/lib${DYLD_LIBRARY_PATH:+:$DYLD_LIBRARY_PATH}"

if [[ -n "${GITHUB_ENV:-}" ]]; then
  {
    printf 'PKG_CONFIG_PATH=%s\n' "$pkg_config_path"
    printf 'LIBRARY_PATH=%s\n' "$library_path"
    printf 'LD_LIBRARY_PATH=%s\n' "$ld_library_path"
    printf 'DYLD_LIBRARY_PATH=%s\n' "$dyld_library_path"
  } >> "$GITHUB_ENV"
fi

printf 'export PKG_CONFIG_PATH=%q\n' "$pkg_config_path"
printf 'export LIBRARY_PATH=%q\n' "$library_path"
printf 'export LD_LIBRARY_PATH=%q\n' "$ld_library_path"
printf 'export DYLD_LIBRARY_PATH=%q\n' "$dyld_library_path"
