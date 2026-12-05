//! `omniline install` run from the npx cache: npm may prune that cache, so the
//! binary copies itself to a stable directory and host configs point there.

use std::path::{Path, PathBuf};

use crate::env::RuntimeEnv;
use crate::update::{CURRENT_VERSION, SemVer};

/// `$OMNILINE_INSTALL_DIR`, else `~/.local/bin`: the same directory the shell
/// and PowerShell installers use, so `omniline update` later self-updates it.
pub(super) fn stable_target(source: &Path, env: &dyn RuntimeEnv) -> Option<PathBuf> {
    let dir = env
        .env_var("OMNILINE_INSTALL_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| env.home_dir().map(|h| h.join(".local").join("bin")))?;
    Some(dir.join(source.file_name()?))
}

pub(super) enum CopyOutcome {
    Copied,
    KeptSameOrNewer(Option<SemVer>),
}

/// Copies `source` to `target` unless `target` already holds the same or a
/// newer omniline, so a stale npx cache never downgrades a working install.
pub(super) fn ensure_stable_copy(
    source: &Path,
    target: &Path,
    env: &dyn RuntimeEnv,
) -> Result<CopyOutcome, String> {
    if target.is_file()
        && let Some(existing) = installed_version(target, env)
        && let Ok(current) = SemVer::parse(CURRENT_VERSION)
        && existing >= current
    {
        return Ok(CopyOutcome::KeptSameOrNewer(
            (existing > current).then_some(existing),
        ));
    }
    replace_binary(source, target)
        .map(|()| CopyOutcome::Copied)
        .map_err(|e| format!("unable to copy omniline to {}: {e}", target.display()))
}

fn installed_version(path: &Path, env: &dyn RuntimeEnv) -> Option<SemVer> {
    let output = env.binary_version_output(path)?;
    let mut words = output.split_whitespace();
    if words.next()? != "omniline" {
        return None;
    }
    SemVer::parse(words.next()?).ok()
}

/// Stages the copy beside the target, then swaps it in. Windows refuses to
/// overwrite a running executable (the Codex MCP server, for one) but allows
/// renaming it, so the old binary moves aside first, as install.ps1 does.
fn replace_binary(source: &Path, target: &Path) -> std::io::Result<()> {
    let dir = target
        .parent()
        .ok_or_else(|| std::io::Error::other("target has no parent directory"))?;
    std::fs::create_dir_all(dir)?;
    let name = target
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    sweep_old_backups(dir, &name);

    let unique = format!(
        "{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    );
    let staged = dir.join(format!(".omniline-{unique}.tmp"));
    if let Err(e) = std::fs::copy(source, &staged).and_then(|_| make_executable(&staged)) {
        let _ = std::fs::remove_file(&staged);
        return Err(e);
    }

    let backup = dir.join(format!("{name}.{unique}.old"));
    let moved_aside = target.exists();
    if moved_aside && let Err(e) = std::fs::rename(target, &backup) {
        let _ = std::fs::remove_file(&staged);
        return Err(e);
    }
    if let Err(e) = std::fs::rename(&staged, target) {
        if moved_aside && !target.exists() {
            let _ = std::fs::rename(&backup, target);
        }
        let _ = std::fs::remove_file(&staged);
        return Err(e);
    }
    if moved_aside {
        // Fails while the old executable is still running on Windows; the
        // next install sweeps it.
        let _ = std::fs::remove_file(&backup);
    }
    Ok(())
}

fn sweep_old_backups(dir: &Path, name: &str) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let prefix = format!("{name}.");
    for entry in entries.flatten() {
        let file = entry.file_name().to_string_lossy().into_owned();
        if file.starts_with(&prefix) && file.ends_with(".old") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

#[cfg(unix)]
fn make_executable(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
}

#[cfg(not(unix))]
fn make_executable(_path: &Path) -> std::io::Result<()> {
    Ok(())
}
