use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::cache::TtlCache;

use super::terminate_process_tree;

const GIT_ENRICH_BUDGET: Duration = Duration::from_millis(1500);
const EMPTY_TREE_SHA: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GitInfo {
    pub branch: Option<String>,
    pub ahead: u64,
    pub behind: u64,
    pub insertions: u64,
    pub deletions: u64,
    pub dirty: bool,
    pub repo_name: String,
    pub worktree_name: Option<String>,
}

struct GitDirs {
    git_dir: PathBuf,
    common_dir: PathBuf,
}

pub(super) struct GitFields {
    pub branch: bool,
    pub diff: bool,
}

pub fn query_git_info(
    cwd: &Path,
    cache: &TtlCache,
    ttl_secs: u64,
    now_unix: i64,
) -> Option<GitInfo> {
    query_git_fields(
        cwd,
        cache,
        ttl_secs,
        now_unix,
        GitFields {
            branch: true,
            diff: true,
        },
    )
}

pub(super) fn query_git_fields(
    cwd: &Path,
    cache: &TtlCache,
    ttl_secs: u64,
    now_unix: i64,
    fields: GitFields,
) -> Option<GitInfo> {
    if !cwd.exists() {
        return None;
    }

    let resolved_cwd = cwd.canonicalize().unwrap_or_else(|_| cwd.to_path_buf());
    let dirs = find_git_dirs(&resolved_cwd)?;
    let fingerprint = format!(
        "{}|{}|{}",
        build_fingerprint(&dirs),
        fields.branch,
        fields.diff
    );
    let cache_key = resolved_cwd.to_string_lossy().into_owned();

    if let Some(cached) = cache.get::<GitInfo>("git", &cache_key, &fingerprint, ttl_secs, now_unix)
    {
        return Some(cached);
    }

    let deadline = Instant::now() + GIT_ENRICH_BUDGET;
    let info = collect_git_info(&resolved_cwd, &dirs, deadline, fields)?;
    if Instant::now() >= deadline {
        return None;
    }
    if ttl_secs > 0 {
        cache.put("git", &cache_key, &fingerprint, now_unix, &info);
    }
    Some(info)
}

fn find_git_dirs(start: &Path) -> Option<GitDirs> {
    let mut current = Some(start);
    while let Some(dir) = current {
        let dot_git = dir.join(".git");
        if dot_git.is_dir() {
            let canon = dot_git.canonicalize().unwrap_or(dot_git);
            return Some(GitDirs {
                common_dir: canon.clone(),
                git_dir: canon,
            });
        }
        if dot_git.is_file() {
            let content = std::fs::read_to_string(&dot_git).ok()?;
            let gitdir_raw = content.trim().strip_prefix("gitdir:")?.trim();
            let raw_path = PathBuf::from(gitdir_raw);
            let git_dir = if raw_path.is_absolute() {
                raw_path
            } else {
                dir.join(raw_path)
            };
            let git_dir = git_dir.canonicalize().unwrap_or(git_dir);
            let common_dir = resolve_common_dir(&git_dir);
            return Some(GitDirs {
                git_dir,
                common_dir,
            });
        }
        current = dir.parent();
    }
    None
}

fn resolve_common_dir(git_dir: &Path) -> PathBuf {
    let commondir_file = git_dir.join("commondir");
    if let Ok(rel) = std::fs::read_to_string(&commondir_file) {
        let trimmed = rel.trim();
        if !trimmed.is_empty() {
            let candidate = PathBuf::from(trimmed);
            let resolved = if candidate.is_absolute() {
                candidate
            } else {
                git_dir.join(candidate)
            };
            return resolved.canonicalize().unwrap_or(resolved);
        }
    }
    git_dir.to_path_buf()
}

fn build_fingerprint(dirs: &GitDirs) -> String {
    let head_bytes = std::fs::read_to_string(dirs.git_dir.join("HEAD")).unwrap_or_default();
    let head_trimmed = head_bytes.trim();

    let (ref_value, upstream_value) = if let Some(ref_path) = head_trimmed.strip_prefix("ref:") {
        let rel = ref_path.trim();
        let ref_val = read_ref_value(dirs, rel);
        let upstream_val = rel
            .strip_prefix("refs/heads/")
            .and_then(|branch| read_upstream_ref_value(dirs, branch))
            .unwrap_or_default();
        (ref_val, upstream_val)
    } else {
        (String::new(), String::new())
    };

    let index_sig = file_meta_sig(&dirs.git_dir.join("index"));
    let packed_sig = file_meta_sig(&dirs.common_dir.join("packed-refs"));
    let fetch_sig = file_meta_sig(&dirs.git_dir.join("FETCH_HEAD"));
    let config_sig = file_meta_sig(&dirs.common_dir.join("config"));

    format!(
        "{head_trimmed}|{ref_value}|{upstream_value}|{index_sig}|{packed_sig}|{fetch_sig}|{config_sig}"
    )
}

fn read_ref_value(dirs: &GitDirs, rel_ref: &str) -> String {
    std::fs::read_to_string(dirs.common_dir.join(rel_ref))
        .or_else(|_| std::fs::read_to_string(dirs.git_dir.join(rel_ref)))
        .unwrap_or_default()
        .trim()
        .to_string()
}

fn read_upstream_ref_value(dirs: &GitDirs, branch: &str) -> Option<String> {
    let cfg = std::fs::read_to_string(dirs.common_dir.join("config")).ok()?;
    let target_header = format!("[branch \"{branch}\"]");
    let mut in_section = false;
    let mut remote: Option<String> = None;
    let mut merge: Option<String> = None;

    for raw_line in cfg.lines() {
        let line = raw_line.trim();
        if line.starts_with('[') && line.ends_with(']') {
            in_section = line == target_header;
            continue;
        }
        if !in_section {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim();
            let val = v.trim();
            if key == "remote" {
                remote = Some(val.to_string());
            } else if key == "merge" {
                merge = Some(val.to_string());
            }
        }
    }

    let remote = remote?;
    let merge_ref = merge?;
    let short_merge = merge_ref.strip_prefix("refs/heads/").unwrap_or(&merge_ref);
    let tracking_ref = format!("refs/remotes/{remote}/{short_merge}");
    let value = read_ref_value(dirs, &tracking_ref);
    Some(format!("{tracking_ref}={value}"))
}

fn file_meta_sig(path: &Path) -> String {
    let Ok(meta) = std::fs::metadata(path) else {
        return "-".to_string();
    };
    let len = meta.len();
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{len}:{mtime}")
}

fn run_git(cwd: &Path, args: &[&str], deadline: Instant) -> Option<String> {
    if Instant::now() >= deadline {
        return None;
    }

    let mut command = Command::new("git");
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut child = command
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C")
        .arg("-C")
        .arg(cwd)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;

    let mut stdout = child.stdout.take().expect("piped git stdout");
    let (writer, reader) = mpsc::channel();
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        if stdout.read_to_end(&mut buf).is_ok() {
            let _ = writer.send(buf);
        }
    });

    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if Instant::now() >= deadline {
                    terminate_process_tree(&mut child);
                    return None;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(_) => {
                terminate_process_tree(&mut child);
                return None;
            }
        }
    };

    let remaining = deadline.saturating_duration_since(Instant::now());
    let bytes = match reader.recv_timeout(remaining) {
        Ok(bytes) => bytes,
        Err(_) => {
            terminate_process_tree(&mut child);
            return None;
        }
    };
    if !status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&bytes).trim().to_string())
}

fn collect_git_info(
    cwd: &Path,
    dirs: &GitDirs,
    deadline: Instant,
    fields: GitFields,
) -> Option<GitInfo> {
    let top_raw = run_git(cwd, &["rev-parse", "--show-toplevel"], deadline)?;
    if top_raw.is_empty() {
        return None;
    }
    let top = PathBuf::from(&top_raw);
    let (repo_name, worktree_name) = derive_repo_and_worktree(&top, dirs);

    let mut info = GitInfo {
        repo_name,
        worktree_name,
        ..GitInfo::default()
    };
    if fields.branch {
        collect_git_branch(cwd, deadline, &mut info);
    }
    if fields.diff {
        collect_git_diff(cwd, deadline, &mut info);
    }
    Some(info)
}

fn collect_git_branch(cwd: &Path, deadline: Instant, info: &mut GitInfo) {
    info.branch = match run_git(cwd, &["rev-parse", "--abbrev-ref", "HEAD"], deadline) {
        Some(b) if b == "HEAD" => run_git(cwd, &["rev-parse", "--short", "HEAD"], deadline)
            .map(|sha| format!("@{sha}"))
            .or(Some(b)),
        Some(b) if !b.is_empty() => Some(b),
        _ => run_git(cwd, &["symbolic-ref", "--short", "HEAD"], deadline).filter(|s| !s.is_empty()),
    };

    (info.ahead, info.behind) = run_git(
        cwd,
        &["rev-list", "--left-right", "--count", "@{u}...HEAD"],
        deadline,
    )
    .and_then(|out| parse_ahead_behind(&out))
    .unwrap_or((0, 0));
}

fn collect_git_diff(cwd: &Path, deadline: Instant, info: &mut GitInfo) {
    let numstat = run_git(cwd, &["diff", "--numstat", "HEAD"], deadline)
        .or_else(|| run_git(cwd, &["diff", "--numstat", EMPTY_TREE_SHA], deadline))
        .unwrap_or_default();
    (info.insertions, info.deletions) = parse_numstat(&numstat);
    info.dirty = if info.insertions > 0 || info.deletions > 0 {
        true
    } else {
        run_git(
            cwd,
            &["status", "--porcelain", "--untracked-files=normal"],
            deadline,
        )
        .is_some_and(|s| !s.is_empty())
    };
}

fn derive_repo_and_worktree(top: &Path, dirs: &GitDirs) -> (String, Option<String>) {
    let top_name = basename(top);
    let is_linked_worktree = dirs.git_dir != dirs.common_dir;

    let common_name = basename(&dirs.common_dir);
    let main_repo_name = if common_name == ".git" {
        dirs.common_dir
            .parent()
            .map(basename)
            .unwrap_or_else(|| top_name.clone())
    } else {
        common_name
            .strip_suffix(".git")
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or(common_name)
    };

    if is_linked_worktree {
        (main_repo_name, Some(top_name))
    } else {
        (main_repo_name, None)
    }
}

fn basename(path: &Path) -> String {
    path.file_name()
        .and_then(|n| n.to_str())
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| path.display().to_string())
}

fn parse_ahead_behind(output: &str) -> Option<(u64, u64)> {
    let mut parts = output.split_whitespace();
    let behind: u64 = parts.next()?.parse().ok()?;
    let ahead: u64 = parts.next()?.parse().ok()?;
    Some((ahead, behind))
}

fn parse_numstat(output: &str) -> (u64, u64) {
    let mut insertions: u64 = 0;
    let mut deletions: u64 = 0;
    for line in output.lines() {
        let mut parts = line.split('\t');
        let Some(ins_str) = parts.next() else {
            continue;
        };
        let Some(del_str) = parts.next() else {
            continue;
        };
        if let Ok(ins) = ins_str.parse::<u64>() {
            insertions = insertions.saturating_add(ins);
        }
        if let Ok(del) = del_str.parse::<u64>() {
            deletions = deletions.saturating_add(del);
        }
    }
    (insertions, deletions)
}
