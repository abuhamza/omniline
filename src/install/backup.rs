//! Timestamped backups of host settings files, written before any change.

use super::*;

pub(super) fn create_backup(
    path: &Path,
    contents: &str,
    env: &dyn RuntimeEnv,
) -> Result<PathBuf, String> {
    let resolved = match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => {
            std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
        }
        _ => path.to_path_buf(),
    };
    let ts = system_time_to_unix(env.now()).max(0);
    let parent = resolved.parent().unwrap_or_else(|| Path::new("."));
    let base = resolved
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("config");

    for seq in 0u32..100 {
        let name = if seq == 0 {
            format!("{base}.omniline-backup-{ts}.bak")
        } else {
            format!("{base}.omniline-backup-{ts}-{seq}.bak")
        };
        let candidate = parent.join(name);
        match write_file_create_new_with_mode(&candidate, contents, Some(0o600)) {
            Ok(()) => return Ok(candidate),
            Err(msg) if msg.contains("already exists") => continue,
            Err(msg) => return Err(msg),
        }
    }
    Err("failed to allocate unique backup filename".to_string())
}

pub(super) fn find_latest_backup(path: &Path) -> Option<PathBuf> {
    let resolved = match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => {
            std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
        }
        _ => path.to_path_buf(),
    };
    let parent = resolved.parent()?;
    let base = resolved.file_name()?.to_str()?;
    let prefix = format!("{base}.omniline-backup-");
    let mut matches: Vec<(u64, u32, PathBuf)> = Vec::new();
    let entries = std::fs::read_dir(parent).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if let Some((ts, seq)) = parse_backup_order(name, &prefix) {
            matches.push((ts, seq, p));
        }
    }
    matches.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    matches.pop().map(|(_, _, p)| p)
}

pub(super) fn parse_backup_order(filename: &str, prefix: &str) -> Option<(u64, u32)> {
    let rest = filename.strip_prefix(prefix)?.strip_suffix(".bak")?;
    if let Some((ts_str, seq_str)) = rest.split_once('-') {
        Some((ts_str.parse().ok()?, seq_str.parse().ok()?))
    } else {
        Some((rest.parse().ok()?, 0))
    }
}
